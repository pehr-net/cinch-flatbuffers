# Builds and runs, one after another, each entry program named, with Stage 3 at --opt 2, and
# prints what each did; a refused build prints its first refusals. For trying a proof before
# it is a claim: `run.py --sh 'bash steps/proof-probe.sh FILE...'`.
for f in "$@"; do
  echo "== $f"
  CINCH_SHARED_CACHE="$CINCH_STAGE3_CACHE" "$CINCH_PROJECT" --stage "$CINCH_STAGE3" --root . \
    --out "$PORT_CACHE/probe" --opt 2 "$f" --run > "$PORT_OUT/probe.log" 2>&1
  echo "exit $?"
  grep -E 'bootstrap\.|error|passed|refus' "$PORT_OUT/probe.log" | cut -c1-700 | head -12
done
