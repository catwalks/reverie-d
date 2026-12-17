#!/usr/bin/python3 -ISB
"""Per-invocation client. No credentials, evaluator, rule interpreter or observations."""
import json
import os
from pathlib import Path
import sys
import time

args = sys.argv[1:]
if args != ["preview"] and not (len(args) == 2 and args[0] == "inspect"):
    sys.exit("usage: /spark preview | /spark inspect REF")
token = os.urandom(12).hex()
tmp = Path("/work/notes/.spark-" + token)
with tmp.open("x") as out:
    json.dump({"id": token, "args": args}, out)
tmp.replace("/work/notes/.spark-request")
response = Path("/spark-results") / token
for _ in range(250):
    if response.exists():
        print(response.read_text())
        break
    time.sleep(0.02)
else:
    sys.exit("unavailable")
