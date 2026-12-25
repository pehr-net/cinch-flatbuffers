# This library against Google's Rust and Python runtimes in one Stage 3 process (README,
# "Speed"): compare.cinch built on Stage 3 at --opt 2 with its `crates` and `pypi` routes
# bridged (routes/crates, competitors/ built into the bridge, the routes' sources shipped as
# `project`), then bench/compare.py, which writes the run's record to PORT_OUT for the driver
# to bring back into bench/results/ (port.json, step "compare"). Arguments go to compare.py:
# `--launches N` and `--rounds N` make a shorter trial, whose record stays preliminary. A first
# argument `--scalar-imports` goes to the driver instead, and the record says it was given.
set -eo pipefail
scalars=(); if [ "$1" = --scalar-imports ]; then scalars=("$1"); shift; fi
[ -d project/route ] || { echo "no route sources under project/ (port.json, sources)" >&2; exit 1; }
CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
  --out "$PORT_CACHE/programs" --opt 2 "${scalars[@]}" --route imports --crates routes/crates compare.cinch 2>&1 | tail -5
python3 -I bench/compare.py "$PORT_CACHE/programs/compare" --record "$PORT_OUT/record.json" \
  --machine "$PORT_MACHINE" ${PORT_HOST:+--host "$PORT_HOST"} --compiler-tree "$CINCH_STAGE3_TREE" \
  --patches "$CINCH_PATCHES" --port-commit "$PORT_COMMIT" --opt 2 --lto thin "$@"
