#!/bin/bash
# test.sh: every check that needs no board and nobody to look, as before each commit and on GitHub after each push. It says
# one line for each. What a check says is in target/test-logs.
set -uo pipefail
cd "$(dirname "$0")/.."
logs=target/test-logs
mkdir -p $logs
failed=0
run() {
  local name=$1
  shift
  if "$@" >"$logs/$name.log" 2>&1; then
    echo "ok      $name"
  else
    echo "FAILED  $name: $logs/$name.log"
    tail -40 "$logs/$name.log"
    failed=1
  fi
}
# in a shell of its own, for the folder
page() (
  set -e
  cd app/ui
  [ -d node_modules ] || npm ci --ignore-scripts
  npx tsc
  npm test
  npm run build
)

# the app takes in the page, so that's first
run page page
run format cargo fmt --check
run lint cargo clippy --workspace --all-targets --locked -- -D warnings
run build cargo test --workspace --locked --no-run
# those with a clock go one after another, as they run 50 times as fast as for real and would fail on a busy computer. The
# others go beside them, and give way
(
  renice -n 15 "$(exec sh -c 'echo $PPID')" >/dev/null 2>&1 || true
  run others cargo test --locked --workspace --exclude engine --exclude service --exclude cli
  exit $failed
) &
others=$!
for crate in engine service cli; do run "$crate" cargo test --locked -p $crate; done
wait $others || failed=1
exit $failed
