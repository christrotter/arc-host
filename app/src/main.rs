//! `arc-host`, the app. macOS starts it when the user opens it, and at login with `--at-login`.

fn main() {
    let how = std::env::args().nth(1);
    if how.as_deref() == Some("--at-login") {
        if !os::login::may_run() {
            return;
        }
        if let Err(why) = os::update::open_quietly() {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return;
    }
    app::run(how.as_deref() != Some(os::update::QUIET));
}
