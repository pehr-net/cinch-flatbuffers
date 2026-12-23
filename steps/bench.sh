# Time the reader benches (bench-i64, bench-nat: the same workload on I64 and on exact Nat
# positions) and `reference`, the workload through Google's Rust runtime, five rounds
# interleaved so a change in the machine's load reaches each alike. First argument: `seed`
# (default) or `stage3`, the compiler; second: the optimisation level, 2 by default. Prints
# each bench's median seconds; a bench whose exit is not 0 computed the wrong sum
# (port.json, steps "bench" and "bench-stage3").
set -e
compiler=${1:-seed} opt=${2:-2} out="$PORT_CACHE/bench"
mkdir -p "$out" && : > "$out/times"
for b in bench-i64 bench-nat; do
  if [ "$compiler" = stage3 ]; then
    CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
      --out "$out" --opt "$opt" "$b.cinch" 2>&1 | grep -E "error|refus|failed" || true
  else
    "$CINCH" build "$b.cinch" --opt-level "$opt" -o "$out/$b" 2>&1 | grep -v redundant || true
  fi
  [ -x "$out/$b" ] || { echo "$b: build failed"; exit 1; }
done
cargo build --release --offline --locked --quiet --manifest-path competitors/Cargo.toml \
  --target-dir "$PORT_CACHE/competitors"
cp "$PORT_CACHE/competitors/release/flatbuffers-competitors" "$out/reference"
for r in 1 2 3 4 5; do for b in bench-i64 bench-nat reference; do
  /usr/bin/time -f "$b %e %x" "$out/$b" 2>>"$out/times" >/dev/null || true; done; done
python3 -I bench/medians.py "$out/times"
