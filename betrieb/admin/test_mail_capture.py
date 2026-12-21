# Co-author: OpenAI Codex
from email.message import EmailMessage
from email.policy import SMTP
import json
from unittest import TestCase
from unittest.mock import patch
from uuid import uuid4

import mail_capture as capture
from mail_probe import digest


class CaptureTest(TestCase):
    def setUp(self):
        self.job = str(uuid4())
        self.pdf = b"%PDF-1.7 synthetic"
        self.body, sha = capture.payload(self.job, "invoice", 1, self.pdf, digest(self.pdf))
        expected = json.loads(self.body)
        msg = EmailMessage(policy=SMTP)
        msg["Date"] = "Mon, 21 Dec 2026 10:00:00 +0100"
        msg["From"] = expected["from"]
        msg["To"] = expected["to"][0]
        msg["Subject"] = expected["subject"]
        msg["X-MCon-Id"] = "sample"
        msg.set_content(expected["text"])
        msg.add_attachment(self.pdf, maintype="application", subtype="pdf", filename="invoice-v1.pdf")
        raw = msg.as_bytes()
        self.receipt = dict(message_id="sample", mail_sha256=digest(raw), attachment_sha256=sha)
        self.raw = b"Return-Path: <noreply@shoplab.invalid>\r\nReceived: from shoplab.invalid\r\n" + raw

    def test_exact_message(self):
        capture.verify(self.raw, self.receipt, self.body)

    def test_changed_mail_or_pdf(self):
        for raw in [self.raw+b"!", self.raw.replace(b"Received:", b"Bcc:"), b"Cc: x\r\n"+self.raw]:
            with self.assertRaises(ValueError):
                capture.verify(raw, self.receipt, self.body)
        for field in ("attachment_sha256", "message_id", "mail_sha256"):
            with self.assertRaises(ValueError):
                capture.verify(self.raw, dict(self.receipt, **{field:"bad"}), self.body)

    def test_exact_limit(self):
        for difference in (1, 0, -1):
            with patch.object(capture, "LIMIT", len(self.body)+difference):
                if difference < 0:
                    with self.assertRaises(ValueError):
                        capture.payload(self.job, "invoice", 1, self.pdf, digest(self.pdf))
                else:
                    self.assertEqual(self.body, capture.payload(self.job, "invoice", 1, self.pdf, digest(self.pdf))[0])

    def test_no_fallback_to_another_document(self):
        for kind, sha in [("withdrawal", digest(self.pdf)), ("invoice", "bad")]:
            with self.assertRaises(ValueError):
                capture.payload(self.job, kind, 1, self.pdf, sha)
