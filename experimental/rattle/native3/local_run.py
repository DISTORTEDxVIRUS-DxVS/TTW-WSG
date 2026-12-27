"""One timed Linux-local pass. Only removes the fresh run after verification."""
from pathlib import Path
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile

def main():
    root = (Path.home() / "p4").resolve(strict=True)
    label = sys.argv[1]
    binaries = {"old": Path.home()/"native3"/"wsg-native", "new": root/"native3"/"wsg-native"}
    exe = binaries[label]
    print("Binary", label, hashlib.sha256(exe.read_bytes()).hexdigest(),flush=True)
    if shutil.disk_usage(root).free < 180*2**30:
        raise RuntimeError("insufficient free space")
    stage = Path(tempfile.mkdtemp(dir=root, prefix="scratch-"))
    out = stage/"files"
    os.sync()
    subprocess.run([sys.executable, root/"native3"/"time_run.py", exe, root/"plans",
                    root/"input", root/"input",out],check=True)
    count=size=0
    for folder,dirs,files in os.walk(out):
        for name in dirs+files:
            item=Path(folder)/name
            if item.is_symlink():
                raise RuntimeError("unexpected link")
        for name in files:
            count+=1
            size+=(Path(folder)/name).stat().st_size
    if (count,size)!=(206628,168197723829):
        raise RuntimeError((count,size))
    if stage.resolve()!=stage or stage.parent!=root or out.resolve()!=out:
        raise RuntimeError("scratch identity changed")
    shutil.rmtree(out)
    stage.rmdir()
    print("Verified and released temporary ext4 output",count,size,flush=True)

if __name__=="__main__":
    main()
