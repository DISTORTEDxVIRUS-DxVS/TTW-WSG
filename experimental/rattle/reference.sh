#!/usr/bin/env bash
# Run from this directory after the upstream build has produced AnTT.
set -euo pipefail
: "${RATTLE_DIR:?Set RATTLE_DIR to the upstream rattle directory}"
here=$(cd "$(dirname "$0")" && pwd)
cd "$RATTLE_DIR"
export ANTT="$PWD/build/cargo/release/antt"
test -x "$ANTT" || { echo "Build AnTT first" >&2; exit 1; }
out=$(mktemp -d)
echo "Reference build output: $out"
export WORK="$out/work" ANTT_CACHE_DIR="$out/cache" JOBS="${JOBS:-1}"
mkdir "$ANTT_CACHE_DIR"
cp -R "$here/src" "$out/src"
cat > "$out/crates" <<EOF
core $PWD/library/core/src/lib.rt
os $PWD/library/os/src/lib.rt
access $PWD/library/access/src/lib.rt os
heap $PWD/library/heap/src/lib.rt os
global $PWD/library/global/src/lib.rt
alloc $PWD/library/alloc/src/lib.rt global
std $PWD/library/std/src/lib.rt os access heap global alloc
app $out/src/main.rt std
EOF
reference/stage0/stage0.sh --unproved "$out/crates" "$out/probe"
"$out/probe"
echo "Native reference smoke passed (unproved)"
