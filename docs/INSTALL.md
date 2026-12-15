# Install the Reverie-d CLI

[Documentation](README.md) · [First local proposal](GETTING_STARTED.md) · [Command reference](CLI.md)

The program is called `reverie` (`reverie.exe` on Windows). **v0.0.1 is an experimental developer preview.** You can run the simulator and observe local notes without an agent, a service or an API key.

[Choose a release archive](#use-a-release-archive) or [build from a checkout](#build-from-a-checkout). Both produce the same CLI. Installing it starts no service. [Unattended operation is still undergoing qualification](QUALIFICATION.md).

## Use a release archive

When a version is published, download its archive and `SHA256SUMS.txt` from the same [GitHub release](https://github.com/catwalks/reverie-d/releases). Choose a file named `reverie-d-v…` under **Assets**. GitHub’s two **Source code** downloads require a build. If the version has no published assets yet, [build from source](#build-from-a-checkout). See the [v0.0.1 release notes](releases/v0.0.1.md) for the first preview.

| Host | Archive |
| --- | --- |
| Linux x86-64, GNU | `reverie-d-v0.0.1-x86_64-unknown-linux-gnu.tar.gz` |
| macOS, Apple silicon | `reverie-d-v0.0.1-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `reverie-d-v0.0.1-x86_64-apple-darwin.tar.gz` |
| Windows x64 | `reverie-d-v0.0.1-x86_64-pc-windows-msvc.zip` |

**Linux compatibility.** The x86-64 GNU build targets Ubuntu 24.04 (glibc 2.39) and uses the system glibc and `libgcc_s`. SQLite is bundled. Use `getconf GNU_LIBC_VERSION` to check your system. On older distributions or musl-based systems, prefer a local build. This archive has no ARM or musl variant.

**Desktop signing.** The preview has no Apple Developer ID signature, notarization or Windows Authenticode signature. macOS or Windows may warn about or block a downloaded executable. Follow your device policy. If it prevents running the archive, consider a reviewed local build. See [Apple’s Developer ID guidance](https://developer.apple.com/help/account/certificates/create-developer-id-certificates) and [Microsoft’s signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options).

## Verify a download

Calculate the digest of the downloaded archive before extracting it. Run the matching command in the download directory, adjusting the version as needed.

| Host | Command |
| --- | --- |
| Linux | `sha256sum reverie-d-v0.0.1-x86_64-unknown-linux-gnu.tar.gz` |
| macOS, Apple silicon | `shasum -a 256 reverie-d-v0.0.1-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `shasum -a 256 reverie-d-v0.0.1-x86_64-apple-darwin.tar.gz` |
| Windows PowerShell | `Get-FileHash .\reverie-d-v0.0.1-x86_64-pc-windows-msvc.zip -Algorithm SHA256` |

Compare all 64 hexadecimal digits with the line for that exact filename in `SHA256SUMS.txt`. Letter case does not matter. Stop if the entry is missing or the values differ.

For an independent check of the build origin, use a [GitHub CLI with attestation verification](https://cli.github.com/manual/gh_attestation_verify). Run this in the download directory, substituting the filename for your platform. This check contacts GitHub and requires GitHub CLI authentication.

```sh
gh attestation verify reverie-d-v0.0.1-x86_64-unknown-linux-gnu.tar.gz --repo catwalks/reverie-d --signer-workflow catwalks/reverie-d/.github/workflows/release.yml --source-ref refs/tags/v0.0.1
```

The [release workflow](../.github/workflows/release.yml) requests provenance for the four binary archives and `SHA256SUMS.txt`. A matching checksum confirms the archive agrees with the downloaded list. The attestation links the archive to the workflow and tag. Investigate a failed verification before running the download.

## Run the extracted executable

Extract the archive into an empty directory. Open `START_HERE.md` for the offline example and links to the matching documentation. The archive includes both READMEs, the project license, dependency notices and Rust standard library notices.

**Linux and macOS** users can run `./reverie --version` from that directory. To install for your account, first check for an existing build, then copy the executable when ready.

```sh
mkdir -p "$HOME/.local/bin"
install -m 755 reverie "$HOME/.local/bin/reverie"
export PATH="$HOME/.local/bin:$PATH"
```

**Windows PowerShell** users can run `.\reverie.exe --version`. Keep the executable in a trusted, stable directory. To use it as `reverie` for the current session, run the following from that directory.

```powershell
$env:Path = (Get-Location).Path + ";" + $env:Path
```

The PATH changes above apply to the current terminal. Installation alone creates no home or login job.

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
