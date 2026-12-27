#!/bin/bash
# tools/page.sh SOCKET OUT SCRIPT.js [WIDTHxHEIGHT]: runs a script in the app's page and saves pictures of it to OUT, with
# no window. See tools/page.swift for what a script can do. The page is built first if its source is newer. ARC_PAGE_SCALE=1 is
# a screen that isn't Retina (2 otherwise), and ARC_HOST_THEMES a folder with themes of the user's own.
# --build alone only builds what's needed
set -e
cd "$(dirname "$0")/.."
[ $# -ge 3 ] || [ "${1-}" = --build ] || { sed -n 2,5p "$0"; exit 2; }
if [ -z "$(find app/ui/dist/index.html -newer app/ui/index.html 2>/dev/null)" ] ||
  [ -n "$(find app/ui/src app/ui/*.ts devices themes palettes -newer app/ui/dist/index.html -type f | head -1)" ]; then
  (cd app/ui && npm run --silent build > /tmp/arc-page-build.txt 2>&1) || { cat /tmp/arc-page-build.txt; exit 1; }
fi
tool=target/page
mkdir -p target
[ "$tool" -nt tools/page.swift ] || swiftc -O -swift-version 5 tools/page.swift -o "$tool"
[ "$1" != --build ] || exit 0
mkdir -p "$2"
exec "$tool" "$1" "$2" "${4:-1080x760}" "$3"
