# This library against Google's Rust and Python runtimes in one Stage 3 process (README,
# "Speed"): build competitors/ as a shared library, compare.cinch on Stage 3 at --opt 2
# linked with it, and run bench/compare.py, which writes the run's record to PORT_OUT for
# the driver to bring back into bench/results/ (port.json, step "compare").
set -eo pipefail
lib="$PORT_CACHE/competitors/release"
cargo build --release --offline --locked --quiet --manifest-path competitors/Cargo.toml \
  --target-dir "$PORT_CACHE/competitors"
CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
  --out "$PORT_CACHE/programs" --opt 2 --link "$lib/libflatbuffers_competitors.so" \
  --link "-Wl,-rpath,$lib" compare.cinch 2>&1 | tail -5
python3 -I bench/compare.py "$PORT_CACHE/programs/compare" --record "$PORT_OUT/record.json" \
  --machine "$PORT_MACHINE" --compiler-tree "$CINCH_STAGE3_TREE" --patches "$CINCH_PATCHES" \
  --port-commit "$PORT_COMMIT" --opt 2 --lto thin
