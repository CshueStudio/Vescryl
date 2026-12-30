#!/usr/bin/env bash
# SPDX-License-Identifier: MPL-2.0
# Diagnostic captures hold player ticks. Their frame times must not enter the FPS suite.
set -euo pipefail
cd "$(dirname "$0")/.."
prefix=${1:?new output prefix}
eula=${2:?path to an existing accepted server eula.txt}
[[ "$prefix" =~ ^[a-zA-Z0-9_]+$ ]]
export LAB_AZURE=1 LAB_CLIMATE=1 LAB_COMPAT=1 LAB_FLIGHT=1 LAB_LAPS=2
export LAB_SERIES8=1 LAB_CHECK_IMAGE=1 LAB_MOVIE=0 LAB_UNBOUND=0 LAB_CONTENT_PROBE=0
export LAB_START=1 LAB_EDITS=0 LAB_MOTION=0
python3 game/azure_fetch.py --compat
python3 game/run.py --prefix "$prefix" --eula "$eula" iris v11 v12
LAB_CONTENT_PROBE=1 LAB_UNBOUND=1 LAB_LAPS=1 python3 game/run.py --prefix "${prefix}content" --eula "$eula" v12
python3 game/compat_report.py "$prefix" "game/results-$prefix"
python3 game/compat_scenes.py "$prefix" "game/results-$prefix"
python3 game/verify_compat.py "game/results-$prefix"
