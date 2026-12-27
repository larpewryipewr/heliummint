"""Collect attribution from the locked dependency sources for a Linux package."""
import json
from pathlib import Path
import shutil
import subprocess
import sys

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
target = next(line.split(": ")[1] for line in subprocess.check_output(
    ["rustc", "-vV"], text=True).splitlines() if line.startswith("host: "))
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
    "--filter-platform", target
]))
index = []
for pkg in sorted(metadata["packages"], key=lambda p: p["name"]):
    if not pkg["source"]:
        continue
    name = pkg["name"] + "-" + pkg["version"]
    index.append(f"{name}   {pkg['license']}   https://crates.io/crates/{pkg['name']}/{pkg['version']}")
    origin = Path(pkg["manifest_path"]).parent
    destination = out / name
    for f in origin.iterdir():
        if f.is_file() and f.name.lower().startswith(("license", "copying", "notice", "copyright")):
            destination.mkdir(exist_ok=True)
            shutil.copyfile(f, destination / f.name)
    if "LGPL" in (pkg["license"] or ""):
        shutil.copytree(origin, destination / "source",
                        ignore=shutil.ignore_patterns(".cargo-ok", ".cargo_vcs_info.json"))
        lgpl = Path("/usr/share/common-licenses/LGPL-2.1")
        if lgpl.is_file():
            shutil.copyfile(lgpl, destination / "LGPL-2.1")
(out / "INDEX.txt").write_text("\n".join(index) + "\n", encoding="utf-8")
