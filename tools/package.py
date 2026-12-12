"""Archive only the release binary, user docs and license notices."""
import json
import subprocess
import tarfile
import zipfile
from pathlib import Path


def output(*args):
    return subprocess.check_output(args, encoding="utf-8")


host = output("rustc", "-vV").split("host: ")[1].splitlines()[0]
metadata = json.loads(output("cargo", "metadata", "--locked", "--offline",
                             "--format-version", "1", "--filter-platform", host))
dist = Path("dist")
dist.mkdir(exist_ok=True)
notices = dist / "THIRD-PARTY.txt"
with notices.open("w", encoding="utf-8", newline="\n") as f:
    for crate in metadata["packages"]:
        if not crate["source"]:
            continue
        root = Path(crate["manifest_path"]).parent
        files = sorted(p for p in root.iterdir() if p.is_file() and
                       p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
        if not files:
            raise RuntimeError(f"Missing license for {crate['name']}")
        print(f"\n{'=' * 72}\n{crate['name']} {crate['version']}  {crate['license']}", file=f)
        for path in files:
            print(f"\n--- {path.name} ---\n{path.read_text(encoding='utf-8')}", file=f)

windows = "windows" in host
exe = Path("target/release") / ("servetill.exe" if windows else "servetill")
files = [exe, Path("LICENSE"), Path("README.md"), Path("README.zh-CN.md"), notices]
name = "servetill-" + host
if windows:
    with zipfile.ZipFile(dist / (name + ".zip"), "w", zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            archive.write(path, path.name)
else:
    with tarfile.open(dist / (name + ".tar.gz"), "w:gz") as archive:
        for path in files:
            archive.add(path, arcname=path.name)
print("Packaged", name)
