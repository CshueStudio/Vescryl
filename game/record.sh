#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# Keep recording entirely separate from the measured series.
set -euo pipefail
cd "$(dirname "$0")/.."
prefix=${1:?new output prefix}
[[ $prefix =~ ^[a-zA-Z0-9_]+$ ]]
test "$(df --output=avail -B1 build/mc | tail -1)" -gt 55000000000
LAB_FLIGHT=1 LAB_LAPS=2 LAB_CHECK_IMAGE=1 LAB_SERIES8=1 LAB_UNBOUND=0 LAB_MOVIE=1 LAB_EDITS=0 LAB_MOTION=0 \
python3 game/run.py --prefix "$prefix" --eula "$2" v8 iris
