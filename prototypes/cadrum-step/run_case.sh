#!/bin/zsh
# Usage: run_case.sh <example-name-without-.json | path/to/document.json>
# Env: ARCHIVE (default below), PY (venv python), CORE (bikecraft-core-cli path), CARGO_TARGET_DIR
set -e
HERE=${0:A:h}; REPO=${HERE:h:h}
ARCHIVE=${ARCHIVE:-/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes}
PY=${PY:-$ARCHIVE/cadrum/venv/bin/python}
export BIKECRAFT_CORE_BINARY=${BIKECRAFT_CORE_BINARY:-$ARCHIVE/target-core/release/bikecraft-core-cli}
BIN=${CARGO_TARGET_DIR:-$ARCHIVE/target-cadrum}/release/cadrum-step
OUT=$ARCHIVE/cadrum/plans; mkdir -p $OUT
arg=$1
n=${arg:t:r}
doc=examples/$n.json
[[ $arg == */* ]] && doc=$arg
rm -f $OUT/$n.step $OUT/$n.cadrum.step
cd $REPO
PYTHONPATH=src $PY -I -c "import sys;sys.path[:0]=['src','prototypes/cadrum-step'];sys.argv=['x','$doc','$OUT/$n.json','--step','$OUT/$n.step'];import dump_plan;dump_plan.main()"
$BIN $OUT/$n.json $OUT/$n.cadrum.step --report $OUT/$n.cadrum.json | tail -4 || true
$PY -I prototypes/cadrum-step/compare_step.py $OUT/$n.json $OUT/$n.step $OUT/$n.cadrum.step --json $OUT/$n.compare.json || true
