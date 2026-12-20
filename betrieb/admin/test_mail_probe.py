# Co-author: OpenAI Codex
import json
import unittest
from unittest.mock import patch
from uuid import uuid4

import mail_probe as mail


class MailProbeTests(unittest.TestCase):
    def setUp(self):
        self.job = str(uuid4())
        self.reply = dict(state="received", id="lab", content_sha256="a"*64)
        self.current = dict(self.reply, state="sent", provider="discard")

    def execute(self, *answers):
        with patch.object(mail, "request", side_effect=answers) as request:
            result = mail.probe(b"x"*32, self.job, "invoice", 1)
            first, replay, status = request.call_args_list
            self.assertEqual(first.args, replay.args)
            self.assertEqual(replay.args[-1], self.job)
            self.assertEqual(status.args[1], "/v1/messages/lab")
            self.assertEqual(result["request_sha256"], mail.digest(first.args[2]))
            return result

    @patch("mail_probe.time.sleep")
    def test_rate_limit(self, sleep):
        with patch.object(mail, "exchange", side_effect=[mail.RateLimited(), (200, self.reply)]) as exchange:
            self.assertEqual(mail.request(b"x"*32, "/v1/messages"), (200, self.reply))
            self.assertEqual(exchange.call_args_list[0], exchange.call_args_list[1])
            sleep.assert_called_with(2)
        with patch.object(mail, "exchange", side_effect=mail.RateLimited()) as exchange:
            with self.assertRaises(mail.RateLimited):
                mail.request(b"x"*32, "/v1/messages")
            self.assertEqual(exchange.call_count, 3)

    def test_receipt(self):
        result = self.execute((202, None), (200, self.reply), (200, self.current))
        self.assertEqual(result["state"], "sent")
        self.assertNotEqual(result["mail_sha256"], result["request_sha256"])

    def test_no_blind_retry(self):
        for replay in [(409, {}), (202, self.reply), (200, dict(self.reply, state="blocked"))]:
            with self.assertRaises(ValueError):
                self.execute((202, None), replay)
        for field in ("provider", "id", "content_sha256", "state"):
            with self.assertRaises(ValueError):
                self.execute((202, None), (200, self.reply), (200, dict(self.current, **{field:"bad"})))

    def test_closed_templates(self):
        with self.assertRaises(KeyError):
            mail.prepare(self.job, "paper", 1)
        for kind in mail.TEMPLATES:
            msg = json.loads(mail.prepare(self.job, kind, 1)[0])
            self.assertEqual(msg["to"], ["test@shoplab.invalid"])
            self.assertEqual(msg["provider"], "discard")
            self.assertEqual(msg["attachments"][0]["filename"], kind+"-v1.txt")
