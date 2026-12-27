"""Exercise concurrent readback with known bytes on both sides of cache limits."""
from pathlib import Path
import ctypes as c
import hashlib
import struct
import subprocess
import sys
import tempfile

def words(*v):
    return struct.pack("<" + "Q"*len(v), *v)

def digest(data):
    return hashlib.sha256(data).digest()

def block(data):
    return words(len(data)) + data

compress = c.CDLL("libzstd.so.1").ZSTD_compress
compress.argtypes = [c.c_void_p,c.c_size_t,c.c_void_p,c.c_size_t,c.c_int]
compress.restype = c.c_size_t
exe = Path(sys.argv[1]).resolve(strict=True)
names = [f"part{i:02}.wsg" for i in range(17)] + ["TTW.wsg","SALVO2.wsg"]
sizes = [0, 1, 262144, 262145, 349680, 1048576, 4194304, 4194305]
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    expected = {}
    for j, name in enumerate(names):
        chunks = [(bytes(range(256))*((size+255)//256))[:size] for size in sizes]
        raw = bytes([j]) + b"".join(chunks)
        frames, packed, groups = bytearray(), bytearray(), bytearray()
        step = 524287
        buf = c.create_string_buffer(step+65536)
        for start in range(0,len(raw),step):
            part = raw[start:start+step]
            n = compress(buf,len(buf),part,len(part),1)
            assert n <= len(buf)
            frame = buf.raw[:n]
            frames += words(len(packed),n,start,len(part),0) + digest(frame)
            packed += frame
        pos = 1
        for i, chunk in enumerate(chunks):
            copies = 517 if i == 1 else (16 if i == 6 and j < 2 else 2)
            groups += words(pos,len(chunk),0,copies) + digest(chunk)
            for k in range(copies):
                key = f"d{k%7}/f{i}-{k}"
                groups += block(key.encode())
                expected[Path(name)/key] = digest(chunk)
            pos += len(chunk)
        (root/name).write_bytes(packed)
        (root/(name+".plan")).write_bytes(b"WSGPLN03"+words(len(packed))+digest(packed)
            +block(b"")+words(len(frames)//72)+frames+words(len(chunks))+groups)
    for iteration in range(int(sys.argv[2])):
        with tempfile.TemporaryDirectory(dir=root) as fresh:
            out = Path(fresh)/"files"
            run = subprocess.run([exe,root,root,root,out],capture_output=True,timeout=180)
            assert run.returncode == 0, (run.stdout,run.stderr)
            actual = {p.relative_to(out) for p in out.rglob("*") if p.is_file()}
            assert actual == expected.keys()
            for key, wanted in expected.items():
                with (out/key).open("rb") as f:
                    assert hashlib.file_digest(f,"sha256").digest() == wanted, key
            print("PASS", iteration+1, len(actual), "files independently verified",flush=True)
