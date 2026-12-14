# Contributing

For major changes, please discuss the design in an issue first. Fork the
repository, work on a short-lived branch such as `fix/startup` and open a
pull request against main. Use a Conventional Commit title such as
"fix(windows): handle spaces in paths". Explain how you tested the change.
The maintainer reviews contributions and squash-merges accepted PRs once
all checks pass and conversations are resolved.

## Rust checks

Use stable Rust with rustfmt and Clippy. Commit the root Cargo.toml and
Cargo.lock together. The package workflow expects a binary named reverie-d.
Until the first crate lands, CI exercises packaging on a disposable Cargo
example. Release builds always require real sources.

    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo test --locked --workspace
    cargo build --locked --release --bin reverie-d

## Maintainer release checklist

1. Update the package version, lockfile and changelog via PR. Wait for CI
   on the merged main commit. Use SemVer, for example 0.1.0 or 0.1.0-rc.1.
2. From a clean checkout, substitute the chosen version below. Check the
   commit before pushing the new tag. Never reuse a published version.

       git switch main
       git pull --ff-only
       git log -1
       git tag -a v0.1.0 -m "Release v0.1.0"
       git push origin v0.1.0

3. The workflow verifies main ancestry and version, repeats the checks and
   packages Linux x64, Windows x64 and macOS Intel and Apple Silicon builds.
   It creates an unpublished GitHub release with generated notes.
4. Review the draft, verify the four archives against SHA256SUMS.txt
   (on Linux, run "sha256sum -c SHA256SUMS.txt"), smoke-test the binaries,
   check the prerelease flag and publish manually.
