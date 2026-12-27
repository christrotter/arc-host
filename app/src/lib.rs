//! The app: a window with the page in `app/ui`, and an icon in the menu bar. It knows nothing about keyboards. The page asks
//! the service, and this passes that on and does what only a program on the computer can. `docs/app.md` describes it.

mod commands;
mod logs;
mod menu_bar;
mod service;
mod update;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::{panic, thread};

use serde_json::json;
#[cfg(target_os = "macos")]
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
#[cfg(target_os = "macos")]
use tauri::{ActivationPolicy, LogicalPosition, RunEvent, TitleBarStyle};
use tauri::{App, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry};

/// The window's name, here and in `capabilities/`.
const MAIN: &str = "main";
pub const TITLE: &str = "Arc Host";

/// The window waits for this long until there's something in it.
const LONGEST: Duration = Duration::from_millis(1500);

/// Before the app ends, the page hears whether a save worked. One takes a few seconds.
const SAVED: Duration = Duration::from_secs(20);

/// WebKit writes what the page keeps, unsaved changes for one, half a second later. The last ones would be lost otherwise.
const WRITTEN: Duration = Duration::from_millis(700);

const HOUR: Duration = Duration::from_secs(3600);

/// Whether the app is about to end.
static ENDS: AtomicBool = AtomicBool::new(false);

/// Whether the window is to be shown as soon as there's something in it.
struct Waits(AtomicBool);

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// Shows the window, over what's in front.
pub fn show(app: &AppHandle) {
    let Some(window) = window(app) else { return };
    // whoever quits and opens it again at once has it back
    ENDS.store(false, Ordering::Relaxed);
    if !window.is_visible().unwrap_or_default() {
        // it can still tell what's in front, as this isn't yet
        _ = app.emit("heard", json!({"event": "opened"}));
    }
    #[cfg(target_os = "macos")]
    {
        _ = app.show();
    }
    _ = window.unminimize();
    _ = window.show();
    _ = window.set_focus();
    // its keys go to the page
    _ = window.as_ref().set_focus();
}

/// Hides the window. What was in front before it is there again.
fn hide(app: &AppHandle) {
    _ = window(app).map(|window| window.hide());
    #[cfg(target_os = "macos")]
    {
        _ = app.hide();
    }
}

/// Ends the app. The window is gone at once.
fn quit(app: &AppHandle) {
    end(app, || {});
}

/// Ends the app once the page has its answers, and does this last.
fn end(app: &AppHandle, last: impl FnOnce() + Send + 'static) {
    hide(app);
    ENDS.store(true, Ordering::Relaxed);
    let app = app.clone();
    thread::spawn(move || {
        service::wait_for_answers(SAVED);
        thread::sleep(WRITTEN);
        if ENDS.load(Ordering::Relaxed) {
            last();
            app.exit(0);
        }
    });
}

/// The page has something to show.
fn is_ready(app: &AppHandle) {
    if app.state::<Waits>().0.swap(false, Ordering::Relaxed) {
        show(app);
    }
}

/// No menu is seen, as the app has only an icon in the menu bar. It's what ⌘C, ⌘Z, ⌘W and the like go by.
#[cfg(target_os = "macos")]
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let quit = MenuItemBuilder::with_id("quit", "Quit").accelerator("Cmd+Q").build(app)?;
    let own = SubmenuBuilder::new(app, TITLE).hide().separator().item(&quit).build()?;
    let edit = SubmenuBuilder::new(app, "Edit").undo().redo().separator().cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().close_window().build()?;
    MenuBuilder::new(app).items(&[&own, &edit, &window]).build()
}

fn set_up(app: &mut App, is_shown: bool) -> tauri::Result<()> {
    let handle = app.handle().clone();
    // a window on Windows would have it at its top, and the page has those keys there anyway
    #[cfg(target_os = "macos")]
    app.set_menu(menu(&handle)?)?;
    // the icon's menu too
    app.on_menu_event(|app, event| match event.id().as_ref() {
        "open" => show(app),
        "update" => {
            show(app);
            _ = app.emit("heard", json!({"event": "showUpdate"}));
        }
        "quit" => quit(app),
        _ => {}
    });
    app.manage(Waits(AtomicBool::new(is_shown)));
    app.manage(service::follow({
        let app = handle.clone();
        move |event| {
            update::hear(&event);
            _ = app.emit("heard", event);
        }
    }));
    menu_bar::add(&handle)?;
    let window = WebviewWindowBuilder::new(&handle, MAIN, WebviewUrl::default())
        .title(TITLE)
        .inner_size(1080.0, 760.0)
        .min_inner_size(860.0, 520.0)
        .visible(false)
        .focused(is_shown);
    let window = with_bar(window).build()?;
    window.on_window_event({
        let app = handle.clone();
        move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // opening it again takes no time then
                api.prevent_close();
                hide(&app);
            }
        }
    });
    os::keep_frame(TITLE);
    // a page that isn't seen may not have a clock of its own
    thread::spawn({
        let app = handle.clone();
        move || {
            loop {
                thread::sleep(HOUR);
                _ = app.emit("heard", json!({"event": "hour"}));
            }
        }
    });
    thread::spawn(move || {
        thread::sleep(LONGEST);
        is_ready(&handle);
    });
    Ok(())
}

/// The bar that the page draws is the window's own on macOS, and leaves room for its buttons. Windows has its own above it.
#[cfg(target_os = "macos")]
fn with_bar<'a>(window: WebviewWindowBuilder<'a, Wry, AppHandle>) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    window
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(LogicalPosition::new(16.0, 24.0))
}

#[cfg(not(target_os = "macos"))]
fn with_bar<'a>(window: WebviewWindowBuilder<'a, Wry, AppHandle>) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    window
}

/// The app, with its window shown once there's something in it, or only the icon.
pub fn build(is_shown: bool) -> tauri::Result<App> {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |failure| {
        before(failure);
        service::note(failure.to_string());
    }));
    let builder = tauri::Builder::default();
    // with only the icon, what the user is doing stays in front
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(is_shown);
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::ask,
            commands::listen,
            commands::apps,
            commands::app,
            commands::point,
            commands::folder,
            commands::open_firmware,
            commands::save_firmware,
            commands::reveal,
            commands::build,
            commands::update,
            commands::look_for_update,
            commands::get_update,
            commands::login,
            commands::start,
            commands::stop,
            commands::restart,
            commands::disable,
            commands::privacy,
            commands::logs,
            commands::log,
            commands::browse,
            commands::note,
            commands::ready,
            commands::state,
        ])
        .setup(move |app| Ok(set_up(app, is_shown)?))
        .build(tauri::generate_context!())?;
    // before it runs, or it's in the Dock for a moment
    #[cfg(target_os = "macos")]
    let app = {
        let mut app = app;
        app.set_activation_policy(ActivationPolicy::Accessory);
        app
    };
    Ok(app)
}

pub fn run(is_shown: bool) {
    if !os::is_first() {
        return;
    }
    let app = match build(is_shown) {
        Ok(app) => app,
        Err(why) => {
            eprintln!("{why}");
            service::note(format!("it couldn't start: {why}"));
            std::process::exit(1);
        }
    };
    thread::spawn(|| {
        os::update::build();
        os::login::keep_icon();
    });
    // it was opened again, while it runs already
    os::when_opened_again({
        let app = app.handle().clone();
        move || show(&app)
    });
    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = _event {
            show(_app);
        }
    });
}
