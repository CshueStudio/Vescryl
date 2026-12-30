#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
set -euo pipefail
cd "$(dirname "$0")/.."
case "$1" in
    plain) arms=(v4 sodium v3 sodium v3 v4 v3 v4 sodium) ;;
    post) arms=(v4fx sodiumfx sodiumfx v4fx v4fx sodiumfx) ;;
    repeat) arms=(sodiumfx v4fx v4fx sodiumfx) ;;
    pack) arms=(irisfx iris iris irisfx irisfx iris) ;;
    *) echo 'Select plain, post, pack, or repeat' >&2; exit 1 ;;
esac
prefix=$2
test ! -e "build/mc/$prefix-load.csv"
python3 game/observe.py --prefix "$prefix" --runs "${#arms[@]}" > "build/mc/$prefix-load.csv" &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT
LAB_EDITS=1 python3 game/run.py --profile --prefix "$prefix" --eula "$3" "${arms[@]}"
wait "$monitor"
