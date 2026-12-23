#!/usr/bin/env bash
# Runs a scanner named in the Dockerfile beside this script over the repository, which it can
# read and not change:
#
#   bash ci/scanners/run.sh actionlint -color
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
name=${1:?which scanner}
shift
image=$(sed -n "s/^FROM \(.*\) AS $name\$/\1/p" "$here/Dockerfile")
if [[ -z "$image" ]]; then
  echo "$here/Dockerfile names no scanner $name" >&2
  exit 2
fi
exec docker run --rm --volume "$here/../..:/src:ro" --workdir /src "$image" "$@"
