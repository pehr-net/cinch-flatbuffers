# Download the crates competitors/Cargo.lock names, running none of them (port.json, step
# "fetch", in the fetch sandbox). Once per lockfile change.
set -e
cargo fetch --locked --quiet --manifest-path competitors/Cargo.toml 2>&1
