#!/usr/bin/python3 -I
"""PPCShop interactive operator console. Co-author: OpenAI Codex."""
import argparse
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys

BASE = Path.home() / "shoplab"
DB = "shoplab"


def eligible_terminal(fds, foreground, group, controlling, login, effective):
    # Linux audit login UID survives an authorized switch to the service account.
    if login < 0 or login >= 4294967295 or (login == effective and login != 0):
        return False
    return (len(fds)==3 and controlling>0 and all(dev==controlling for dev in fds)
            and foreground==group and group>0)


def require_console():
    try:
        if all(os.isatty(i) for i in range(3)):
            stat=Path("/proc/self/stat").read_text().rsplit(")",1)[1].split()
            login=int(Path("/proc/self/loginuid").read_text())
            if eligible_terminal([os.fstat(i).st_rdev for i in range(3)],os.tcgetpgrp(0),
                                 os.getpgrp(),int(stat[4]),login,os.geteuid()):
                return login
    except (OSError,ValueError,IndexError,AttributeError):
        pass
    raise SystemExit("Authorized administrator and interactive foreground terminal required (local or SSH).")


def pg(tool, *args, data=None, timeout=30):
    cmd = ["podman", "exec", "-i", "shoplab-db", "sh", "-c",
           'export PGPASSWORD=$(cat /run/pgpass); exec "$@"', "sh", tool, "-U", "postgres", *args]
    return subprocess.run(cmd, input=data, capture_output=True, check=True, timeout=timeout).stdout


def query(statement):
    return pg("psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-d", DB,
              data=("SET statement_timeout='15s'; SET lock_timeout='3s';\n"+statement+";\n").encode()).decode().strip()


def literal(text):
    # Encode user input separately from the fixed SQL grammar. Never accept SQL.
    return "convert_from(decode('" + text.encode().hex() + "','hex'),'UTF8')"


REPORTS = {
    "users": "SELECT id,name,hoechste_stufe AS level,gesperrt AS blocked,locked_until,unlocks,retired_at FROM admin.konto ORDER BY id",
    "keys": "SELECT konto_id,bezeichnung,hardware,encode(sha256(credential_id),'hex') AS fingerprint,zuletzt_benutzt FROM admin.passkey WHERE widerrufen_am IS NULL",
    "access": "SELECT * FROM admin.anmeldung ORDER BY id DESC LIMIT 100",
    "failures": "SELECT * FROM admin.anmeldung WHERE ergebnis='abgelehnt' ORDER BY id DESC LIMIT 100",
    "alerts": "SELECT * FROM admin.alert ORDER BY id DESC LIMIT 100",
    "activity": "SELECT * FROM admin.console_event ORDER BY id DESC LIMIT 100",
    "sessions": "SELECT konto_id,adresse,angelegt,zuletzt_aktiv,beendet_am FROM admin.sitzung ORDER BY angelegt DESC LIMIT 100",
    "database": "SELECT datname,pg_database_size(datname) AS bytes FROM pg_database WHERE NOT datistemplate",
}


def change(a):
    operator=require_console()
    uid = literal(a.account)
    op = a.command
    if not re.fullmatch(r"[a-z][a-z0-9._-]{1,39}", a.account):
        raise SystemExit("Invalid account identifier")
    if not a.reason.strip() or len(a.reason)>500:
        raise SystemExit("Provide a reason (1–500 characters)")
    sql = ["BEGIN", "SELECT pg_advisory_xact_lock(hashtextextended('admin:einrichten',0))"]
    if op in ("create", "edit"):
        if not a.name.strip() or len(a.name)>200:
            raise SystemExit("Invalid display name")
        name = literal(a.name)
        if op == "create":
            sql.append(f"INSERT INTO admin.konto(id,name,benutzer_handle,hoechste_stufe,angelegt,geaendert) VALUES({uid},{name},uuid_send(gen_random_uuid()),{a.level},now(),now())")
    sql.append(f"DO $$ BEGIN PERFORM 1 FROM admin.konto WHERE id={uid} AND retired_at IS NULL FOR UPDATE; IF NOT FOUND THEN RAISE EXCEPTION 'Missing account'; END IF; END $$")
    code = None
    if op in ("create", "issue"):
        code = secrets.token_urlsafe(24)
        digest = hashlib.sha256(code.encode()).hexdigest()
        sql.append(f"DO $$ BEGIN IF EXISTS(SELECT FROM admin.konto WHERE id={uid} AND (gesperrt OR locked_until>now())) THEN RAISE EXCEPTION 'Locked'; END IF; END $$")
        sql.append(f"UPDATE admin.einrichtung SET verbraucht_am=now() WHERE konto_id={uid} AND verbraucht_am IS NULL")
        sql.append(f"INSERT INTO admin.einrichtung(code_sha256,konto_id,hardware_noetig,angelegt,ablauf) VALUES(decode('{digest}','hex'),{uid},{a.device_bound},now(),now()+interval '15 minutes')")
    else:
        changes = {
            "lock": "gesperrt=true",
            "unlock": "gesperrt=false,failed=0,unlocks=0,locked_until=NULL",
            "delete": "gesperrt=true,retired_at=now(),name='Retired'",
        }
        if op == "edit":
            changes[op] = f"name={name},hoechste_stufe={a.level}"
        sql.append(f"UPDATE admin.konto SET geaendert=now()"+(", "+changes[op] if op in changes else "")+f" WHERE id={uid}")
        if op in ("reset", "delete", "revoke"):
            where = ""
            if op == "revoke":
                if not re.fullmatch("[0-9a-f]{64}", a.fingerprint):
                    raise SystemExit("Use the full fingerprint from keys")
                where = f" AND encode(sha256(credential_id),'hex')='{a.fingerprint}'"
            sql.append(f"DO $$ BEGIN UPDATE admin.passkey SET widerrufen_am=now() WHERE konto_id={uid} AND widerrufen_am IS NULL{where}; IF NOT FOUND AND {op=='revoke'} THEN RAISE EXCEPTION 'Key missing'; END IF; END $$")
        sql.append(f"UPDATE admin.sitzung SET beendet_am=now(),beendet_grund='sperre' WHERE konto_id={uid} AND beendet_am IS NULL")
        for table in ("einrichtung","challenge"):
            sql.append(f"UPDATE admin.{table} SET verbraucht_am=now() WHERE konto_id={uid} AND verbraucht_am IS NULL")
    sql += [f"INSERT INTO admin.console_event(account,action,reason) VALUES({uid},{literal(op+' uid='+str(operator))},{literal(a.reason)})", "COMMIT"]
    if input(f"Confirm {op} by typing the account ID: ") != a.account:
        raise SystemExit("Cancelled")
    query(";\n".join(sql))
    print("Committed.")
    if code:
        print("One-time enrollment code (15 minutes):", code)


def maintenance(a):
    require_console()
    if a.command == "errors":
        subprocess.run(["journalctl","--user","-u","shoplab-admin","-p","warning","-n","80","--no-pager"],check=True)
    elif a.command == "certificates":
        for path in (BASE/"secrets").glob("*tls/*/fullchain.pem"):
            print(path)
            subprocess.run(["openssl","x509","-in",str(path),"-noout","-dates","-subject"],check=True)
    elif a.command == "backup":
        folder=BASE/"backup"
        folder.mkdir(exist_ok=True,mode=0o700)
        dest=folder/("shoplab-"+secrets.token_hex(8)+".dump")
        data=pg("pg_dump","-Fc","-d",DB,timeout=600)
        pg("pg_restore","-l",data=data,timeout=120)
        with dest.open("xb") as out:
            out.write(data)
        with dest.with_suffix(".sha256").open("x") as checksum:
            checksum.write(hashlib.sha256(data).hexdigest()+"\n")
        print(dest,hashlib.sha256(data).hexdigest())
    elif a.command == "optimize":
        pg("vacuumdb","--analyze","-d",DB,timeout=600)
    elif a.command == "create-db":
        if not re.fullmatch("lab_[a-z][a-z0-9_]{1,40}",a.database):
            raise SystemExit("Use lab_<name>")
        pg("createdb",a.database)
    elif a.command == "files":
        for folder in ("www","admin-web"):
            for path in sorted((BASE/folder).rglob("*")):
                if path.is_file() and not path.is_symlink():
                    print(json.dumps(str(path.relative_to(BASE))),path.stat().st_size)
    else:
        for record in query("SELECT row_to_json(r) FROM ("+REPORTS[a.command]+") r").splitlines():
            print(json.dumps(json.loads(record),ensure_ascii=False))


def main():
    os.umask(0o077)
    parser=argparse.ArgumentParser(description="PPCShop · local operations")
    cmds=parser.add_subparsers(dest="command",required=True)
    for name in (*REPORTS,"certificates","errors","backup","optimize","create-db","files"):
        p=cmds.add_parser(name)
        if name=="create-db":
            p.add_argument("database")
        p.set_defaults(handler=maintenance)
    for op in ("create","edit","issue","lock","unlock","revoke","reset","delete"):
        p=cmds.add_parser(op)
        p.add_argument("account")
        p.add_argument("--reason",required=True)
        if op in ("create","edit"):
            p.add_argument("--name",required=True)
            p.add_argument("--level",type=int,choices=range(1,5),required=True)
        if op in ("issue","create"):
            p.add_argument("--device-bound",action="store_true")
        if op=="revoke":
            p.add_argument("fingerprint")
        p.set_defaults(handler=change)
    module=importlib.util.spec_from_file_location("exchange",Path(__file__).with_name("exchange.py"))
    exchange=importlib.util.module_from_spec(module)
    module.loader.exec_module(exchange)
    exchange.configure(cmds,BASE)
    module=importlib.util.spec_from_file_location("maintenance",Path(__file__).with_name("maintenance.py"))
    tools=importlib.util.module_from_spec(module)
    module.loader.exec_module(tools)
    tools.configure(cmds,BASE,pg)
    args=parser.parse_args()
    require_console()
    if input(f"Press Enter to run {args.command}, or type anything to cancel: "):
        raise SystemExit("Cancelled")
    require_console()
    try:
        args.handler(args)
    except (subprocess.SubprocessError,OSError,ValueError) as exc:
        raise SystemExit("Operation failed. Check account, lock state and service logs. "+type(exc).__name__) from None


if __name__=="__main__":
    main()
