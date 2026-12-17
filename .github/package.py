"""Build and test a native release archive."""

import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile
import zipfile

from notices import collect
from smoke import verify


def build_cli(binary, target):
    # Rust panic locations can include the absolute registry path. Use the
    # encoded form so a space in a directory stays part of the same flag.
    home = Path.home()
    cargo = Path(os.environ.get("CARGO_HOME") or home / ".cargo").absolute()
    paths = [(home, "/build/home"), (cargo, "/build/cargo"), (Path.cwd(), "/build/reverie-d")]
    flags = os.environ.get("CARGO_ENCODED_RUSTFLAGS")
    args = flags.split("\x1f") if flags else os.environ.get("RUSTFLAGS", "").split()
    for path, replacement in paths:
        for prefix in sorted({str(path), path.as_posix()}):
            args.append(f"--remap-path-prefix={prefix}={replacement}")
    if target.endswith("windows-msvc"):
        args.append("-Clink-arg=/PDBALTPATH:%_PDB%")
    subprocess.run(
        ["cargo", "build", "--locked", "--release", "--bin", "reverie"],
        env=dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(args)), check=True,
    )
    data = binary.read_bytes()
    for path in (home, cargo):
        for prefix in {str(path) + os.sep, path.as_posix() + "/"}:
            if prefix.encode() in data or prefix.encode("utf-16-le") in data:
                raise ValueError("Binary still contains a local home path")


def archive_readme(name, tag, work):
    # Guides live in the source tree. Point archive readers at the matching tag.
    text = Path(name).read_text(encoding="utf-8")
    url = f"https://github.com/catwalks/reverie-d/blob/{tag}/"
    text = re.sub(r"\]\((?=docs/|(?:CHANGELOG|CONTRIBUTING|SECURITY)\.md\b)", f"]({url}", text)
    dest = work / name
    dest.write_text(text, encoding="utf-8", newline="\n")
    return dest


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
    build_cli(binary, target)
    dist = Path("dist")
    dist.mkdir(exist_ok=True)
    name = f"reverie-d-{tag}-{target}" + (".zip" if windows else ".tar.gz")

    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        work = Path(tmp)
        files = [binary, Path("LICENSE")]
        files.extend(archive_readme(name, tag, work) for name in ("README.md", "README.zh-CN.md"))
        if Path("NOTICE").is_file():
            files.append(Path("NOTICE"))
        files.extend(collect(metadata, target, work))
        members = {p.name: p for p in files}
        members["START_HERE.md"] = Path(f"docs/user/releases/{tag}.md")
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
