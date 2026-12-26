#!/usr/bin/env bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$RATTLE_DIR"
source bootstrap/steps.sh
out=$(mktemp -d)
mkdir "$out/src"
cp "$here/src/main.rt" "$here/../src/frames.rt" "$out/src/"
libs=(core os access heap global alloc std)
for lib in "${libs[@]}"; do
  for ext in interface codegen-interface object bodies; do ln -s "$PWD/build/stage5/$lib.$ext" "$out/$lib.$ext";done
done
step build/rattle "$out" extract bodies --interface "$out/core.interface" --codegen-interface "$out/core.codegen-interface" --interface "$out/std.interface" --codegen-interface "$out/std.codegen-interface" "$out/src/main.rt"
step build/rattle "$out" extract object -O3 "$out/extract.bodies" "$out"/{core,os,access,heap,global,alloc,std}.bodies
step build/rattle "$out" extract imports "$out"/*.object
gcc -no-pie -x none "$out/extract.imports" -lcrypto -lzstd -lpthread -o "$out/image"
step build/rattle "$out" extract link --unproved --image "$out/image" "$out"/*.object
install -m755 "$out/extract.link" "$here/wsg-native"
