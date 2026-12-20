# Co-author: OpenAI Codex
from pathlib import Path
from unittest.mock import patch
from tempfile import TemporaryDirectory
import unittest
import heartbeat


class HeartbeatTest(unittest.TestCase):
    def test_schedule(self):
        with patch("builtins.print"), TemporaryDirectory() as folder, patch.object(heartbeat.smtplib,"SMTP") as client:
            state=Path(folder)/"last"
            send=client.return_value.__enter__.return_value.send_message
            send.return_value={}
            heartbeat.deliver(100000,state)
            message=send.call_args.args[0]
            self.assertEqual(message["To"],"helpdesk@ppc.at")
            self.assertIn("customer=02",message.get_content())
            heartbeat.deliver(100001,state)
            heartbeat.deliver(185499,state)
            self.assertEqual(send.call_count,1)
            send.side_effect=TimeoutError()
            with self.assertRaises(TimeoutError):
                heartbeat.deliver(185500,state)
            self.assertEqual(int(state.read_text()),100000)
            send.side_effect=None
            heartbeat.deliver(185800,state)
            self.assertEqual(send.call_count,3)


if __name__=="__main__":
    unittest.main()
