# Install the Reverie-d CLI

[Documentation](README.md) · [First local proposal](GETTING_STARTED.md) · [Command reference](CLI.md)

The program is called `reverie` (`reverie.exe` on Windows). **v0.0.1 is an experimental developer preview.** You can run the simulator and observe local notes without an agent, a service or an API key.

## Build from a checkout

Check out the [Reverie-d source](https://github.com/catwalks/reverie-d) for the version you want to run. Use stable Rust with Cargo and a native C compiler and linker. The build compiles bundled SQLite and may download dependencies on the first run. From the directory containing the workspace `Cargo.toml` and `Cargo.lock`, run

```sh
cargo build --locked --release --bin reverie
```

Make that build available as `reverie` for this terminal session. Pick the command for your shell and stay in the same session for the tutorial.

**Linux and macOS**

```sh
export PATH="$PWD/target/release:$PATH"
```

**Windows PowerShell**

```powershell
$env:Path = (Resolve-Path .\target\release).Path + ";" + $env:Path
```

You can also run a single command from the checkout with Cargo. For example, `cargo run --locked -- sim --scenario resume --seed 42 --trace` passes everything after `--` to the CLI.

[Verify the build](#verify-the-cli) before continuing.

## Use a release archive

When a version is published, download its archive and `SHA256SUMS.txt` from the same [GitHub release](https://github.com/catwalks/reverie-d/releases). If the version has no published assets yet, [build from source](#build-from-a-checkout). The [release workflow](../.github/workflows/release.yml) expects these filenames for v0.0.1.

| Host | Archive |
| --- | --- |
| Linux x86-64, GNU | `reverie-d-v0.0.1-x86_64-unknown-linux-gnu.tar.gz` |
| macOS, Apple silicon | `reverie-d-v0.0.1-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `reverie-d-v0.0.1-x86_64-apple-darwin.tar.gz` |
| Windows x64 | `reverie-d-v0.0.1-x86_64-pc-windows-msvc.zip` |

Calculate the digest of the downloaded archive before extracting it. Run the matching command in the download directory, adjusting the version as needed.

| Host | Command |
| --- | --- |
| Linux | `sha256sum reverie-d-v0.0.1-x86_64-unknown-linux-gnu.tar.gz` |
| macOS, Apple silicon | `shasum -a 256 reverie-d-v0.0.1-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `shasum -a 256 reverie-d-v0.0.1-x86_64-apple-darwin.tar.gz` |
| Windows PowerShell | `Get-FileHash .\reverie-d-v0.0.1-x86_64-pc-windows-msvc.zip -Algorithm SHA256` |

Compare all 64 hexadecimal digits with the line for that exact filename in `SHA256SUMS.txt`. Letter case does not matter. Stop if the entry is missing or the values differ.

Extract into an empty directory. Place the executable in a trusted directory on your `PATH`, or run it directly from the extracted directory as `./reverie` or `.\reverie.exe`. Installation alone creates no home or login job.

## Verify the CLI

```sh
reverie --version
reverie sim --scenario resume --seed 42 --trace
```

For this preview the version line reads `reverie 0.0.1`. Look for `selected scenario passed` and the `0.750` winner under `resume/linked`. The simulation runs offline with built-in data and leaves your notes and settings untouched. [Follow the calculation](SIMULATION.md#worked-scenario--resume) or [try two local notes](GETTING_STARTED.md).

If the version differs, use `command -v reverie` in a POSIX shell or `Get-Command reverie` in PowerShell to check which executable you started.

## Replace or remove a build

For a manual home, finish any active writer and stop the foreground daemon before replacing the executable. If you registered a [login service](SERVICE.md#disable-restart-or-remove), remove its registration before moving the binary. Check [schema compatibility](MAINTENANCE.md#upgrade-and-rollback) before trying an older build.

Removing the executable leaves your [home and local history](CONFIGURATION.md#what-stays-on-disk) in place.
