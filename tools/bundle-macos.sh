#!/bin/bash
# bundle-macos.sh [install | package]: builds the app with its page, the service, the command line and the meeting helper, and puts
# them in a signed app, target/bundle/Arc Host.app. With "install" that goes to ~/Applications, in place of the one there,
# and the service is started again if it was on. It doesn't turn the service on: the app or `arc service on` does. With
# "package" it's also put in two files in target/bundle, Arc-Host-VERSION-PROCESSOR: a .dmg for a Mac's first time, and a
# .zip that the app updates itself from. See docs/app.md, "On another Mac". tools/release.sh publishes them.
#
# macOS ties what the user has allowed to the certificate, so it has to be the same one each time. It's the only one in
# the keychain, or the one that ARC_HOST_SIGN names.
set -euo pipefail
cd "$(dirname "$0")/.."
from=crates/os/macos app="target/bundle/Arc Host.app" installed="$HOME/Applications/Arc Host.app"
label=local.arc-host.service icon=local.arc-host.icon

identities=$(security find-identity -v -p codesigning | awk '/"/ {print $2}' | sort -u)
sign=${ARC_HOST_SIGN:-$identities}
if [ "$(wc -w <<<"$sign")" -ne 1 ]; then
  echo "there are $(wc -w <<<"$sign" | tr -d ' ') certificates to sign with, so say which in ARC_HOST_SIGN" >&2
  exit 1
fi

(
  cd app/ui
  # exactly what's in the lock file, and no scripts of theirs
  [ -d node_modules ] || npm ci --ignore-scripts --silent
  npm run --silent build >/dev/null
)
cargo build --release --quiet -p service -p cli -p app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Library/LaunchAgents"
swiftc -O -o "$app/Contents/MacOS/arc-meeting" $from/meeting.swift
cp target/release/arc-host target/release/arc target/release/arc-service "$app/Contents/MacOS/"
icons=target/bundle/icon.iconset
mkdir -p $icons
for side in 16 32 128 256; do
  sips -z $side $side app/icons/app.png --out $icons/icon_${side}x$side.png >/dev/null
  sips -z $((2 * side)) $((2 * side)) app/icons/app.png --out $icons/icon_${side}x$side@2x.png >/dev/null
done
iconutil -c icns $icons -o "$app/Contents/Resources/icon.icns"
cp $from/$label.plist $from/$icon.plist "$app/Contents/Library/LaunchAgents/"
cp $from/Info.plist "$app/Contents/"
version=$(target/release/arc --version)
plutil -insert CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -insert CFBundleVersion -string "$version" "$app/Contents/Info.plist"
# each build's own, so the app can tell whether the service that runs is from another
commit=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
[ -z "$(git status --porcelain 2>/dev/null)" ] || commit="$commit, changed"
plutil -insert ArcBuild -string "$(date '+%Y-%m-%d %H:%M:%S') ($commit)" "$app/Contents/Info.plist"
for program in arc arc-service arc-meeting; do
  codesign --force --timestamp=none --sign "$sign" --identifier local.arc-host.${program#arc-} \
    "$app/Contents/MacOS/$program" 2>/dev/null
done
codesign --force --timestamp=none --sign "$sign" "$app" 2>/dev/null
codesign --verify --deep --strict "$app"
echo "built $app $version"

if [ "${1:-}" = package ]; then
  to="target/bundle/Arc-Host-$version-$(uname -m)" image=target/bundle/image
  rm -rf target/bundle/Arc-Host-*.zip target/bundle/Arc-Host-*.dmg $image
  ditto -c -k --keepParent "$app" "$to.zip"
  # what its window shows: the app, and the folder to drag it to
  mkdir $image
  cp -R "$app" $image/
  ln -s /Applications $image/Applications
  hdiutil create -quiet -volname "Arc Host" -srcfolder $image -format UDZO "$to.dmg"
  rm -rf $image
  codesign --force --timestamp=none --sign "$sign" "$to.dmg" 2>/dev/null
  echo "packed $to.dmg and .zip"
fi

if [ "${1:-}" = install ]; then
  # What's in the app's folder is renamed into place, and the service that runs keeps its own until it's started again.
  # The folder itself stays: macOS follows it wherever it's moved, and would start the service from there
  mkdir -p "$installed"
  new="$HOME/Applications/.arc-host-new" old="$HOME/Applications/.arc-host-old"
  rm -rf "$new" "$old"
  cp -R "$app/Contents" "$new"
  if [ -e "$installed/Contents" ]; then
    # the way back, which "Update from a file…" takes
    ditto -c -k --keepParent "$installed" target/bundle/replaced.zip
    mv "$installed/Contents" "$old"
  fi
  mv "$new" "$installed/Contents"
  rm -rf "$old"
  if launchctl print "gui/$(id -u)/$label" >/dev/null 2>&1; then
    build=$(plutil -extract ArcBuild raw -o - "$installed/Contents/Info.plist") arc="$installed/Contents/MacOS/arc"
    is_new() {
      for _ in $(seq 40); do
        runs=$("$arc" status --json 2>/dev/null | plutil -extract build raw -o - - 2>/dev/null) || runs=
        if [ "$runs" = "$build" ]; then return 0; fi
        sleep 0.25
      done
      return 1
    }
    # it waits for ever if macOS can't start the service
    launchctl kickstart -k "gui/$(id -u)/$label" &
    kick=$!
    if ! is_new; then
      kill $kick 2>/dev/null || true
      echo "the new service didn't come up, so it's turned off and on"
      "$arc" service off
      sleep 1
      "$arc" service on
      is_new || { echo "installed, but the service that runs isn't the new one: ${runs:-no answer}" >&2; exit 1; }
    fi
    echo "installed, and the service was started again"
  else
    echo "installed: \"$installed/Contents/MacOS/arc\" service on"
  fi
  if pgrep -qf "^$installed/Contents/MacOS/arc-host"; then
    echo "Arc Host is open: quit it and open it again for the new one"
  fi
fi
