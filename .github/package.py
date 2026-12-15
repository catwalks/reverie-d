"""Build and test a release archive from the native Cargo release build."""

import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import zipfile

from notices import collect
from smoke import verify


def package(target):
    compiler = subprocess.check_output(["rustc", "-vV"], text=True)
    if f"host: {target}" not in compiler.splitlines():
        raise SystemExit(f"Packaging requires a native {target} build")
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target,
    ]))
    [cli] = [p for p in metadata["packages"] if p["id"] in metadata["workspace_members"]
             and any(t["name"] == "reverie" and "bin" in t["kind"] for t in p["targets"])]
    version = cli["version"]
    tag = f"v{version}"
    if os.environ.get("RELEASE") == "true" and tag != os.environ["GITHUB_REF_NAME"]:
        raise SystemExit(f"Tag must be {tag}")

    windows = "windows" in target
    binary = Path(metadata["target_directory"]) / "release" / ("reverie.exe" if windows else "reverie")
    dist = Path("dist")
    dist.mkdir(exist_ok=True)
    name = f"reverie-d-{tag}-{target}" + (".zip" if windows else ".tar.gz")

    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        work = Path(tmp)
        files = [binary, Path("LICENSE"), Path("README.md"), Path("README.zh-CN.md")]
        if Path("NOTICE").is_file():
            files.append(Path("NOTICE"))
        files.extend(collect(metadata, target, work))
        members = {p.name: p for p in files}
        members["START_HERE.md"] = Path(f"docs/releases/{tag}.md")
        path = work / name
        if windows:
            with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
                for member, source in members.items():
                    archive.write(source, member)
        else:
            with tarfile.open(path, "w:gz") as archive:
                for member, source in members.items():
                    archive.add(source, arcname=member, recursive=False)
        verify(path, members, binary.name, version, target)
        path.replace(dist / name)
    print(f"Verified {dist / name}")


if __name__ == "__main__":
    package(os.environ["TARGET"])
