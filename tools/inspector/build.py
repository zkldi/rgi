import base64
import json
from pathlib import Path
import re
import subprocess

root = Path(__file__).resolve().parents[2]
target = "wasm32-unknown-unknown"
flags = [f"--remap-path-prefix={Path.home()}=/builder", f"--remap-path-prefix={root}=/rgi"]
config = f"target.{target}.rustflags=" + json.dumps(flags)
subprocess.run(["cargo", "build", "--locked", "--release", "--target", target, "--config", config,
                "-p", "rgi_inspector"], cwd=root, check=True)
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--filter-platform", target, "--format-version", "1"], cwd=root))
out = Path(metadata["target_directory"]) / target / "release"


def decoder_notices():
    packages = {p["id"]: p for p in metadata["packages"]}
    graph = {n["id"]: n["deps"] for n in metadata["resolve"]["nodes"]}
    pending = [next(p["id"] for p in packages.values() if p["name"] == "rgi_inspector")]
    visited = set()
    notices = {}
    while pending:
        ident = pending.pop()
        if ident in visited:
            continue
        visited.add(ident)
        pending.extend(d["pkg"] for d in graph[ident]
                       if any(k["kind"] is None for k in d["dep_kinds"]))
        p = packages[ident]
        if not p["source"]:
            continue
        directory = Path(p["manifest_path"]).parent
        files = [f for f in directory.iterdir()
                 if f.name.lower().startswith(("license", "licence", "copying", "notice", "copyright"))]
        label = f"{p['name']} {p['version']} ({p['license']})"
        for f in files:
            for path in ([f] if f.is_file() else f.rglob("*")):
                if path.is_file():
                    notices.setdefault(path.read_text().strip(), set()).add(label)
        if not files:
            notices.setdefault(p["license"], set()).add(label)
    return [{"packages": sorted(names), "notice": content} for content, names in sorted(notices.items())]


def encoded(path):
    return base64.b64encode(path.read_bytes()).decode("ascii")

examples = ["lr2/replay.rgi", "replay.rgi"]
assets = {
    "decoder": encoded(out / "rgi_inspector.wasm"),
    "notices": decoder_notices(),
    "examples": [{"name": name, "bytes": encoded(root / "fixtures" / name)} for name in examples],
    "schemas": {str(p.relative_to(root / "schemas").with_suffix("")): json.loads(p.read_bytes())
                for p in sorted((root / "schemas").rglob("*.json"))},
}
page = Path(__file__).with_name("index.html")
content = json.dumps(assets, separators=(",", ":"), ensure_ascii=True).replace("<", r"\u003c")
updated, count = re.subn(r'(<script type="application/json" id="assets">).*?(</script>)',
                         lambda m: m[1] + content + m[2], page.read_text(), count=1, flags=re.S)
if count != 1:
    raise ValueError("Missing inspector assets element")
page.write_text(updated)
