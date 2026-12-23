# The test suite, built by the seed compiler: cinch run main.cinch, arguments added
# (such as --opt-level 2). Runs in the build sandbox (port.json, step "test").
set -e
exec "$CINCH" run main.cinch "$@" 2>&1
