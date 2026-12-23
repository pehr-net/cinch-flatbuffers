# Any cinch command in the shipped tree, on the seed compiler, such as
# `check flatbuffers/build.cinch` (port.json, step "cinch").
set -e
exec "$CINCH" "$@" 2>&1
