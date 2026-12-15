# Contributing

For major changes, please discuss the design in an issue first. Fork the
repository, work on a short-lived branch such as `fix/startup` and open a
pull request against main. Use a Conventional Commit title such as
"fix(windows): handle spaces in paths". Explain how you tested the change.
The maintainer reviews contributions and squash-merges accepted PRs once
all checks pass and conversations are resolved.

## Rust checks

Use stable Rust with rustfmt and Clippy. Commit the root Cargo.toml and
Cargo.lock together. The release archives use the project name `reverie-d`
and contain the `reverie` CLI (`reverie.exe` on Windows).

    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo test --locked --workspace
    cargo build --locked --release --bin reverie

## Maintainer release checklist

1. In the release PR, update the workspace version, lockfile, changelog and
   [archive names and verification examples](docs/INSTALL.md). Write
   `docs/releases/v<VERSION>.md` using the [first release](docs/releases/v0.0.1.md)
   as a model. Use absolute links to the tag so the notes also work as the
   archive's `START_HERE.md`. Check the [local package](#test-a-package-locally)
   and wait for Required CI on the merged main commit.
2. From a clean checkout, substitute the chosen version below. Check the
   commit before pushing the new tag. Never reuse a published version.

       git switch main
       git pull --ff-only
       git log -1
       git tag -a v0.0.1 -m "Release v0.0.1"
       git push origin v0.0.1

3. The [tag workflow](.github/workflows/release.yml) checks main ancestry
   and the exact version, then repeats the [four native builds](.github/workflows/build.yml).
   Only the draft job can request provenance and write the GitHub release.
   It attests the four archives and checksum file and creates an unpublished
   draft with the packaged notes and GitHub's generated changes.
4. Inspect the draft and verify all five assets. With all assets in one
   directory on Linux, run `sha256sum -c SHA256SUMS.txt` and follow the
   [provenance check](docs/INSTALL.md#verify-a-download) for each archive.
   Check the download links, release notes and prerelease flag. A tag like
   `v0.0.1-rc.1` is marked as a prerelease automatically. Plain `v0.0.1`
   needs an explicit selection if you want that label. Publish manually.

If a check fails, keep the draft unpublished. Retry a transient failure at
the same commit. For a source or packaging fix, use a new PR and version.
Leave protected tags in place.

## Test a package locally

Use stable Rust and Python 3.12. The packaging script uses the Python
standard library. From the workspace root in a POSIX shell, run

```sh
cargo build --locked --release --bin reverie
TARGET="$(rustc -vV | sed -n 's/^host: //p')" python3 -B .github/package.py
```

The [packager](.github/package.py) builds a native archive under `dist/`.
The [smoke test](.github/smoke.py) extracts it, compares its files with
the inputs, checks the CLI version, repeats the offline simulation and tries
a preview and one poll in a temporary home. It never registers a service.
On Linux, `readelf` from binutils checks the glibc references and linked
libraries. CI also runs the extracted archive in a clean Ubuntu 24.04
container with networking off.

Review the generated `THIRD_PARTY_NOTICES.txt` when dependencies change.
The [collector](.github/notices.py) uses the locked graph for each target,
including build dependencies, and adds upstream texts and exact crate
source links. Check bundled native code and inherited notices separately.
Rust's `COPYRIGHT-library.html` comes from the active toolchain.
