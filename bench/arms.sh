#!/bin/bash
# The program of each arm: SOURCE/FLAG natively and in wasm.
set -e; here=$PWD; mkdir -p out
L='-C target-feature=+simd128'
for s in M D; do
  cp bench/hash.rs $s/audio/compose/examples/hash.rs
  grep -q '^wasm-bindgen' $s/audio/compose/Cargo.toml || sed -i 's/^\[dev-dependencies\]/[dev-dependencies]\nwasm-bindgen.workspace = true/' $s/audio/compose/Cargo.toml
  (cd $s; CARGO_TARGET_DIR=$here/tn-$s cargo build --release -p compose --example hash; cp $here/tn-$s/release/examples/hash $here/hash-$s
   v=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown | jq -r '[.packages[]|select(.name=="wasm-bindgen")|.version]|first')
   b=$here/wasm-bindgen-$v-x86_64-unknown-linux-musl/wasm-bindgen; [ -x $b ] || curl --fail -sSL --retry 3 https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$v/wasm-bindgen-$v-x86_64-unknown-linux-musl.tar.gz | tar -xz -C $here
   for f in lanes; do [ $f = lanes ] && export RUSTFLAGS="$L" || unset RUSTFLAGS
     CARGO_TARGET_DIR=$here/tw-$s-$f cargo build --profile web --target wasm32-unknown-unknown -p compose --example hash
     $b --target nodejs --no-typescript --out-name hash --out-dir $here/w-$s-$f $here/tw-$s-$f/wasm32-unknown-unknown/web/examples/hash.wasm; done)
done
sha256sum hash-M hash-D w-*/hash_bg.wasm
lscpu | grep "Model name"; node --version
for s in M D; do ./hash-$s > out/$s-native.tsv & node w-$s-lanes/hash.js > out/$s-wasm.tsv & done; wait
grep -h ROOM out/M-native.tsv
python3 - <<'P2'
bad = 0
for f in ('native', 'wasm'):
    A, B = ([l.rstrip('\n').split('\t') for l in open('out/%s-%s.tsv' % (s, f)) if '\t' in l] for s in 'MD')
    assert len(A) == len(B) == 22, (len(A), len(B))
    for a, b in zip(A, B):
        same = a[0] == b[0] and a[1] == b[1] and a[5] == b[5]; bad += not same
        print('%-7s %-18s %4s s  %s  %s' % (f, a[0], a[1], a[5], 'same bits' if same else 'OTHER BITS ' + b[5]))
print('WHOLE SONGS:', 'all the same' if not bad else '%d DIFFER' % bad)
P2
