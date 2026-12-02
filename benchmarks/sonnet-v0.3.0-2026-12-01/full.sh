#!/bin/zsh
# Both arms, all tasks, interleaved by replicate so that a usage limit hits both equally. run.py skips finished runs.
cd "${0:A:h}"
for rep in 1 2; do for arm in v8 v3; do
  python3 run.py $arm inputs/$arm --bench $1 --cases F1 F2 F3 F4 C05 C09 C20 C23 C13 C18 C19 C21 --first-rep $rep --reps 1 --jobs 4 --time-limit 1800 --max-utilization 0.85 || exit 3
done; done
