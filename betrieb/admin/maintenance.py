# Co-author: OpenAI Codex
"""Safe maintenance operations on named resources. No remote invocation."""
import hashlib
import json
from pathlib import Path
import re
import secrets
import subprocess


def configure(cmds,base,pg):
    for action in ("check-db","reindex-db","clone-db","verify-backup","check-cert","check-file","export-file"):
        p=cmds.add_parser(action)
        if action in ("clone-db","verify-backup"):
            p.add_argument("destination",help="New empty lab_ database name")
        if action=="verify-backup":
            p.add_argument("dump")
        if action=="check-cert":
            p.add_argument("site",choices=("admin","shop"))
        if action in ("check-file","export-file"):
            p.add_argument("area",choices=("www","admin-web","exchange"))
            p.add_argument("filename")
        p.set_defaults(handler=lambda a:run(a,base,pg))


def run(a,base,pg):
    op=a.command
    if op in ("check-db","reindex-db"):
        if op=="check-db":
            print(pg("pg_amcheck","-d","shoplab","--verbose",timeout=600).decode())
        elif input("Rebuild indexes concurrently. Type shoplab to confirm: ")=="shoplab":
            pg("reindexdb","--concurrently","-d","shoplab",timeout=1800)
        else:
            raise SystemExit("Cancelled")
    elif op in ("clone-db","verify-backup"):
        if not re.fullmatch("lab_[a-z][a-z0-9_]{1,40}",a.destination):
            raise SystemExit("Use a new lab_ database")
        if op=="clone-db":
            data=pg("pg_dump","-Fc","-d","shoplab",timeout=600)
        else:
            if not re.fullmatch(r"shoplab-[a-f0-9]{16}\.dump",a.dump):
                raise SystemExit("Select a local shopctl backup")
            path=base/"backup"/a.dump
            if path.is_symlink() or not path.is_file():
                raise SystemExit("Invalid backup")
            data=path.read_bytes()
            if hashlib.sha256(data).hexdigest()!=path.with_suffix(".sha256").read_text().strip():
                raise SystemExit("Backup digest mismatch")
        if input("Type destination to confirm private test copy: ")!=a.destination:
            raise SystemExit("Cancelled")
        pg("createdb",a.destination)
        pg("pg_restore","-1","--exit-on-error","-d",a.destination,data=data,timeout=900)
        pg("psql","-X","-v","ON_ERROR_STOP=1","-d",a.destination,
           data=b"SELECT count(*) FROM admin.konto; SELECT count(*) FROM katalog.artikel;")
    elif op=="check-cert":
        config=base/"conf"/("admin-sedat.toml" if a.site=="admin" else "sedat.toml")
        host=("admin." if a.site=="admin" else "")+"shoplab.ppc.at"
        def pem(field):
            match=re.search(r'^'+field+r'\s*=\s*"([^"]+)"',config.read_text(),re.M)
            if not match:
                raise SystemExit("Missing certificate setting")
            file=Path(match[1]).resolve(strict=True)
            if not file.is_relative_to((base/"secrets").resolve()) or file.stat().st_mode & 0o077:
                raise SystemExit("Review file location and permissions")
            return str(file)
        def openssl(*args):
            return subprocess.run(["openssl",*args],check=True,capture_output=True,timeout=8).stdout
        chain=pem("cert_path")
        openssl("x509","-in",chain,"-checkend","2592000","-noout")
        openssl("verify","-verify_hostname",host,"-untrusted",chain,chain)
        if openssl("x509","-in",chain,"-pubkey","-noout")!=openssl("pkey","-in",pem("key_path"),"-pubout"):
            raise SystemExit("Key mismatch")
        print(host)
    else:
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,100}\.(?:html|css|js|png|jpg|webp|pdf)",a.filename):
            raise SystemExit("Unsupported asset name")
        src=base/a.area/a.filename
        if not src.is_file() or src.is_symlink() or src.stat().st_size>64*1024*1024:
            raise SystemExit("Invalid asset")
        data=src.read_bytes()
        magic={".jpg":b"\xff\xd8\xff",".png":b"\x89PNG\r\n\x1a\n",".pdf":b"%PDF-",".webp":b"RIFF"}
        if not data.startswith(magic.get(src.suffix,b"")) or (src.suffix==".webp" and data[8:12]!=b"WEBP"):
            raise SystemExit("Unexpected file signature")
        print(json.dumps({"name":a.filename,"bytes":len(data),"sha256":hashlib.sha256(data).hexdigest()}))
        if op=="export-file":
            dest=base/"exchange"
            dest.mkdir(mode=0o700,exist_ok=True)
            copy=dest/(secrets.token_hex(4)+"-"+src.name)
            with copy.open("xb") as out:
                out.write(data)
            print(copy)
    print("OK")
