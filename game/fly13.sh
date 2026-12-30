#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
set -euo pipefail
cd "$(dirname "$0")/.."
prefix=${1:?new run prefix}
eula=${2:?path to accepted server eula.txt}
[[ $prefix =~ ^[a-zA-Z0-9_]+$ ]]
test ! -e "build/mc/$prefix-load.csv"
case ${3:-series} in
  series) runs=6; arms=(series) ;;
  pair) runs=2; arms=(v13 iris) ;;
  *) echo 'choose series or pair' >&2; exit 1 ;;
esac
python3 game/observe.py --prefix "$prefix" --runs "$runs" > "build/mc/$prefix-load.csv" &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT
python3 game/series13.py fabric "$prefix" "${arms[@]}" --eula "$eula"
wait "$monitor"
