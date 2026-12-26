#!/bin/sh
# Rust compatibility smoke test only. No Rattle compiler or proofs.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -f "$tmp/main.rs" "$tmp/frames.rs" "$tmp/smoke"; rmdir "$tmp"' EXIT
grep -Fxq '#![dialect(Rust)]' src/main.rt
sed '/^#!\[dialect(Rust)\]$/d' src/main.rt > "$tmp/main.rs"
cp src/frames.rt "$tmp/frames.rs"
rustc --edition 2021 "$tmp/main.rs" -o "$tmp/smoke"
"$tmp/smoke"
echo 'Rust compatibility smoke passed'
