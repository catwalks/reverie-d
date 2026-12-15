"""Check the files users receive, including an isolated run of the packaged CLI."""

import json
from pathlib import Path
import os
import re
import subprocess
import tarfile
import tempfile
import zipfile


def check(condition, problem):
    if not condition:
        raise ValueError(problem)


def check_linux(binary):
    # Keep the GNU/Linux archive usable with the documented Ubuntu 24.04 baseline.
    info = subprocess.check_output(["readelf", "--version-info", binary], text=True)
    versions = [tuple(map(int, v.split("."))) for v in re.findall(r"GLIBC_([0-9.]+)", info)]
    check(versions and max(versions) <= (2, 39), "Unexpected glibc requirements")
    dynamic = subprocess.check_output(["readelf", "-dW", binary], text=True)
    libraries = set(re.findall(r"\(NEEDED\).*?\[([^]]+)\]", dynamic))
    allowed = {"libc.so.6", "libgcc_s.so.1", "libm.so.6", "ld-linux-x86-64.so.2"}
    check(libraries and libraries <= allowed, f"Review Linux dependencies: {libraries}")
    print("Highest glibc reference", max(versions), "libraries", sorted(libraries))


def verify(path, members, executable, version, target):
    with tempfile.TemporaryDirectory(prefix="reverie archive ") as tmp:
        root = Path(tmp).resolve()
        unpacked = root / "unpacked"
        if path.suffix == ".zip":
            with zipfile.ZipFile(path) as archive:
                check(sorted(archive.namelist()) == sorted(members), "Unexpected ZIP contents")
                archive.extractall(unpacked)
        else:
            with tarfile.open(path, "r:gz") as archive:
                check(sorted(archive.getnames()) == sorted(members), "Unexpected tar contents")
                check(all(m.isfile() for m in archive), "Expected only regular files")
                archive.extractall(unpacked, filter="data")
        for name, source in members.items():
            check((unpacked / name).read_bytes() == source.read_bytes(), f"Changed file: {name}")

        binary = unpacked / executable
        if target == "x86_64-unknown-linux-gnu":
            check_linux(binary)
        home = root / "disposable home"

        def run(*args):
            return subprocess.check_output(
                [binary, *args], cwd=unpacked, timeout=60,
                env=dict(os.environ, REVERIE_HOME=str(home)),
            )

        check(run("--version").decode().strip() == f"reverie {version}", "Wrong CLI version")
        scenario = ("sim", "--scenario", "resume", "--seed", "42", "--json")
        report = run(*scenario)
        check(json.loads(report)["coverage"] == "selected scenario passed", "Simulation failed")
        check(report == run(*scenario), "Simulation results changed on repeat")
        check(not home.exists(), "Simulation created a home")

        run("init", "--seed", "42")
        preview = json.loads(run("dry-run", "--json"))
        check(preview["decision"] == "no_memory_files" and preview["preview"] is None,
              "Unexpected default preview")
        check(not (home / "state.db").exists(), "Preview created history")
        poll = json.loads(run("daemon", "--once", "--json"))
        check(poll["mode"] == "observation_only", "Unexpected default mode")
        status = json.loads(run("status", "--json"))
        check(status["state"] == "observed" and not status["running"], "Poll did not persist")
