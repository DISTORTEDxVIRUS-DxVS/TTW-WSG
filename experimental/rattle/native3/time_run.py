"""Run the native worker once and time it without toolchain setup."""
import pathlib
import subprocess
import sys
import time

exe, plans, base, salvo, output = map(pathlib.Path,sys.argv[1:])
if output.exists():
    raise FileExistsError(output)
started = time.monotonic()
with subprocess.Popen([exe,plans,base,salvo,output], stdout=subprocess.PIPE, text=True) as child:
    last = ""
    for line in child.stdout:
        last = line.rstrip()
        print(f"{time.monotonic()-started:.3f}s  {last}",flush=True)
    result = child.wait()
elapsed=time.monotonic()-started
if result or last!="Native total: 206628 files verified":
    raise RuntimeError(f"extraction failed with status {result}, last output {last}")
print(f"Native Rattle total 206628 files {elapsed:.3f}s")
