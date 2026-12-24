# Where a program's instructions go: build ENTRY (first argument, bench-verify.cinch by
# default) with Stage 3 at --opt 2, run it under valgrind's callgrind, and print the total
# and the functions that execute the most instructions themselves. ENTRY `verify-rust` is the
# same workload through Google's Rust verifier (competitors/src/bin/verify.rs), built release.
# Instruction counts do not depend on the machine's load, so this needs no timing window
# (port.json, step "callgrind").
set -eo pipefail
entry=${1:-bench-verify.cinch} out="$PORT_CACHE/callgrind" name=$(basename "${1:-bench-verify.cinch}" .cinch)
mkdir -p "$out"
if [ "$entry" = verify-rust ]; then
  cargo build --release --offline --locked --quiet --manifest-path competitors/Cargo.toml \
    --target-dir "$PORT_CACHE/competitors" --bin verify
  cp "$PORT_CACHE/competitors/release/verify" "$out/verify-rust"
else
  CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
    --out "$out" --opt 2 "$entry" 2>&1 | grep -E "error|refus|failed" || true
fi
[ -x "$out/$name" ] || { echo "$name: build failed"; exit 1; }
valgrind --tool=callgrind --callgrind-out-file="$out/cg.$name" "$out/$name" 2>&1 | grep -E "Collected|exit" || true
callgrind_annotate --inclusive=no "$out/cg.$name" 2>/dev/null | sed -n '/^Ir/,$p' | cut -c1-150 | head -30 || true
