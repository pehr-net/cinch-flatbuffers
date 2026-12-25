# The test suite built by Stage 3, the compiler users install, and run on a stack of 2 MiB, what a
# Rust thread has, so that a loop that keeps stack for every item fails here. The optimisation
# level is the first argument, 2 by default (port.json, step "stage3").
set -eo pipefail
out="$PORT_CACHE/suite"
rm -f "$out/main"
CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
  --out "$out" --opt "${1:-2}" main.cinch 2>&1 | tail -3
[ -x "$out/main" ] || { echo "main.cinch: build failed"; exit 1; }
CINCH_STACK_SIZE=2M "$out/main"
