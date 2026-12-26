# macOS permissions for the background service

Found in phase 0 on macOS 27.0.1 (2026-12-24), with a small signed app and a service that launchd starts. The real service is built the same way (`tools/bundle-macos.sh`, `service.md`). What's still open is at the end.

**The service can hold its own permissions,** Accessibility and Automation both. macOS asks about the service itself, not about whatever started it, and remembers the answer. The app doesn't have to be running.

**Nothing essential uses Accessibility.** Only two features do, as in the old app, and arc-host works without them. See macOS 27.3 below for why.

## Where the service's program goes

| Place inside the app | Listed in System Settings as |
|---|---|
| next to the app's own program, in `Contents/MacOS/` (**use this one**) | the app: one name for the user to find |
| in a small app of its own, in `Contents/Library/LoginItems/` | its own name, apart from the app |

Both work. Apple's engineer was surprised that the first does ([Apple forum](https://developer.apple.com/forums/thread/853725)), so a macOS update could change it. The second is the way out, at the cost of asking the user again.

The app registers the service with `SMAppService.agent(plistName:)`, and so does `arc service on`. The plist goes in `Contents/Library/LaunchAgents` and names the program with `BundleProgram`. macOS turned it on at once, with nothing to approve, and starts it at login.

Two things about `SMAppService`, found in phase 2:

- **It says "not found" about a service that was never on,** and not only when the plist is missing. `os::login::status` looks for the plist itself.
- **A program that's started through a link isn't in its app,** as far as macOS can see. `arc service` starts itself again by its real path.

## What needs a permission

| What the service does | Permission | What happened |
|---|---|---|
| Reads what a keyboard prints (QMK's console) | none, as for raw HID | opened through `crates/os` from a terminal, and its text came within 3 ms, while the board scanned 3,100 times a second (2026-12-26). Not checked yet from the service that launchd starts |
| Talks to a board over raw HID | none: macOS guards the interface a board types through, not this one | opened in 3 ms and answered `_IDENT` in 2 ms, with Input Monitoring off |
| Hears which app is in front | none | works with no window |
| Reads Chrome's site | Automation, for Chrome | asked once, kept over a restart of the Mac and four updated builds |
| Works the meeting keys in Zoom, Teams and Slack; reads an app's shortcuts from its menus | Accessibility | the running service noticed it being switched on, and read the window in front in 10-18 ms. Kept over a restart of the Mac and two updated builds. A read can fail while the app in front is still starting, so try again |
| Works the meeting keys in Meet | Automation, for Chrome | not tried. From the old app: Chrome also needs View > Developer > Allow JavaScript from Apple Events |
| Shows layers and meetings on WLED | Local Network | asked by macOS at the first try, and kept over two updated builds. See below |
| Lets the user pick an app by clicking its window | none | the app does it as the old one did, from macOS's window list, which takes 5 ms |
| Installs firmware: the bootloader's drive | Removable volumes | asked at the first install on a real keyboard, which went on once it was allowed (2026-12-25). The install says so and goes on once it's allowed |
| Writes in `~/Documents`: a folder copy kept there | Documents folder | asked at the first read, and the thread that was reading stood still until the answer, 4.4 s later |

## Rules

- **Ask when the user turns on or uses something that needs it,** never at startup. An Apple Event makes macOS ask by itself, so look first whether it's allowed (`AEDeterminePermissionToAutomateTarget`, without asking). The service and the meeting helper both do.
- **A first read in Documents, Desktop or Downloads starts from a click,** and never on a thread the keyboard waits for.
- **Read Chrome with Apple Events sent by the service** (`NSAppleEventDescriptor`), never by running `osascript`. Chrome answers in about 40 ms, 180 at worst. A process per poll is what made app launches hang in the old host (its issue 53).
- **Sign every build with the same certificate,** test builds too. macOS ties a permission to the app's id and its certificate.
- **Update by renaming the new `Contents` into the app's folder,** which has to stay where it is (`app.md`, "On another Mac"), then `launchctl kickstart -k gui/<uid>/<label>`. The old service runs on until then.
- **Give each permission its reason in `Info.plist`** (`crates/os/macos/Info.plist`). The dialog shows it.

## The local network

From [Apple's technical note](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy), and as it went on 2026-12-25 (macOS 27.0.1):

- An ordinary connection to WLED counts, also from a background service that launchd starts.
- macOS asks at the first one, with no app window open. Until the user answers, each try fails with `No route to host` (65). The service tries again every second, so WLED had everything a second after the answer.
- The user's choice is for the whole app. No program can ask what it was: `arc status` only shows that WLED doesn't answer.

## macOS 27.3

Read about, not tried: phase 0 ran on 27.0.1, and 27.3 came out on 2026-12-14 ([Huntress](https://www.huntress.com/blog/macos-tcc-privacy-controls)).

- **The permission stays, renamed** "System & App Protection Override". It was "Accessibility" up to macOS 26, then "Device Control and Data Access". The new "Accessibility" list is only for screen readers and the like.
- **What the user already allowed stays allowed** ([Apple's note to developers](https://developer.apple.com/news/?id=oqng0zjk)). It gives no end date, and tells developers to cope with being allowed only some apps.
- **For a new app,** the user picks which apps it may control, each "Ask First" or "At Any Time". Or they let it control everything, after confirming five warnings and a password ([Apple's page for users](https://support.apple.com/149699)).
- **The app's own request may show nothing.** During the beta, developers found that it no longer opened a dialog or put the app in the list ([Apple forum](https://developer.apple.com/forums/thread/860570)). So the app has to show the steps itself.
- **The menu bar shows** when an app is using it ([TidBITS](https://tidbits.com/2026/12/08/macos-27-3-makes-powerful-app-permissions-scarier-and-more-confusing/)).

What that means here: ask only for Zoom, Teams and Slack, "At Any Time", and only when the user turns the meeting keys on for them. If Apple closes this one day, those three would lose their live led. Their keys could still type the app's own shortcut while it's in front. Meet goes through Chrome, so it isn't affected.

Reading an app's shortcuts would need that app chosen too, each time a new one is customised.

## Seeing what macOS decided

```
/usr/bin/log show --info --debug --last 5m --style compact --predicate 'process == "tccd"' | grep <app id>
```

Without `--info --debug` it shows nothing, and `log` alone is something else in zsh. `Sub:{…}` is who the permission belongs to. To be asked again: `tccutil reset Accessibility <app id>` (or `AppleEvents`, `SystemPolicyDocumentsFolder`).

## Still open

- **macOS 27.3:** whether it treats a background service the same way, and what the service sees when it's allowed only some apps.
- **An app that comes from another Mac** and isn't notarised: that "Open Anyway" is enough for its service too (`app.md`, "On another Mac").
- **Asking from a notarised build,** if it ever is one. That takes a paid Apple account. Permissions already given held, and raw HID worked, in a build signed the way notarising needs (hardened runtime, with the `com.apple.security.automation.apple-events` entitlement).
