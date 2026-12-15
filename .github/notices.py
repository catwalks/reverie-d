"""Collect the notices shipped with the locked, target-specific Cargo graph."""

from pathlib import Path
import re
import subprocess


def crate_notices(package):
    name = package["name"]
    version = package["version"]
    license_id = package["license"]
    root = Path(package["manifest_path"]).parent
    files = {
        p for p in root.iterdir()
        if p.is_file() and p.name.upper().startswith(
            ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")
        )
    }
    if package["license_file"]:
        files.add(root / package["license_file"])
    # granit-parser's LICENSE refers to additional inherited license texts.
    files.update(p for p in (root / ".licenses").glob("*") if p.is_file())

    yield f"{name} {version} ({license_id})"
    yield f"Source: https://static.crates.io/crates/{name}/{name}-{version}.crate"
    if name in {"objc2-core-foundation", "objc2-io-kit"} and not files:
        # The published framework bindings omit their shared repository license.
        if version != "0.3.2" or license_id != "Zlib OR Apache-2.0 OR MIT":
            raise ValueError(f"Review the changed license of {name}")
        yield "Distributed under Apache-2.0. See the accompanying LICENSE."
        yield "https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md"
        return
    if not files or not (license_id or package["license_file"]):
        raise ValueError(f"Review missing license information for {name} {version}")
    if name == "libsqlite3-sys":
        header = (root / "sqlite3/sqlite3.h").read_text(encoding="utf-8")
        sqlite = re.search(r'^#define SQLITE_VERSION\s+"([^"]+)"', header, re.M)
        if not sqlite:
            raise ValueError("Cannot identify the bundled SQLite version")
        yield f"Bundled SQLite {sqlite[1]} (public domain) https://sqlite.org/copyright.html"
    for path in sorted(files):
        yield f"--- {path.relative_to(root).as_posix()} ---"
        text = path.read_text(encoding="utf-8")
        if not text.strip():
            raise ValueError(f"Empty notice in {name} {version}")
        yield text


def collect(metadata, target, directory):
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    library = Path(sysroot) / "share/doc/rust/COPYRIGHT-library.html"
    notices = directory / "THIRD_PARTY_NOTICES.txt"
    with notices.open("w", encoding="utf-8", newline="\n") as out:
        print(f"Reverie-d third-party notices for {target}", file=out)
        print("Includes build dependencies and optional components in the resolved graph.", file=out)
        print("See COPYRIGHT-library.html for the Rust standard library.", file=out)
        print("Unmodified crate sources, including MPL-2.0 components, are available", file=out)
        print("from the version-specific source URLs below.", file=out)
        for package in metadata["packages"]:
            if package["id"] in metadata["workspace_members"]:
                continue
            if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
                raise ValueError(f"Review the source of {package['name']}")
            print("\n" + "=" * 72, file=out)
            for line in crate_notices(package):
                print(line, file=out)
    return [notices, library]
