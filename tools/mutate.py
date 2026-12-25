#!/usr/bin/env python3
"""Breaks the code on purpose, to see whether a test notices. Each change goes into a copy of the repo of its own, a few
at a time, so nothing here is touched.

    tools/mutate.py [FILE OLD NEW]... [-- arguments for cargo test]

OLD has to be in FILE exactly once. Prints a line for each change: the tests that failed, or NOT NOTICED. Tests that
don't end have noticed it too. Exits 1 if a change wasn't noticed or couldn't be tried.
"""

import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

AT_ONCE = 4
LONGEST = 120  # seconds, building included
repo = Path(__file__).resolve().parent.parent


def copy_repo(to):
    # with what's built already, so that only the change is compiled. -c is a clone on APFS: it takes no time and no room
    (to / "target").mkdir()
    sources = [p for p in repo.iterdir() if p.name not in (".git", "target")]
    built = [p for p in [repo / "target/debug"] if p.exists()]
    for flags in ["-cR", "-R"]:
        copies = [(sources, to), (built, to / "target")]
        if all(subprocess.run(["cp", flags, *names, where], capture_output=True).returncode == 0 for names, where in copies if names):
            return
    raise SystemExit("couldn't copy the repo")


def try_one(change, cargo_args):
    file, old, new = change
    text = (repo / file).read_text()
    if text.count(old) != 1:
        return False, f"it's in {file} {text.count(old)} times"
    folder = Path(tempfile.mkdtemp(prefix="arc-host-mutant-"))
    try:
        copy_repo(folder)
        (folder / file).write_text(text.replace(old, new))
        command = ["nice", "cargo", "test", "--offline", "--no-fail-fast", *cargo_args]
        # in a group of its own, to end with everything it has started
        run = subprocess.Popen(command, cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True)
        try:
            out, errors = run.communicate(timeout=LONGEST)
        except subprocess.TimeoutExpired:
            os.killpg(run.pid, signal.SIGKILL)
            out, errors = run.communicate()
            said = set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. \w+", out, re.M))
            waits = set(re.findall(r"^test (\S+) has been running for over", out, re.M)) - said
            return True, "the tests don't end" + (": " + ", ".join(sorted(waits)) if waits else "")
    finally:
        shutil.rmtree(folder)
    failed = re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)
    if failed:
        return True, "noticed by " + ", ".join(sorted(set(failed)))
    if run.returncode:
        return False, "doesn't compile: " + "; ".join(re.findall(r"^error.*", errors, re.M)[:3])
    return False, "NOT NOTICED"


args = sys.argv[1:]
cargo_args = args[args.index("--") + 1 :] if "--" in args else []
args = args[: args.index("--")] if "--" in args else args
if not args or len(args) % 3:
    raise SystemExit(__doc__)
changes = [args[at : at + 3] for at in range(0, len(args), 3)]
is_good = True
with ThreadPoolExecutor(AT_ONCE) as pool:
    for change, (is_noticed, what) in zip(changes, pool.map(lambda change: try_one(change, cargo_args), changes)):
        is_good &= is_noticed
        print(f"{change[0]}: {' '.join(change[2].split())[:90]!r}\n    {what}", flush=True)
sys.exit(not is_good)
