# Co-author: OpenAI Codex. ShopLab only. Standalone invocation always uses discard.
import base64
import hashlib
import hmac
import http.client
import json
from pathlib import Path
import re
import secrets
import sys
import time
import uuid

TEMPLATES = {
    "confirmation": "Bestellbestätigung",
    "invoice": "Rechnung",
    "correction": "Korrektur",
    "withdrawal": "Rücktritt",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(job, kind, revision):
    if str(uuid.UUID(job)) != job or not 1 <= revision <= 2147483647:
        raise ValueError("Invalid fixture")
    title = TEMPLATES[kind]
    attachment = f"TEST | {title} | {job} | v{revision}\n".encode()
    message = {
        "from": "noreply@shoplab.invalid", "to": ["test@shoplab.invalid"],
        "provider": "discard", "subject": f"ShopLab TEST {title} {job}",
        "text": f"Test für {title}. Kein rechtswirksamer Beleg. Referenz {job}",
        "attachments": [{"filename": f"{kind}-v{revision}.txt",
                         "content_type": "text/plain",
                         "content_base64": base64.b64encode(attachment).decode()}],
    }
    body = json.dumps(message, sort_keys=True, separators=(",", ":")).encode()
    if len(body) > 8192:
        raise ValueError("Fixture too large")
    return body, digest(attachment)


class RateLimited(Exception):
    pass


def request(*args, **kwargs):
    # Only explicit rate rejections permit another attempt. Re-sign every call.
    for delay in (0, 2, 4):
        time.sleep(delay)
        try:
            return exchange(*args, **kwargs)
        except RateLimited:
            continue
    raise RateLimited()


def exchange(key, path, body=b"", idem="", drop=False):
    method = "POST" if body else "GET"
    now, nonce = str(int(time.time())), secrets.token_hex(16)
    data = "\n".join(["mcon-request-v2", "local", method, path, now, nonce,
                      idem, digest(body)])
    headers = {"Content-Type": "application/json", "X-MCon-Key": "local",
               "X-MCon-Signature-Version": "2", "X-MCon-Timestamp": now,
               "X-MCon-Nonce": nonce,
               "X-MCon-Signature": hmac.digest(key, data.encode(), "sha256").hex()}
    if idem:
        headers["Idempotency-Key"] = idem
    conn = http.client.HTTPConnection("127.0.0.1", 18687, timeout=3)
    try:
        conn.request(method, path, body, headers)
        res = conn.getresponse()
        if drop and res.status == 202:
            # Simulate losing the response body after acceptance.
            return 202, None
        if res.status == 429:
            raise RateLimited()
        if res.status not in (200, 202):
            raise ValueError("Rejected")
        return res.status, json.loads(res.read(65536))
    finally:
        conn.close()


def probe(key, job, kind, revision, prepared=None):
    provider = "capture" if prepared else "discard"
    body, attachment = prepared or prepare(job, kind, revision)
    path = "/v1/messages"
    code, _ = request(key, path, body, job, drop=True)
    if code != 202:
        raise ValueError("Expected new submission")
    code, reply = request(key, path, body, job)
    if code != 200 or reply["state"] not in ("received", "sent"):
        raise ValueError("Replay not confirmed")
    mid, sha = reply["id"], reply["content_sha256"]
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,100}", mid) or not re.fullmatch("[a-f0-9]{64}", sha):
        raise ValueError("Invalid receipt")
    for _ in range(8):
        code, current = request(key, path + "/" + mid)
        if (code != 200 or current["id"] != mid or current["content_sha256"] != sha
                or current["provider"] != provider):
            raise ValueError("Receipt mismatch")
        if current["state"] not in ("received", "spam_check", "queued", "sending", "retry_wait"):
            break
        time.sleep(0.5)
    state = current["state"]
    if state not in ("received", "sent", "blocked", "cancelled", "dead"):
        raise ValueError("Unknown state")
    return {"message_id": mid, "mail_sha256": sha, "request_sha256": digest(body),
            "attachment_sha256": attachment, "state": state}


if __name__ == "__main__":
    try:
        config = Path.home() / "shoplab/secrets/mcon.yaml"
        secret, = [line.split()[-1].encode() for line in config.read_text().splitlines()
                   if line.strip().startswith("hmac_secret:")]
        if len(secret) < 32:
            raise ValueError("Missing key")
        import signal
        signal.alarm(35)
        print(json.dumps(probe(secret, sys.argv[1], sys.argv[2], int(sys.argv[3]))))
    except Exception as error:
        sys.exit("Discard probe failed: " + type(error).__name__)
