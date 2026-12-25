# Google's Rust runtime judging this library both ways (README, "Conformance"): conformance.cinch
# built by Stage 3, the judge (conformance/judge) built with the code flatc generated for
# monster_test.fbs and for its schemas, copied from upstream's source at its pin, and the judge run over the first;
# its result is left in PORT_OUT for the driver to bring back as conformance/result.json
# (port.json, step "conformance"). Argument: the optimisation level (2).
set -eo pipefail
. steps/upstream.sh
[ -e "$UPSTREAM_SRC/.fetched" ] || { echo "no upstream source: run the fetch step first" >&2; exit 1; }
out="$PORT_CACHE/programs"
rm -f "$out/conformance"
CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
  --out "$out" --opt "${1:-2}" conformance.cinch 2>&1 | tail -15
[ -x "$out/conformance" ] || { echo "conformance.cinch: build failed"; exit 1; }
rm -rf conformance/judge/src/monster_test
cp -r "$UPSTREAM_SRC/tests/monster_test" conformance/judge/src/monster_test
cp "$UPSTREAM_SRC/rust/reflection/src/reflection_generated.rs" conformance/judge/src/
cargo build --release --offline --locked --quiet --manifest-path conformance/judge/Cargo.toml \
  --target-dir "$PORT_CACHE/judge"
"$PORT_CACHE/judge/release/cinch-flatbuffers-judge" "$out/conformance" "$UPSTREAM_SRC/tests" \
  "$PORT_OUT/result.json" "$(date +%F)"
