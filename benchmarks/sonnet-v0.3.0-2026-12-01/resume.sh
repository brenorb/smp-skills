#!/bin/zsh
# Wait for the usage window to reset, then run what is given: resume.sh BENCH UNIX_TIME run.py-arguments...
cd "${0:A:h}"; BENCH=$1; T=$2; shift 2
while [ $(date +%s) -lt $T ]; do sleep 30; done
python3 run.py "$@" --bench $BENCH --time-limit 1800
