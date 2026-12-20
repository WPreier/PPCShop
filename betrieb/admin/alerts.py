#!/usr/bin/python3
"""Independent mail and helpdesk delivery. Co-author: OpenAI Codex."""
from email.message import EmailMessage
import hashlib
import hmac
import http.client
import json
import os
import secrets
import smtplib
import time
from shopctl import query


def mail(row):
    msg = EmailMessage()
    msg["From"] = "shoplab@ppc.at"
    msg["To"] = "helpdesk@ppc.at"
    msg["Subject"] = f"[ShopLab] Account locked #{row['id']}"
    msg["Message-ID"] = f"<shoplab-lock-{row['id']}@ppc.at>"
    msg.set_content(f"Account {row['account']} locked after ten lock cycles. Review at the server console.")
    with smtplib.SMTP("192.168.191.215",25,timeout=8) as smtp:
        smtp.send_message(msg)


def ticket(row):
    path = "/api/v1/partner/shop/tickets"
    body = json.dumps(dict(shop_ref=f"shoplab-lock-{row['id']}",
        kunde={"nummer":os.environ["SHOPLAB_TICKET_CUSTOMER"]},kategorie="admin_entscheidung",
        prioritaet="P2",betreff="ShopLab login lock",text=f"Review locked account {row['account']} at the local console.")).encode()
    stamp,nonce=str(int(time.time())),secrets.token_urlsafe(24)
    signed="\n".join(("POST",path,stamp,nonce,hashlib.sha256(body).hexdigest())).encode()
    secret=os.environ["SHOPLAB_TICKET_SECRET"].encode()
    if not secret:
        raise ValueError("Missing signing key")
    headers={"Content-Type":"application/json","X-PPC-Zeit":stamp,"X-PPC-Nonce":nonce,
             "X-PPC-Signatur":hmac.digest(secret,signed,"sha256").hex()}
    conn=http.client.HTTPSConnection(os.environ["SHOPLAB_TICKET_HOST"],timeout=8)
    try:
        conn.request("POST",path,body,headers)
        reply=conn.getresponse()
        if reply.status not in (200,201) or not isinstance(json.loads(reply.read(65536)),dict):
            raise ValueError("Ticket not accepted")
    finally:
        conn.close()


def deliver():
    for field,send in (("mail_sent",mail),("ticket_sent",ticket)):
        for record in query(f"SELECT row_to_json(a) FROM admin.alert a WHERE {field} IS NULL ORDER BY id LIMIT 20").splitlines():
            row=json.loads(record)
            try:
                send(row)
                query(f"UPDATE admin.alert SET {field}=now() WHERE id={int(row['id'])}")
            except Exception as error:
                print("Pending",field,row["id"],type(error).__name__,flush=True)


if __name__=="__main__":
    deliver()
