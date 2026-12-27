#!/bin/sh
# Run from the source root with the release targets installed.
set -eu
if [ "$#" -gt 1 ]; then
  echo 'usage: sh scripts/build.sh [vX.Y.Z]' >&2
  exit 2
fi
exec cargo xtask package "${1-dev}"
