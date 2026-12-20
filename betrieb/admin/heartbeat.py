#!/usr/bin/python3
"""PPCShop heartbeat. Co-author: OpenAI Codex."""
from datetime import datetime, timezone
from email.message import EmailMessage
from email.utils import format_datetime
from pathlib import Path
import os
import smtplib
import time

SENDER = "shoplab@ppc.at"
RECIPIENT = "helpdesk@ppc.at"
SUBJECT = "[ShopLab][PPC-02] SMTP heartbeat"
STATE = Path.home() / "shoplab/state/smtp-heartbeat"


def deliver(now, state=STATE):
    # Recheck every five minutes. Leave enough margin for transient SMTP errors.
    try:
        last = int(state.read_text().strip())
    except FileNotFoundError:
        last = None
    if last is not None and 0 <= now - last < 23 * 3600 + 45 * 60:
        return
    stamp = datetime.fromtimestamp(now, timezone.utc)
    msg = EmailMessage()
    msg["From"] = SENDER
    msg["To"] = RECIPIENT
    msg["Subject"] = SUBJECT
    msg["Date"] = format_datetime(stamp)
    msg["Message-ID"] = f"<shoplab-02-heartbeat-{now}@ppc.at>"
    msg["Auto-Submitted"] = "auto-generated"
    msg["X-PPC-Event"] = "smtp-heartbeat"
    msg.set_content(
        "Automatischer Schnittstellentest / Automated interface test\n"
        "event=smtp-heartbeat\nversion=1\ncustomer=02\ncompany=PPC\n"
        f"system=shoplab\nhost=ppclmt2\nsent_utc={stamp.isoformat()}\n"
        "Nur SMTP-Test, keine Alarmmeldung. / SMTP test only, no incident.\n"
    )
    with smtplib.SMTP("192.168.191.215",25,timeout=10) as smtp:
        if smtp.send_message(msg):
            raise RuntimeError("Recipient refused")
    tmp = state.with_suffix(".tmp")
    tmp.write_text(str(now)+"\n")
    os.replace(tmp,state)
    print("SMTP accepted",msg["Message-ID"])


if __name__=="__main__":
    os.umask(0o077)
    deliver(int(time.time()))
