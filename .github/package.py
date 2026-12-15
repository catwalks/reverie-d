import json
import os
from pathlib import Path
import subprocess
import tarfile
import zipfile

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
))
cli = "reverie"
[package] = [p for p in metadata["packages"] if any(
    t["name"] == cli and "bin" in t["kind"] for t in p["targets"]
)]
version = "v" + package["version"]
if os.environ["RELEASE"] == "true" and version != os.environ["GITHUB_REF_NAME"]:
    raise SystemExit(f"Tag must be {version}")
target = os.environ["TARGET"]
windows = "windows" in target
binary = Path("target/release") / (f"{cli}.exe" if windows else cli)
files = [binary, Path("LICENSE")]
files.extend(p for p in (Path("README.md"), Path("README.zh-CN.md"), Path("NOTICE")) if p.is_file())
Path("dist").mkdir(exist_ok=True)
base = f"dist/reverie-d-{version}-{target}"
if windows:
    with zipfile.ZipFile(base + ".zip", "w", zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            archive.write(path, path.name)
else:
    with tarfile.open(base + ".tar.gz", "w:gz") as archive:
        for path in files:
            archive.add(path, arcname=path.name)
