#!/bin/bash
# Each way of breaking the code, one after another: every one has to make a test fail.
missed=0
for how in $(grep -o '^    "[a-z-]*"' trial/break.py | tr -d ' "'); do
  case "$how" in none) continue ;; core-*) part=core ;; *) part=app ;; esac
  [ "$part" = "$1" ] || continue
  git checkout -q -- app core
  python3 trial/break.py "$how" || exit 1
  if [ "$part" = core ]; then
    cargo test --locked -p pm-light-core service::sending > out.txt 2>&1
  else
    cargo test --locked -p pm-light --bins composer > out.txt 2>&1
  fi
  echo "trial: $how"
  grep -E '^error|^test result|FAILED$' out.txt | sed 's/^/trial:    /'
  grep -q '^test .* FAILED$' out.txt || { missed=1; echo "trial:    NOTHING FAILED"; tail -30 out.txt; }
done
exit $missed
