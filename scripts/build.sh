#!/bin/sh
# Run on macOS or Linux from the repository root.
set -eu
export CGO_ENABLED=0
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
      mv "$tmp/$name.zip" dist/
    else
      tar -czf "dist/$name.tar.gz" -C "$tmp" "$exe"
    fi
  done
done
(cd dist && shasum -a 256 wk-darwin-*.tar.gz wk-linux-*.tar.gz wk-windows-*.zip > SHA256SUMS)
