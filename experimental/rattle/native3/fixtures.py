"""Small, self-contained integration test. Requires Linux, Python 3 and libzstd."""
import ctypes as c
from hashlib import sha256
from pathlib import Path
from struct import pack
from subprocess import run, Popen, PIPE
import sys
import tempfile

lib = c.CDLL("libzstd.so.1")
compress = lib.ZSTD_compress
compress.argtypes = [c.c_void_p, c.c_size_t, c.c_void_p, c.c_size_t, c.c_int]
compress.restype = c.c_size_t

def words(*values):
    return pack("<" + "Q"*len(values), *values)

def block(data):
    return words(len(data)) + data

def digest(data):
    return sha256(data).digest()

def make(root, name, bad=None):
    data = b"abcdef"
    packed = b""
    frames = b""
    for start, chunk in [(0,b"__ab"), (4,b"cdef")]:
        buf = c.create_string_buffer(256)
        size = compress(buf, len(buf), chunk, len(chunk), 2)
        assert size < len(buf)
        frame = buf.raw[:size]
        frames += words(len(packed), size, start, len(chunk), 0) + digest(frame)
        packed += frame
    plan = b"WSGPLN03" + words(len(packed)) + digest(b"wrong" if bad=="archive" else packed) + block(b"")
    plan += words(2) + frames + words(2)
    extra = 520 if name == 'part00.wsg' else 0
    plan += words(2,6,0,2+extra) + digest(b"wrong" if bad=="content" else data)
    plan += block(b"../escape" if bad=="path" else b"d/file") + block(b"copy")
    for i in range(extra):
        plan += block(f'd/cache{i}'.encode())
    plan += words(8,0,0,1) + digest(b"") + block(b"zero")
    (root/name).write_bytes(packed if bad!="frame" else packed[::-1])
    (root/(name+".plan")).write_bytes(plan)

names = [f"part{i:02}.wsg" for i in range(17)] + ["TTW.wsg","SALVO2.wsg"]
if sys.argv[1]=="--emit":
    root=Path(sys.argv[2])
    root.mkdir()
    for name in names:
        make(root,name)
        (root/(name+".frames")).write_bytes(digest(b"__ab")+digest(b"cdef"))
    sys.exit(0)
exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for name in names:
        make(root,name)
        (root/(name+".frames")).write_bytes(digest(b"__ab")+digest(b"cdef"))
    (root/(names[0]+".frames")).write_bytes(bytes(64))
    failed=run([exe,root,root,root,root/"decoded",root],cwd=root,capture_output=True,timeout=30)
    assert failed.returncode!=0 and b"Decoded frame mismatch" in failed.stderr,failed.stderr
    print("PASS: incorrect decoded frame rejected")
    def launch(dest):
        return run([exe,root,root,root,root/dest],cwd=root,capture_output=True,timeout=30)
    result=launch("ok")
    assert result.returncode==0,(result.stdout,result.stderr)
    for name in names:
        folder=root/"ok"/name
        assert (folder/"d/file").read_bytes()==(folder/"copy").read_bytes()==b"abcdef"
        assert (folder/"zero").read_bytes()==b""
    for i in range(520):
        assert (root/'ok'/'part00.wsg'/'d'/f'cache{i}').read_bytes()==b'abcdef'
    print(result.stdout.decode().splitlines()[0])
    assert launch("ok").returncode!=0
    for bad in ["content","frame","archive","path"]:
        make(root,names[0],bad)
        result=launch(bad)
        assert result.returncode!=0 and not (root/bad/"escape").exists()
        if bad!="path":
            stage = "reconstruction" if bad=="content" else bad
            assert ("mismatch during "+stage).encode() in result.stderr, result.stderr
    print("PASS: 19 synthetic archives, 577 files, two full batches, exclusive destination, corrupt file/frame/archive, traversal")
    if "--readback" in sys.argv:
        # Change a closed test file before the first batch is dispatched.
        make(root,names[0])
        for attempt in range(5):
            dest=root/f"changed{attempt}"
            folder=dest/names[0]
            with Popen([exe,root,root,root,dest],cwd=root,stdout=PIPE,stderr=PIPE) as child:
                while child.poll() is None:
                    if (folder/"copy").exists():
                        (folder/"d/file").write_bytes(b"ABCDEF")
                        break
                stdout,stderr=child.communicate(timeout=30)
            if child.returncode:
                assert b"mismatch during readback" in stderr and b"second read" in stderr,stderr
                assert b"Native total" not in stdout
                print("PASS: post-close modification rejected during readback")
                break
        else:
            raise RuntimeError("missed the readback test window")
