# Co-author: OpenAI Codex
from pathlib import Path
from unittest.mock import patch
from types import SimpleNamespace
import subprocess
import sys
import contextlib
import csv
import io
import json
import shutil
import tempfile
import unittest
import exchange
import alerts
import shopctl


class ConsoleTest(unittest.TestCase):
    def test_entrypoint(self):
        help_text=subprocess.check_output([sys.executable,"-B",str(Path(__file__).with_name("shopctl.py")),"--help"],text=True)
        for command in ("check-cert","issue","edit-row","alerts"):
            self.assertIn(command,help_text)

    def test_profiles(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
            base=Path(tmp)
            shutil.copytree(Path(__file__).resolve().parents[2]/"docs"/"vorlagen",base/"templates")
            for key in exchange.PROFILES:
                def run(cmd,filename,**kwargs):
                    with patch("builtins.input",return_value=key):
                        exchange.exchange(SimpleNamespace(command=cmd,profile=key,filename=filename,**kwargs),base)
                run("template",key+".csv")
                path=base/"exchange"/(key+".csv")
                raw=path.read_bytes()
                header=next(csv.reader(io.StringIO(raw.decode("utf-8-sig")),delimiter=";"))
                rows=exchange.check(raw,header)
                self.assertTrue(rows)
                row=rows[0]
                row[0]="TEST"
                path.write_bytes(exchange.encode(header,[row]))
                run("validate",path.name)
                run("import",path.name)
                run("edit-row",path.name,row=1,field=header[0],value="EDIT")
                run("export","out-"+path.name)
                self.assertEqual(exchange.check(path.with_name("out-"+path.name).read_bytes(),header)[0][0],"EDIT")
                run("delete-row",path.name,row=1)
                with self.assertRaises(ValueError):
                    exchange.check(exchange.encode(header,[["=123"]*len(header)]),header)

    def test_no_interactive_tty(self):
        with patch.object(shopctl.os,"isatty",return_value=False), patch.object(shopctl,"query") as db:
            with self.assertRaises(SystemExit):
                shopctl.change(SimpleNamespace())
            db.assert_not_called()

    def test_terminal_policy(self):
        for device in (1025,34816):
            self.assertTrue(shopctl.eligible_terminal([device]*3,80,80,device,0,1002))
            self.assertTrue(shopctl.eligible_terminal([device]*3,80,80,device,1001,1002))
            self.assertFalse(shopctl.eligible_terminal([device]*3,80,80,device,1002,1002))
            self.assertFalse(shopctl.eligible_terminal([device]*3,80,80,device,4294967295,1002))
            self.assertFalse(shopctl.eligible_terminal([device]*3,80,81,device,0,1002))
            self.assertFalse(shopctl.eligible_terminal([device,0,device],80,80,device,0,1002))
            self.assertFalse(shopctl.eligible_terminal([device]*3,80,80,1,0,1002))

    def test_delivery(self):
        record=json.dumps({"id":1,"account":"probe"})
        with patch.object(alerts,"query",side_effect=[record,"",record,""]) as q, patch.object(alerts,"mail") as mail, patch.object(alerts,"ticket") as ticket:
            alerts.deliver()
            mail.assert_called_once()
            ticket.assert_called_once()
            self.assertIn("mail_sent=now()",q.call_args_list[1].args[0])
            self.assertIn("ticket_sent=now()",q.call_args_list[3].args[0])


if __name__=="__main__":
    unittest.main()
