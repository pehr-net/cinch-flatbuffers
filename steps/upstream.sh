# Sourced by the steps that read upstream's source: its repository, tag and commit, from
# upstream.json, and where the fetch step leaves it.
read -r UPSTREAM_REPO UPSTREAM_TAG UPSTREAM_COMMIT < <(python3 -I -c '
import json; u = json.load(open("upstream.json"))["upstreams"]["flatbuffers"]; print(u["repo"], u["tag"], u["commit"])')
UPSTREAM_SRC="$PORT_SRC/flatbuffers-$UPSTREAM_TAG"
