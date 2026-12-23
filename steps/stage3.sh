# The test suite built by Stage 3, the compiler users install, and run. The optimisation
# level is the first argument, 2 by default (port.json, step "stage3").
set -eo pipefail
CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
  --out "$PORT_CACHE/programs" --opt "${1:-2}" main.cinch --run 2>&1 | tail -3
