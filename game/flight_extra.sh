#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# One extra run per renderer, outside the original series.
set -euo pipefail
cd "$(dirname "$0")/.."
prefix=${1:?new prefix}
[[ $prefix =~ ^[a-zA-Z0-9_]+$ ]]
case "${2:?group}" in
  independent) arms=(v5 sodium sodiumpack v5pack) ;;
  iris) arms=(iris v5iris) ;;
  *) echo 'Select independent or iris' >&2; exit 1 ;;
esac
test ! -e "build/mc/$prefix-load.csv"
python3 game/observe.py --prefix "$prefix" --runs "${#arms[@]}" >"build/mc/$prefix-load.csv" &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT
LAB_FLIGHT=1 LAB_LAPS=2 LAB_MOTION=0 LAB_EDITS=0 python3 game/run.py --prefix "$prefix" --eula "$3" "${arms[@]}"
wait "$monitor"
