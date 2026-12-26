# Releases

How a new version of the app gets to every Mac that has it. Built on 2026-12-26; none has been published yet.

## Making one

1. Get what's new onto `main`, and push it. GitHub runs the tests (`.github/workflows/test.yml`).
2. Write what's new under `## VERSION` in `CHANGELOG.md`, for the people who use the app, and push that too.
3. `tools/release.sh 0.2.0 --try` does everything but publish. It works on any branch.
4. `tools/release.sh 0.2.0` publishes.

It stops if it isn't on `main`, something isn't pushed, a test fails or the version is there already. Nothing is public before the build is done, so after a failure it can be run again. It needs `gh auth login` once.

The release has two files for Apple silicon:

| | |
|---|---|
| `Arc-Host-VERSION-arm64.dmg` | for a Mac's first time |
| `Arc-Host-VERSION-arm64.zip` | what the app updates itself from |

**It's built on the user's Mac and not on GitHub,** so the key to the certificate stays there. Whoever has that key can make an update that every installed app takes.

## What the app does

- **It looks** when it's opened, then once a day, and when the user clicks "Check for updates". The daily look can be turned off. It asks GitHub for the list of releases and sends nothing about the user or the computer.
- **It takes** the newest one that isn't a draft or a pre-release, is newer than itself and has a file for this processor.
- **It says so** in the window's top bar, in the icon's menu and on the Settings page. Nothing is installed without a click.
- **It installs** as with "Update from a file…" (`app.md`, "On another Mac"): only an app that's signed by the same certificate, whole, and of the version that the release says.

The code is `app/src/update.rs`. `ARC_HOST_RELEASES` gives it another address for the list, to try it out.

**A bad release:** make it a draft on GitHub, so nobody else gets it, and publish a newer one. Going back on one Mac is "Update from a file…" with the older `.zip`.

## Without a paid Apple account

Today's certificate is a free one for development. Two things come of that:

- **The first time on each Mac,** macOS has to be told to open it: System Settings, Privacy & Security, "Open Anyway". An update from inside the app doesn't need that.
- **The owner's email address is in the certificate's name,** and so in every file that's published.

**When there's a Developer ID certificate:**

1. Make one last release with the old certificate, whose `update.rs` also takes an app that's signed by the new one. Every Mac has to get that one first.
2. Sign with the new one from then on (`ARC_HOST_SIGN`), with the hardened runtime and a timestamp, and have Apple notarise the files. `macos-permissions.md` says what was tried of that.
3. macOS ties the permissions to the certificate, so each Mac asks for them once more after that update.
