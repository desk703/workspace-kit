#!/bin/sh
# Run on macOS or Linux from the repository root.
set -eu
tag=${1-dev}
if [ "$#" -gt 1 ] || ! printf '%s' "$tag" | grep -Eq '^(dev|v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*))$'; then
  echo 'usage: sh scripts/build.sh [vX.Y.Z]' >&2
  exit 2
fi
case "$tag" in dev) ;; *[!v0-9.]*) exit 2 ;; esac
export CGO_ENABLED=0 COPYFILE_DISABLE=1
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
build() {
  go build -trimpath -buildvcs=false \
    -ldflags="-s -w -X main.version=${tag#v}" -o "$1" ./cmd/wk
}
build "$tmp/candidate"
test "$("$tmp/candidate" version)" = "${tag#v}"
go run ./scripts/check.go -candidate "$tmp/candidate"

out="dist/$tag"
mkdir -p "$out"
set --
for platform in darwin linux windows; do
  for arch in amd64 arm64; do
    name="wk-$tag-$platform-$arch"
    exe=wk
    if [ "$platform" = windows ]; then exe=wk.exe; fi
    GOOS=$platform GOARCH=$arch build "$tmp/$exe"
    if [ "$platform" = windows ]; then
      zip -qj "$tmp/$name.zip" "$tmp/$exe"
      test "$(unzip -Z1 "$tmp/$name.zip")" = "$exe"
      mv "$tmp/$name.zip" "$out/"
      set -- "$@" "$name.zip"
    else
      tar -czf "$out/$name.tar.gz" -C "$tmp" "$exe"
      test "$(tar -tzf "$out/$name.tar.gz")" = "$exe"
      set -- "$@" "$name.tar.gz"
    fi
  done
done
cd "$out"
shasum -a 256 "$@" > SHA256SUMS
shasum -a 256 -c SHA256SUMS
