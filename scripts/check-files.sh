#!/usr/bin/env bash
set -euo pipefail
base=${1:-http://127.0.0.1:8080}
size=${SIZE_MB:-16}
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
name="check-$(date +%s)-$$.bin"
dd if=/dev/urandom of="$tmp/original" bs=1M count="$size" status=none
curl --fail --silent --show-error -H 'Expect:' -T "$tmp/original" "$base/files/$name" >/dev/null
curl --fail --silent --show-error -o "$tmp/received" "$base/files/$name"
sha256sum "$tmp/original" "$tmp/received"
cmp "$tmp/original" "$tmp/received"
echo 'Integridade OK (arquivo permanece no upstream).'
