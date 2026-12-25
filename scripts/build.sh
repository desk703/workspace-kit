#!/bin/sh
# Run on macOS or Linux from the repository root.
set -eu
go run ./scripts/check.go -regression
export CGO_ENABLED=0
# Avoid AppleDouble sidecars when archiving binaries on macOS.
export COPYFILE_DISABLE=1
mkdir -p dist
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for platform in darwin linux windows; do
  for arch in amd64 arm64; do
    name="wk-$platform-$arch"
    exe=wk
    if [ "$platform" = windows ]; then exe=wk.exe; fi
    GOOS=$platform GOARCH=$arch go build -trimpath -buildvcs=false -ldflags="-s -w" -o "$tmp/$exe" ./cmd/wk
    if [ "$platform" = windows ]; then
      zip -qj "$tmp/$name.zip" "$tmp/$exe"
      test "$(unzip -Z1 "$tmp/$name.zip")" = "$exe"
      mv "$tmp/$name.zip" dist/
    else
      tar -czf "dist/$name.tar.gz" -C "$tmp" "$exe"
      test "$(tar -tzf "dist/$name.tar.gz")" = "$exe"
    fi
  done
done
(
  cd dist
  shasum -a 256 wk-darwin-amd64.tar.gz wk-darwin-arm64.tar.gz \
    wk-linux-amd64.tar.gz wk-linux-arm64.tar.gz \
    wk-windows-amd64.zip wk-windows-arm64.zip > SHA256SUMS
  shasum -a 256 -c SHA256SUMS
)
