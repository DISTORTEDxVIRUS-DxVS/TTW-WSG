#!/usr/bin/env bash
# Native Linux smoke test. The self-hosted compiler builds std from source.
set -euo pipefail
: "${RATTLE_DIR:?Set RATTLE_DIR to the upstream rattle subdirectory}"
src=$(cd "$(dirname "$0")/src" && pwd)
cd "$RATTLE_DIR"
out=$(mktemp -d)
echo "Native output directory: $out"
build/rattle build --unproved --crate-name wsg_frames --output "$out/wsg_frames" \
    --library-crates core,os,access,heap,global,alloc,std \
    core=library/core/src/lib.rt os=library/os/src/lib.rt,core \
    access=library/access/src/lib.rt,core,os heap=library/heap/src/lib.rt,core,os \
    global=library/global/src/lib.rt,core alloc=library/alloc/src/lib.rt,core,global \
    std=library/std/src/lib.rt,core,os,access,heap,global,alloc \
    "wsg_frames=$src/main.rt,core,std"
"$out/wsg_frames"
sha256sum "$out/wsg_frames"
echo "Native smoke passed (unproved)"
