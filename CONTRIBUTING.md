# Contributing

For major changes, please discuss the design in an issue first. Fork the
repository, work on a short-lived branch such as `fix/startup` and open a
pull request against main. Use a Conventional Commit title such as
"fix(windows): handle spaces in paths". Explain how you tested the change.
The maintainer reviews contributions and squash-merges accepted PRs once
all checks pass and conversations are resolved.

## Documentation

Keep installation, usage and release notes in [docs/user/](docs/user/README.md). Keep designs, plans, qualification and experiment reports in [docs/developer/](docs/developer/README.md). Link new pages from the relevant index. Both trees ship in the public source repository. Never add private recordings or study state.

## Rust checks

Use stable Rust with rustfmt and Clippy. Commit the root Cargo.toml and
Cargo.lock together. The release archives use the project name `reverie-d`
and contain the `reverie` CLI (`reverie.exe` on Windows).

    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo test --locked --workspace
    cargo build --locked --release --bin reverie

## Dependency audit

The [RustSec check](.github/workflows/audit.yml) audits the entire workspace
lockfile, including dependencies for other platforms. It runs in CI, before
drafting a release and daily on the default branch. A failed audit blocks
Required CI and draft creation. The scheduled run can catch new advisories
even when the code hasn't changed.

To reproduce the check in a trusted checkout, use
[`cargo-audit`](https://rustsec.org/) with network access.

```sh
cargo install cargo-audit --locked --version 0.23.0
cargo audit --file Cargo.lock --deny warnings
```

For a finding, read the advisory and check how the crate enters the build
with `cargo tree --locked --target all -i CRATE`. Review fixes, update the
lockfile and rerun the audit and Rust checks. Review build tools and bundled
native libraries separately. A clean report covers known RustSec advisories
at the time of the check.

## Before sharing a branch or archive

Use synthetic fixtures in temporary homes. Keep notes, state databases,
identity files, real service logs and private reports out of Git. Follow the
[permission model](SECURITY.md#permission-model) when changing what can be
read, stored, displayed or sent to another process.

From a full clone, fetch the branches and tags you intend to review. Inspect
historical paths and author and committer addresses locally. Use
[Gitleaks](https://github.com/gitleaks/gitleaks) v8 to scan history and an
extracted release archive. Keep the reports private.

```sh
git log --all --full-history --format='%h %ae %ce %s' --name-status
gitleaks git --redact --log-opts="--all --full-history" .
gitleaks dir --redact /path/to/extracted-archive
```

Review deleted files and commit messages as well as the current diff.
Inspect the actual archive contents, including notices and documentation.
If a secret was exposed, revoke or rotate it promptly and
[report privately](SECURITY.md#report-a-vulnerability). Removing a file
from the latest tree leaves earlier copies in history.

## Maintainer release checklist

1. In the release PR, update the workspace version, lockfile, changelog and
   [archive names and verification examples](docs/user/INSTALL.md). Write
   `docs/user/releases/v<VERSION>.md` using the [first release](docs/user/releases/v0.0.1.md)
   as a model. Use absolute links to the tag so the notes also work as the
   archive's `START_HERE.md`. Check the [local package](#test-a-package-locally),
   [review history and contents](#before-sharing-a-branch-or-archive) and
   wait for Required CI on the merged main commit.
2. From a clean checkout, substitute the chosen version below. Check the
   commit before pushing the new tag. Never reuse a published version.

       git switch main
       git pull --ff-only
       git log -1
       git tag -a v0.0.2 -m "Release v0.0.2"
       git push origin v0.0.2

3. The [tag workflow](.github/workflows/release.yml) checks main ancestry
   and the exact version, then repeats the [four native builds](.github/workflows/build.yml).
   Only the draft job can request provenance and write the GitHub release.
   It attests the four archives and checksum file and creates an unpublished
   draft with the packaged notes and GitHub's generated changes.
4. Inspect the draft and verify all five assets. With all assets in one
   directory on Linux, run `sha256sum -c SHA256SUMS.txt` and follow the
   [provenance check](docs/user/INSTALL.md#verify-a-download) for each archive.
   Check the download links, release notes and prerelease flag. A tag like
   `v0.0.2-rc.1` is marked as a prerelease automatically. Plain `v0.0.2`
   needs an explicit selection if you want that label. Publish manually.

If a check fails, keep the draft unpublished. Retry a transient failure at
the same commit. For a source or packaging fix, use a new PR and version.
Leave protected tags in place.

## Test a package locally

Use stable Rust and Python 3.12. The packaging script uses the Python
standard library. From the workspace root in a POSIX shell, run

```sh
TARGET="$(rustc -vV | sed -n 's/^host: //p')" python3 -B .github/package.py
```

The [packager](.github/package.py) builds a native archive under `dist/`.
It remaps Rust source paths and checks the executable for the builder's
home and Cargo directory. Ordinary Cargo builds can contain local paths.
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
