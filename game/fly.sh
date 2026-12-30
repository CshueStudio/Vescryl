#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# Isolated, sequential clients. No two renderers share the GPU concurrently.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:?mode}
prefix=${2:?unique output prefix}
case "$mode" in
  plain) arms=(v5 sodium sodium v5 v5 sodium) ;;
  post)  arms=(sodiumpack v5pack v5pack sodiumpack sodiumpack v5pack) ;;
  v11-high) export LAB_AZURE=1 LAB_CLIMATE=1 LAB_SERIES8=1 LAB_MOVIE=0 LAB_UNBOUND=0; arms=(v11 iris iris v11 v11 iris) ;;
  v10-high) export LAB_SERIES8=1 LAB_MOVIE=0 LAB_UNBOUND=0; arms=(v10 iris iris v10 v10 iris) ;;
  v9-high) export LAB_SERIES8=1 LAB_MOVIE=0 LAB_UNBOUND=0; arms=(v9 iris iris v9 v9 iris) ;;
  v8-check) export LAB_SERIES8=1 LAB_MOVIE=0 LAB_UNBOUND=0; arms=(v8 iris) ;;
  v8-high) export LAB_SERIES8=1 LAB_MOVIE=0 LAB_UNBOUND=0; arms=(v8 iris iris v8 v8 iris) ;;
  independent-high) arms=(v7 iris iris v7 v7 iris) ;;
  high)  arms=(v5iris iris iris v5iris v5iris iris) ;;
  *) echo 'Select plain, post, high, independent-high, v8-high v8-check v9-high v10-high or v11-high' >&2; exit 1 ;;
esac
[[ $prefix =~ ^[a-zA-Z0-9_]+$ ]]
test ! -e "build/mc/$prefix-load.csv"
python3 game/observe.py --prefix "$prefix" --runs "${#arms[@]}" > "build/mc/$prefix-load.csv" &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT
LAB_FLIGHT=1 LAB_LAPS=2 LAB_EDITS=0 LAB_MOTION=0 python3 game/run.py --prefix "$prefix" --eula "$3" "${arms[@]}"
wait "$monitor"
