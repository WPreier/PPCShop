# Co-author: OpenAI Codex
"""Local interchange workspace. Never writes to business tables."""
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import re
import tempfile

PROFILES = dict(customers="kunden",addresses="adressen",products="artikel",
                suppliers="lieferanten",stock="lagerbestand",inventory="inventur",
                balances="offene-posten",prices="preisliste",contracts="vertraege",payments="zahlungen")


def configure(cmds,base):
    for action in ("template","validate","import","export","edit-row","delete-row","rows"):
        p=cmds.add_parser(action,help="CSV staging only")
        p.add_argument("profile",choices=PROFILES)
        if action in ("validate","import","export","template"):
            p.add_argument("filename")
        if action in ("edit-row","delete-row"):
            p.add_argument("row",type=int)
        if action=="edit-row":
            p.add_argument("field")
            p.add_argument("value")
        p.set_defaults(handler=lambda args:exchange(args,base))


def check(raw,header):
    if len(raw)>8*1024*1024:
        raise ValueError("File exceeds 8 MiB")
    reader=csv.reader(io.StringIO(raw.decode("utf-8-sig"),newline=""),delimiter=";",strict=True)
    if next(reader,None)!=header:
        raise ValueError("Header does not match the template")
    rows=list(reader)
    for i,row in enumerate(rows,1):
        if len(row)!=len(header) or not row[0].strip():
            raise ValueError(f"Invalid record {i}")
        for field in row:
            if re.search(r"[\x00-\x1f\x7f]",field) or re.match(r"\s*[=@+\-]",field) and not re.fullmatch(r"[+-][0-9]+([.,][0-9]+)?",field):
                raise ValueError(f"Control or formula in record {i}")
    return rows


def encode(header,rows):
    data=io.StringIO(newline="")
    csv.writer(data,delimiter=";").writerows([header,*rows])
    return data.getvalue().encode("utf-8-sig")


def exchange(a,base):
    folder=base/"exchange"
    folder.mkdir(mode=0o700,exist_ok=True)
    name=PROFILES[a.profile]+"-v1.csv"
    template=(base/"templates"/name).read_bytes()
    header=next(csv.reader(io.StringIO(template.decode("utf-8-sig")),delimiter=";"))
    workspace=folder/(a.profile+".draft")
    action=a.command
    if hasattr(a,"filename"):
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,100}\.csv",a.filename):
            raise SystemExit("Supply a CSV basename inside ~/shoplab/exchange")
        path=folder/a.filename
        if path.is_symlink():
            raise SystemExit("Symbolic links are not allowed")
    if action in ("template","export"):
        data=template if action=="template" else workspace.read_bytes()
        with path.open("xb") as out:
            out.write(data)
        print(path,hashlib.sha256(data).hexdigest())
        return
    if action in ("import","validate"):
        if not path.is_file() or path.stat().st_size>8*1024*1024:
            raise SystemExit("Invalid file or size")
        raw=path.read_bytes()
    else:
        raw=workspace.read_bytes()
    rows=check(raw,header)
    print(f"{len(rows)} data records. Staging only. No business entries.")
    if action=="validate":
        return
    if action=="rows":
        for i,row in enumerate(rows,1):
            print(i,json.dumps(dict(zip(header,row)),ensure_ascii=False))
        return
    samples=check(template,header)
    if action=="import" and (not rows or any(row in samples for row in rows)):
        raise SystemExit("Empty file or sample record")
    if action in ("edit-row","delete-row"):
        if not 1<=a.row<=len(rows):
            raise SystemExit("Invalid row")
        print(json.dumps(rows[a.row-1]))
        if action=="edit-row":
            if a.field not in header:
                raise SystemExit("Unknown column")
            rows[a.row-1][header.index(a.field)]=a.value
        else:
            del rows[a.row-1]
    result=encode(header,rows)
    check(result,header)
    if input("Type profile to replace the current draft: ")!=a.profile:
        raise SystemExit("Cancelled")
    with tempfile.NamedTemporaryFile(dir=folder,delete=False) as out:
        out.write(result)
        out.flush()
        os.fsync(out.fileno())
    os.replace(out.name,workspace)
    print("Draft saved.",hashlib.sha256(result).hexdigest())
