#!/usr/bin/env python3
"""Writes site/models.json from the Android catalogue (AsrCatalog.kt), the list the apps fetch and cache.
Run after editing the catalogue:  python3 scripts/gen-model-list.py"""
import json, re, sys, datetime, pathlib

root = pathlib.Path(__file__).resolve().parent.parent
src = (root / "app/src/main/kotlin/com/whispr/app/flow/AsrCatalog.kt").read_text()
body = src[src.index("val bundled: List<AsrModel> = listOf("):]
models = []
for block in re.split(r"\n        AsrModel\(\n", body)[1:]:
    head = re.match(r'\s*"([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)", "([^"]+)", Family\.(\w+),\s*"([^"]+)", (\d+),', block)
    if not head:
        sys.exit("cannot parse: " + block[:80])
    id_, name, maker, langs, summary, family, lic, ram = head.groups()
    files = [dict(name=n, url=u, size=int(s), sha256=h)
             for n, u, s, h in re.findall(r'AsrFile\("([^"]+)", "([^"]*)", (\d+)L, "([0-9a-f]{64})"\)', block)]
    m = dict(id=id_, name=name, maker=maker, languages=langs, summary=summary, family=family,
             license=lic, ramMb=int(ram), files=files)
    a = re.search(r'archiveUrl = "([^"]+)", archiveSha256 = "([0-9a-f]{64})", archiveSize = (\d+)L', block)
    if a:
        m.update(archiveUrl=a[1], archiveSha256=a[2], archiveSize=int(a[3]))
    w = re.search(r'whisperPrefix = "([^"]*)", whisperLanguage = "([^"]*)"', block)
    if w:
        m.update(whisperPrefix=w[1], whisperLanguage=w[2])
    models.append(m)

out = {"schema": 1, "updated": datetime.date.today().isoformat(), "models": models}
(root / "site").mkdir(exist_ok=True)
(root / "site/models.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
print(len(models), "models ->", "site/models.json")
