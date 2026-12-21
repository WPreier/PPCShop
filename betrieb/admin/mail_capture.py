# Co-author: OpenAI Codex. This fixture requires a private Linux network namespace.
import base64
from contextlib import contextmanager
from email import policy
from email.parser import BytesParser
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mail_probe as mail

LIMIT = 10485760
CONFIG = """server:
  public_addr: 127.0.0.1:18687
  admin_addr: 127.0.0.1:18688
  max_body_bytes: 10485760
paths:
  data_dir: data
  db_file: data/mcon.db
  archive_dir: data/archive
  tmp_dir: data/tmp
  backup_dir: data/backup
queue:
  workers: 1
  poll_interval: 150ms
  max_attempts: 1
spam:
  enabled: false
providers:
  default: capture
  items:
    capture:
      type: smtp
      host: 127.0.0.1
      port: 1025
      tls_mode: none
      helo: shoplab.invalid
      timeout: 4s
clients:
  local:
    allowed_from: [noreply@shoplab.invalid]
    allowed_providers: [capture]
    max_recipients: 1
    max_attachments: 1
    max_message_bytes: 10485760
    rate_limit: {rps: 10, burst: 10}
archive:
  enabled: true
security:
  admin_allow_cidrs: [127.0.0.1/32]
"""


@contextmanager
def service(command, port, work):
    child = subprocess.Popen(command, cwd=work, stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(60):
            if child.poll() is not None:
                raise RuntimeError("Service stopped")
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=.2):
                    break
            except OSError:
                time.sleep(.05)
        else:
            raise TimeoutError("Service startup")
        yield
    finally:
        if child.poll() is None:
            child.terminate()
            try:
                child.wait(2)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def fetch(path):
    conn = http.client.HTTPConnection("127.0.0.1", 8025, timeout=3)
    try:
        conn.request("GET", "/api/v1/" + path)
        response = conn.getresponse()
        data = response.read(LIMIT+1)
        if response.status != 200 or len(data) > LIMIT:
            raise ValueError("Mailpit response")
        return data
    finally:
        conn.close()


def payload(job, kind, revision, pdf, expected):
    if (kind not in ("invoice", "confirmation", "correction", "withdrawal")
            or not pdf.startswith(b"%PDF-") or mail.digest(pdf) != expected):
        raise ValueError("Invalid sample")
    message = json.loads(mail.prepare(job, kind, revision)[0])
    message["provider"] = "capture"
    message["attachments"] = [{"filename": f"{kind}-v{revision}.pdf", "content_type": "application/pdf",
                               "content_base64": base64.b64encode(pdf).decode()}]
    body = json.dumps(message, sort_keys=True, separators=(",", ":")).encode()
    if len(body) > LIMIT:
        raise ValueError("Encoded message too large")
    return body, expected


def verify(raw, receipt, body):
    expected = json.loads(body)
    msg = BytesParser(policy=policy.default).parsebytes(raw)
    # Mailpit prepends exactly two transport headers. Preserve all M-Con bytes.
    if (list(msg.keys())[:3] != ["Return-Path", "Received", "Date"]
            or msg.get_all("Return-Path") != ["<noreply@shoplab.invalid>"]
            or len(msg.get_all("Received")) != 1 or len(msg.get_all("Date")) != 1):
        raise ValueError("Unexpected SMTP trace")
    offset = raw.index(b"\r\nDate:") + 2
    if (mail.digest(raw[offset:]) != receipt["mail_sha256"] or msg.defects
            or msg.get_all("X-MCon-Id") != [receipt["message_id"]]
            or msg.get_all("To") != expected["to"] or msg.get_all("From") != [expected["from"]]
            or msg["Cc"] or msg["Bcc"] or msg["Subject"] != expected["subject"]):
        raise ValueError("Raw message mismatch")
    part, = msg.iter_attachments()
    if (part.get_content_type() != "application/pdf"
            or part.get_filename() != expected["attachments"][0]["filename"]
            or mail.digest(part.get_payload(decode=True)) != receipt["attachment_sha256"]):
        raise ValueError("PDF mismatch")


def capture(job, kind, revision, expected):
    if socket.if_nameindex() != [(1, "lo")] or os.getpid() != 1:
        raise RuntimeError("Network isolation required")
    subprocess.run(["/usr/sbin/ip", "link", "set", "lo", "up"], check=True, timeout=2)
    prepared = payload(job, kind, revision, sys.stdin.buffer.read(LIMIT+1), expected)
    root = Path.home() / "shoplab"
    with tempfile.TemporaryDirectory(prefix="shoplab-", dir="/dev/shm") as work:
        key = secrets.token_hex(32)
        Path(work, "config.yaml").write_text(CONFIG)
        Path(work, "secrets.yaml").write_text(
            f"admin:\n  token: {secrets.token_hex(32)}\nclients:\n  local:\n    hmac_secret: {key}\n")
        with service([root/"releases/mailpit/mailpit", "--listen", "127.0.0.1:8025",
                      "--smtp", "127.0.0.1:1025", "--disable-version-check", "--smtp-disable-rdns",
                      "--database", ":memory:"], 8025, work), service(
                [root/"bin/mcon", "-config", "config.yaml", "-secrets", "secrets.yaml"], 18687, work):
            receipt = mail.probe(key.encode(), job, kind, revision, prepared)
            if receipt["state"] != "sent":
                raise ValueError("Incomplete transport")
            listing = json.loads(fetch("messages"))
            if listing["total"] != 1:
                raise ValueError("Unexpected count")
            mid = listing["messages"][0]["ID"]
            if not re.fullmatch("[a-zA-Z0-9_-]+", mid):
                raise ValueError("Invalid ID")
            verify(fetch(f"message/{mid}/raw"), receipt, prepared[0])
            return receipt


if __name__ == "__main__":
    os.umask(0o077)
    # Namespace PID 1 requires an explicit handler. Unwind temporary resources.
    def deadline(*_):
        raise TimeoutError("Capture deadline")
    signal.signal(signal.SIGALRM, deadline)
    signal.alarm(35)
    print(json.dumps(capture(sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4])))
