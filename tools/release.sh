#!/bin/bash
# release.sh VERSION [--try]: makes a release of the app on GitHub, which every installed one then finds. docs/releases.md
# has the steps around it.
#
# It works on main, with nothing uncommitted or unpushed, and with what's new under "## VERSION" in CHANGELOG.md. It runs
# every test, sets the version, builds and signs the app here, and only then pushes and publishes. If something fails
# before that, nobody has seen anything: run it again. With --try it does all but commit, push and publish, on any branch,
# and puts the version back.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:-} try=${2:-}
no() { echo "no release: $1" >&2; exit 1; }
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || no "say which version, like 0.2.0"
[ -z "$try" ] || [ "$try" = --try ] || no "$try isn't something that it knows"
tag=v$version logs=target/release-logs
own=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)

# ---- whether there can be one
notes=$(awk -v is="## $version" '$0 == is {on = 1; next} /^## / {on = 0} on' CHANGELOG.md | sed -e '/./,$!d')
[ -n "$notes" ] || no "CHANGELOG.md has nothing under \"## $version\""
[ "$own" = "$version" ] || [ "$(printf '%s\n' "$own" "$version" | sort -V | tail -1)" = "$version" ] ||
  no "$version is older than $own"
if [ -z "$try" ]; then
  [ "$(git branch --show-current)" = main ] || no "it's made from main"
  [ -z "$(git status --porcelain)" ] || no "something isn't committed"
  git fetch --quiet --tags origin
  # the version's own commit can be there from a try that failed
  ahead=$(git log --format=%s origin/main..HEAD)
  [ -z "$ahead" ] || [ "$ahead" = "Release $version" ] || no "something isn't pushed"
  [ -z "$(git log --format=%s HEAD..origin/main)" ] || no "main on GitHub has something that isn't here"
  [ -z "$(git ls-remote --tags origin "$tag")" ] || no "$tag is there already"
  gh auth status >/dev/null 2>&1 || no "log in first: gh auth login"
fi
python3 tools/check-private.py >/dev/null || no "tools/check-private.py found something of yours"

# ---- the tests
mkdir -p $logs
echo "testing"
tools/test.sh || no "a test failed"

# ---- the build
cp Cargo.toml Cargo.lock $logs/
if [ -n "$try" ]; then trap 'cp $logs/Cargo.toml $logs/Cargo.lock .' EXIT; fi
if [ "$own" != "$version" ]; then
  sed -i '' "s/^version = \"$own\"$/version = \"$version\"/" Cargo.toml
  cargo update --workspace --offline --quiet
  if [ -z "$try" ]; then
    git commit --quiet -m "Release $version" Cargo.toml Cargo.lock
  fi
fi
tools/bundle-macos.sh package
files=("target/bundle/Arc-Host-$version-$(uname -m)".{dmg,zip})
for file in "${files[@]}"; do [ -s "$file" ] || no "$file wasn't made"; done
printf '%s\n' "$notes" >$logs/notes.md

# ---- the release
if [ -n "$try" ]; then
  echo "it would release $version with ${files[*]} and:"
  cat $logs/notes.md
  exit
fi
git push --quiet origin main
git tag "$tag"
git push --quiet origin "$tag"
# as a draft first, so nobody finds one that has no files yet
gh release create "$tag" --draft --title "Arc Host $version" --notes-file $logs/notes.md "${files[@]}" >/dev/null
gh release edit "$tag" --draft=false >/dev/null
echo "released $version: $(gh release view "$tag" --json url --jq .url)"
