# Download the crates that competitors/, routes/crates and conformance/judge lock, and upstream's
# source at its tag, the one commit of it, refused unless the tag still names upstream.json's
# commit; nothing downloaded is run (port.json, step "fetch", in the fetch sandbox). Once per
# lockfile or pin change.
set -e
. steps/upstream.sh
cargo fetch --locked --quiet --manifest-path competitors/Cargo.toml 2>&1
cargo fetch --locked --quiet --manifest-path routes/crates/Cargo.toml 2>&1
cargo fetch --locked --quiet --manifest-path conformance/judge/Cargo.toml 2>&1
if [ ! -e "$UPSTREAM_SRC/.fetched" ]; then
  rm -rf "$UPSTREAM_SRC"
  git clone --quiet --depth 1 --branch "$UPSTREAM_TAG" "$UPSTREAM_REPO" "$UPSTREAM_SRC"
  [ "$(git -c safe.directory='*' -C "$UPSTREAM_SRC" rev-parse HEAD)" = "$UPSTREAM_COMMIT" ] || {
    echo "$UPSTREAM_TAG no longer names $UPSTREAM_COMMIT" >&2; exit 1; }
  touch "$UPSTREAM_SRC/.fetched"
fi
