#!/usr/bin/python3
# Co-author: OpenAI Codex. ShopLab projection, never copy internal rows to www.
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

root = Path.home() / "shoplab"
public = root / "www/catalog.json"
stamp = root / "run/catalog.loaded"
content = subprocess.check_output(
    [root / "bin/core-0827", "export-showcase"], timeout=10)
allowed = {"number", "name", "maker", "group", "groups", "features", "description", "specs",
           "variant", "gross", "image"}
items = json.loads(content)
if not isinstance(items, list) or any(set(row) != allowed for row in items):
    raise ValueError("Invalid catalog projection")
digest = hashlib.sha256(content).hexdigest()
changed = not public.exists() or public.read_bytes() != content
if changed:
    with tempfile.NamedTemporaryFile(dir=root, delete=False) as out:
        out.write(content)
    os.chmod(out.name, 0o644)
    os.replace(out.name, public)
if changed or not stamp.exists() or stamp.read_text() != digest:
    subprocess.run(["systemctl", "--user", "kill", "--kill-whom=main",
                    "--signal=HUP", "shoplab-seda.service"], check=True, timeout=5)
    stamp.write_text(digest)
