# Your first local proposal

[Documentation](README.md) · [Install](INSTALL.md) · [Configuration](CONFIGURATION.md) · [Troubleshooting](TROUBLESHOOTING.md)

*Why does the nightly backup fail after sleep?* Start with that open task, add a clue from the scheduler and see why the two notes matter more together. Then check off the task and watch the proposal disappear.

Use a text editor and a terminal where [`reverie` is on your PATH](INSTALL.md). This exercise uses only the files you create here. You can stop after the preview without saving observation history. No part of the exercise launches an agent or installs a service.

## Create a disposable home

Choose one block. Keep the same terminal open. The last command prints the directory to open in your editor. All file paths below are relative to that directory.

**Linux or macOS**

```sh
demo=$(mktemp -d) &&
REVERIE_HOME=$(cd "$demo" && pwd -P) &&
export REVERIE_HOME &&
reverie init --seed 42 &&
mkdir "$REVERIE_HOME/notes" "$REVERIE_HOME/lexicon/loops" "$REVERIE_HOME/lexicon/jobs" &&
printf '%s\n' "$REVERIE_HOME"
```

**Windows PowerShell**

```powershell
$env:REVERIE_HOME = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
reverie init --seed 42
if ($LASTEXITCODE -ne 0) { throw "Initialization failed" }
foreach ($dir in "notes", "lexicon/loops", "lexicon/jobs") {
    New-Item -ItemType Directory -Path (Join-Path $env:REVERIE_HOME $dir) | Out-Null
}
$env:REVERIE_HOME
```

Expect `init created=12 preserved=0 unapproved_basal=0`. If initialization fails or reports preserved files, stop and [check the home](TROUBLESHOOTING.md#setup-and-input-errors).

```sh
reverie dry-run
```

The last line should read `quiet  no_memory_files`. A new home contains nine general-purpose cards. It has no permission to read notes yet.

## Define the question and the clue

A card gives Reverie-d a phrase to recognize and wording it can display. Save these two files as UTF-8 without a byte order mark. Each file must start with the first `---` line. Keep the cards separate from the notes they will match.

**`lexicon/loops/backup.md`**

```markdown
---
id: loops/backup
kind: open_loop
aliases: ["nightly backup"]
related: [jobs/resume]
---
Why does the nightly backup fail after sleep?
```

**`lexicon/jobs/resume.md`**

```markdown
---
id: jobs/resume
kind: concept
aliases: ["resume boundary", "休眠恢复"]
---
Scheduled work can cross a suspend/resume boundary.
```

The first card matches only an unchecked task. Its `related` field lets the gate consider the two cards together. The second card matches a phrase in ordinary prose.

### Approve these two revisions

Review the wording, aliases and relation above in your saved files. If you approve them, run the matching block **once** in this fresh home. It appends the SHA-256 digest of each file to the existing `[approved]` table. A later edit, even a line-ending change, requires [reviewing the new revision](PROJECTION.md#approved-card-revisions).

**Linux or macOS**

```sh
(
  cd "$REVERIE_HOME/lexicon" || exit 1
  for id in loops/backup jobs/resume
  do
    if command -v sha256sum >/dev/null
    then
      digest=$(sha256sum "$id.md") || exit 1
    else
      digest=$(shasum -a 256 "$id.md") || exit 1
    fi
    printf '"%s" = "%s"\n' "$id" "${digest%% *}"
  done >> approved.toml
)
```

**Windows PowerShell**

```powershell
$lexicon = Join-Path $env:REVERIE_HOME "lexicon"
foreach ($id in "loops/backup", "jobs/resume") {
    $file = Join-Path $lexicon "$id.md"
    $digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash
    $line = '"{0}" = "{1}"' -f $id, $digest.ToLowerInvariant()
    Add-Content -LiteralPath (Join-Path $lexicon "approved.toml") -Encoding ASCII -Value $line
}
```

## Try one note, then two

In `consent.toml`, change only the existing `roots = []` line under `[memory]` to `roots = ["notes"]`. This permits reading Markdown files directly inside the new `notes` directory.

Save this task in **`notes/task.md`**.

```markdown
- [ ] Investigate the nightly backup failure.
```

```sh
reverie dry-run --trace
```

Expect `quiet  below_threshold`. The phrase *nightly backup* scores 0.65. The gate needs 0.70.

Now save this independent observation in **`notes/clue.md`**.

```markdown
The scheduler lost a timer at the resume boundary.
```

```sh
reverie dry-run --trace
reverie status
```

Look for these lines at the end of the preview.

```text
preview  0.85  ref_0001 ref_0002
[jobs/resume] Scheduled work can cross a suspend/resume boundary.
[loops/backup] Why does the nightly backup fail after sleep?
```

The second phrase also scores 0.65. Two distinct origins support this related pair, so its score is `(0.65 + 0.65) / 2 + 0.20 = 0.85`. The displayed sentences come from the approved cards. The references stand in for the two fragments.

`status` still says `state=unobserved`. Each preview starts with empty history and spends no wake budget. This reproduces the [simulation’s memory-only control](SIMULATION.md#worked-scenario--resume). The 0.75 result in `resume/linked` used an hour-old question and a new feed item.

## Save one observation

This optional step writes local history to `state.db`. Both commands finish on their own.

```sh
reverie daemon --once
reverie status
```

Look for `mode=observation_only`, `resume_grace` and `state=observed`. The pair still scores 0.85. A new daemon waits through a 30-second grace period before allowing routine proposals. Each `--once` starts that period again. To see the next poll after grace, run [the foreground observer](OBSERVATION.md#try-it) and stop it with Ctrl+C.

## Close the task

Change `- [ ]` to `- [x]` in `notes/task.md`, save it and run

```sh
reverie dry-run --trace
```

The trace now shows `checked=1` and `quiet  below_threshold`. Only the scheduler clue remains. If you saved an observation, `status` still shows the earlier decision until you run another successful scan.

When finished, close the terminal to discard the temporary environment setting. You can delete the disposable directory printed at the start after verifying its contents. No background job needs removal.

Next, [choose a private home](CONFIGURATION.md) for your own notes or [explore how copying, conflicts and aliases affect the score](PROJECTION.md#acceptance-cases).
