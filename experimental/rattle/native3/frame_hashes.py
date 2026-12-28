"""Build optional diagnostic sidecars from trusted WSGPLN03 plans and archives."""
import ctypes as c
from hashlib import sha256
from pathlib import Path
from struct import unpack_from
import sys

lib = c.CDLL("libzstd.so.1")
lib.ZSTD_createDCtx.restype = c.c_void_p
decode = lib.ZSTD_decompress_usingDict
decode.argtypes = [c.c_void_p, c.c_void_p, c.c_size_t, c.c_void_p,
                   c.c_size_t, c.c_void_p, c.c_size_t]
decode.restype = c.c_size_t

def require(test, where):
    if not test:
        raise ValueError(where)

def expand(data, size):
    result = bytearray()
    i = 0
    while len(result) < size:
        pos, n = unpack_from("<II", data, i)
        require(n and pos+n <= len(data) and len(result)+n <= size, "copy")
        result.extend(data[pos:pos+n])
        i += 8
    return result

def check(plan, archive, out, ctx):
    b = plan.read_bytes()
    require(b[:8] == b"WSGPLN03", "magic")
    total, physical, d = unpack_from("<Q32sQ", b, 8)
    dictionary = b[56:56+d]
    count, = unpack_from("<Q", b, 56+d)
    table = 64+d
    cursor = table+count*72
    groups, = unpack_from("<Q", b, cursor)
    cursor += 8
    hashes = bytearray()
    checksum = sha256()
    with archive.open("rb") as f:
        def frames():
            end = 0
            for i in range(count):
                off, size, start, raw, kind, expected = unpack_from("<5Q32s", b, table+i*72)
                require(off == f.tell() and start == end and kind <= 2, i)
                packed = f.read(size)
                require(sha256(packed).digest() == expected, ("packed", i))
                checksum.update(packed)
                buf = c.create_string_buffer(raw + (1048576 if kind == 2 else 0))
                n = decode(ctx, buf, len(buf), packed, size, dictionary, d if kind else 0)
                require(n <= len(buf), ("decode", i))
                frame = expand(buf.raw[:n], raw) if kind == 2 else buf.raw[:n]
                require(len(frame) == raw, i)
                hashes.extend(sha256(frame).digest())
                end += raw
                yield start, frame
        chunks = frames()
        start, frame = 0, b""
        files = 0
        for group in range(groups):
            pos, length, directory, copies, expected = unpack_from("<4Q32s", b, cursor)
            cursor += 64
            for _ in range(copies):
                cursor += 8 + unpack_from("<Q", b, cursor)[0]
            if directory:
                continue
            digest = sha256()
            while length:
                while pos >= start + len(frame):
                    start, frame = next(chunks)
                require(pos >= start, group)
                n = min(length, start+len(frame)-pos)
                digest.update(memoryview(frame)[pos-start:pos-start+n])
                pos += n
                length -= n
            require(digest.digest() == expected, ("group", group))
            files += copies
        for _ in chunks:
            pass
        require(cursor == len(b) and total == f.tell() and not f.read(1)
                and checksum.digest() == physical, archive)
    with (out/(archive.name+".frames")).open("xb") as dest:
        dest.write(hashes)
    print(archive.name, count, "frames", files, "files", flush=True)

if __name__ == "__main__":
    plans, base, alt, output = map(Path, sys.argv[1:])
    output.mkdir()
    ctx = lib.ZSTD_createDCtx()
    require(ctx, "context")
    try:
        for name in ["TTW.wsg", "SALVO2.wsg"] + [f"part{i:02}.wsg" for i in range(17)]:
            check(plans/(name+".plan"), (alt if name=="SALVO2.wsg" else base)/name, output, ctx)
    finally:
        lib.ZSTD_freeDCtx(c.c_void_p(ctx))
