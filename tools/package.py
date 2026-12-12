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
        # These crates link to the workspace LICENSE.md outside the crates.io archive.
        # All four locked revisions use the same notice. Choose MIT for dispatch2.
        if not files and (crate["name"], crate["version"]) in {
            ("block2", "0.6.2"), ("dispatch2", "0.3.1"),
            ("objc2", "0.6.5"), ("objc2-encode", "4.1.0"),
        } and crate["repository"] == "https://github.com/madsmtm/objc2":
            revision = json.loads((root / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
            print(f"https://github.com/madsmtm/objc2/blob/{revision}/LICENSE.md", file=f)
            files = [Path("tools/licenses/objc2.md"), Path("tools/licenses/objc2-MIT.txt")]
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
