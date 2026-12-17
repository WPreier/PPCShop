#!/usr/bin/env python3
"""RAU-11. Co-Autor: OpenAI Codex. Shoplab discard only."""
import hashlib
import hmac
import http.client
import json
from pathlib import Path
import secrets
import time

lab = Path.home() / "shoplab"
key = next(line.split()[-1] for line in (lab / "secrets/mcon.yaml").read_text().splitlines()
           if line.strip().startswith("hmac_secret:")).encode()
idem = secrets.token_hex(16)


def send(subject, expected, version=True):
    path = "/v1/messages"
    data = json.dumps({"from": "noreply@shoplab.invalid", "to": ["test@shoplab.invalid"],
                       "subject": subject, "text": "Test", "provider": "discard"}).encode()
    now, nonce = str(int(time.time())), secrets.token_hex(16)
    msg = "\n".join(["mcon-request-v2", "local", "POST", path, now, nonce, idem,
                     hashlib.sha256(data).hexdigest()])
    headers = {"Content-Type": "application/json", "X-MCon-Key": "local",
               "X-MCon-Timestamp": now, "X-MCon-Nonce": nonce, "Idempotency-Key": idem,
               "X-MCon-Signature": hmac.digest(key, msg.encode(), "sha256").hex()}
    if version:
        headers["X-MCon-Signature-Version"] = "2"
    conn = http.client.HTTPConnection("127.0.0.1", 18687, timeout=5)
    try:
        conn.request("POST", path, data, headers)
        res = conn.getresponse()
        if res.status != expected:
            raise RuntimeError(f"HTTP {res.status}, erwartet {expected}")
        if expected in (200, 202):
            answer = json.loads(res.read(65536))
            if answer.get("state") == "blocked" or not answer.get("id"):
                raise RuntimeError("Fehlende Annahme")
            return answer["id"]
    finally:
        conn.close()


send("Test", 401, False)
first = send("Test", 202)
if first != send("Test", 200):
    raise RuntimeError("Doppelte Nachrichten-ID")
send("Konflikt", 409)
print("RAU-11 Teilprobe OK: 401, 202, 200 mit gleicher ID, 409")
