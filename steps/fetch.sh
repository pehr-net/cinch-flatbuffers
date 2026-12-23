# Download the crates competitors/Cargo.lock and routes/crates/Cargo.lock name, running none of
# them (port.json, step "fetch", in the fetch sandbox). Once per lockfile change.
set -e
cargo fetch --locked --quiet --manifest-path competitors/Cargo.toml 2>&1
cargo fetch --locked --quiet --manifest-path routes/crates/Cargo.toml 2>&1
