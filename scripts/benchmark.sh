#!/usr/bin/env bash
# Uso: ./scripts/benchmark.sh ROTULO URL [PID_DO_PROXY]
set -euo pipefail
cd "$(dirname "$0")/.."
label=${1:?Informe o rótulo}; url=${2:?Informe a URL}; pid=${3:-}
[[ "$label" =~ ^[a-zA-Z0-9_-]+$ ]] || { echo 'Rótulo inválido'; exit 1; }
command -v hey >/dev/null || { echo 'Instale hey'; exit 1; }
mkdir -p "results/raw/$label"
for c in ${CONCURRENCY:-1 8 32 64}; do
  for run in 1 2 3; do
    base="results/raw/$label/c${c}-r${run}"
    monitor=''
    if [[ -n "$pid" ]]; then
      (while kill -0 "$pid" 2>/dev/null; do date -Is; ps -p "$pid" -o pid,pcpu,rss; sleep 1; done) > "$base.resources.txt" & monitor=$!
    fi
    status=0
    hey -z "${DURATION:-15s}" -c "$c" -disable-keepalive "$url" > "$base.hey.txt" 2>&1 || status=$?
    if [[ -n "$monitor" ]]; then kill "$monitor" 2>/dev/null || true; wait "$monitor" 2>/dev/null || true; fi
    printf '%s\n' "$status" > "$base.exit.txt"
    sleep 2
  done
done
