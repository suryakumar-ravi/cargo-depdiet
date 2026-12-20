"""Render a scan without copying workspace paths or untrusted Markdown."""
import json
import re
import sys

def safe(value):
    return re.sub(r"[^A-Za-z0-9._+ -]", "", value)

with open(sys.argv[1], encoding="utf8") as source:
    scan = json.load(source)
print("## DepDiet workspace report")
print(f"{len(scan['packages'])} active packages · {len(scan['direct'])} direct · {len(scan['duplicates'])} names with multiple versions")
print("\n| Direct dependency | Reachable packages | Defaults enabled |")
print("|---|---:|---|")
for row in scan["direct"][:10]:
    name = safe(row["package"].split(" (")[0])
    enabled = "Yes" if row["default_enabled"] else "No"
    print(f"| `{name}` | {int(row['reachable'])} | {enabled} |")
if scan["duplicates"]:
    print("\n### Multiple versions")
    for name, versions in list(scan["duplicates"].items())[:20]:
        print(f"- `{safe(name)}` {safe(' '.join(versions))}")
print("\nBranches can overlap. Run `cargo depdiet --verify` locally on trusted changes before removing dependencies.")
