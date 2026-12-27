#!/bin/bash
# The program of each arm: SOURCE/FLAG natively and in wasm.
set -e; here=$PWD; mkdir -p out
L='-C target-feature=+simd128'
for s in M G D; do
  cp bench/hash.rs $s/audio/compose/examples/hash.rs
  grep -q '^wasm-bindgen' $s/audio/compose/Cargo.toml || sed -i 's/^\[dev-dependencies\]/[dev-dependencies]\nwasm-bindgen.workspace = true/' $s/audio/compose/Cargo.toml
  (cd $s; CARGO_TARGET_DIR=$here/tn-$s cargo build --release -p compose --example hash; cp $here/tn-$s/release/examples/hash $here/hash-$s
   v=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown | jq -r '[.packages[]|select(.name=="wasm-bindgen")|.version]|first')
   b=$here/wasm-bindgen-$v-x86_64-unknown-linux-musl/wasm-bindgen; [ -x $b ] || curl --fail -sSL --retry 3 https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$v/wasm-bindgen-$v-x86_64-unknown-linux-musl.tar.gz | tar -xz -C $here
   for f in plain lanes; do [ $f = lanes ] && export RUSTFLAGS="$L" || unset RUSTFLAGS
     CARGO_TARGET_DIR=$here/tw-$s-$f cargo build --profile web --target wasm32-unknown-unknown -p compose --example hash
     $b --target nodejs --no-typescript --out-name hash --out-dir $here/w-$s-$f $here/tw-$s-$f/wasm32-unknown-unknown/web/examples/hash.wasm; done)
done
sha256sum hash-M hash-G hash-D w-*/hash_bg.wasm
lscpu | grep "Model name"; node --version
for k in 1 2; do for s in M G D; do ./hash-$s | sed "s/^/$k\t$s\tnative\t/" | tee -a out/hash.tsv; for f in plain lanes; do node w-$s-$f/hash.js | sed "s/^/$k\t$s\twasm-$f\t/" | tee -a out/hash.tsv; done; done; done
python3 - <<'P' | tee out/part1.txt
D = {}
for l in open('out/hash.tsv'):
    k, s, f, song, secs, mean, med, worst, h = l.rstrip('\n').split('\t'); d = D.setdefault((song, s, f), dict(m=[], w=[], h=set())); d['m'].append(float(mean)); d['w'].append(float(worst)); d['h'].add(h)
N = dict(M='main', G='amps f709ffa5', D='desk'); base = {}
for (song, s, f), d in D.items(): base.setdefault(song, {})[(s, f)] = d
for song, B in base.items():
    print('\n' + song); m = B[('M', 'wasm-plain')]
    for (s, f), d in B.items():
        ref = B[('M', f)]; same = 'same bits as main %s' % f if d['h'] == ref['h'] else 'OTHER BITS than main %s' % f
        plain = '' if f != 'wasm-lanes' else (', same as without lanes' if d['h'] == B[(s, 'wasm-plain')]['h'] else ', OTHER than without lanes')
        print('  %-16s %-11s mean %6.1f ms/s, worst second %6.1f | x%.2f of main in wasm today | %s%s%s' % (N[s], f, min(d['m']), min(d['w']), min(d['m']) / min(m['m']), same, plain, '' if len(d['h']) == 1 else ' (REPEATS DIFFER)'))
P
