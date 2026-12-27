"""Replay a standard frame fully contained in a known-good reference file."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import tempfile


def words(*values):
    return struct.pack("<" + "Q" * len(values), *values)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("archive", type=Path)
    p.add_argument("plan", type=Path)
    p.add_argument("index", type=int, help="zero-based frame number")
    p.add_argument("reference", type=Path)
    p.add_argument("file_start", type=int, help="decoded archive offset of reference file")
    p.add_argument("--runs", type=int, default=20)
    args = p.parse_args()
    b = args.plan.read_bytes()
    if b[:8] != b"WSGPLN03" or args.runs < 1:
        p.error("expected a trusted WSGPLN03 plan and positive repetition count")
    table = 56 + struct.unpack_from("<Q", b, 48)[0]
    if not 0 <= args.index < struct.unpack_from("<Q", b, table)[0]:
        p.error("invalid frame index")
    off, size, start, raw, kind, packed_hash = struct.unpack_from(
        "<5Q32s", b, table + 8 + args.index * 72)
    if kind != 0 or not 0 <= args.file_start <= start or max(size, raw) > 67108864:
        p.error("requires a standard frame contained in the reference")
    with args.archive.open("rb") as f:
        f.seek(off)
        data = f.read(size)
    if len(data) != size or hashlib.sha256(data).digest() != packed_hash:
        raise ValueError("source frame mismatch")
    with args.reference.open("rb") as f:
        f.seek(start - args.file_start)
        wanted = f.read(raw)
    if len(wanted) != raw:
        raise ValueError("reference does not contain the entire frame")
    digest = hashlib.sha256(wanted).digest()
    plan = (b"WSGPLN03" + words(size) + packed_hash + b[48:table] +
            words(1, 0, size, 0, raw, 0) + packed_hash +
            words(1, 0, raw, 0, 1) + digest + words(4) + b"test")
    names = [f"part{i:02}.wsg" for i in range(17)] + ["TTW.wsg", "SALVO2.wsg"]
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for name in names:
            (root/name).write_bytes(data)
            (root/(name+".plan")).write_bytes(plan)
        for run in range(args.runs):
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                dest = Path(tmp)/"out"
                subprocess.run([args.exe.resolve(strict=True),root,root,root,dest],
                               check=True,stdout=subprocess.DEVNULL,timeout=180)
                for name in names:
                    with (dest/name/"test").open("rb") as f:
                        if hashlib.file_digest(f,"sha256").digest() != digest:
                            raise ValueError(f"mismatch at pass {run+1} in {name}")
            print((run+1)*len(names), "replays passed", flush=True)


if __name__ == "__main__":
    main()
