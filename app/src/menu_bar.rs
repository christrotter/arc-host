//! The icon in the menu bar. A click on it shows the window or hides it, and one with the other button has a menu.

use std::mem::replace;
use std::sync::{Mutex, PoisonError};

use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry, include_image};

use crate::{TITLE, hide, show, window};

const ID: &str = "main";

const FINE: Image = include_image!("icons/menu.png");
/// There's no keyboard.
const EMPTY: Image = include_image!("icons/menu-empty.png");
const TROUBLE: Image = include_image!("icons/menu-trouble.png");

/// What the menu has depends on these.
struct Now {
    /// a newer app is there
    has_newer: bool,
    is_running: bool,
}

static NOW: Mutex<Now> = Mutex::new(Now { has_newer: false, is_running: false });

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let Now { has_newer, is_running } = *NOW.lock().unwrap_or_else(PoisonError::into_inner);
    let mut menu = MenuBuilder::new(app).text("open", format!("Open {TITLE}"));
    if has_newer {
        menu = menu.text("update", format!("Update {TITLE} to latest"));
    }
    menu = menu.separator();
    menu = match is_running {
        true => menu.text("restart", "Restart host service").text("stop", "Stop host service"),
        false => menu.text("start", "Start host service"),
    };
    menu.separator().text("quit", format!("Quit {TITLE}")).build()
}

/// Makes the menu again if something has changed.
fn change(app: &AppHandle, change: impl FnOnce(&mut Now) -> bool) -> tauri::Result<()> {
    if !change(&mut NOW.lock().unwrap_or_else(PoisonError::into_inner)) {
        return Ok(());
    }
    app.tray_by_id(ID).map_or(Ok(()), |icon| icon.set_menu(Some(menu(app)?)))
}

/// Has the newer app in the menu, if there's one.
pub fn offer(app: &AppHandle, has_newer: bool) -> tauri::Result<()> {
    change(app, |now| replace(&mut now.has_newer, has_newer) != has_newer)
}

/// Has what can be done with the service in the menu.
pub fn service_is(app: &AppHandle, is_running: bool) -> tauri::Result<()> {
    change(app, |now| replace(&mut now.is_running, is_running) != is_running)
}

pub fn add(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon_templated(EMPTY)
        .tooltip(TITLE)
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                turn(icon.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn turn(app: &AppHandle) {
    let is_in_front = window(app)
        .is_some_and(|window| window.is_visible().unwrap_or_default() && window.is_focused().unwrap_or_default());
    if is_in_front { hide(app) } else { show(app) }
}

/// Shows how the keyboard is. The page has the words for it.
pub fn set(app: &AppHandle, words: &str, kind: &str) -> tauri::Result<()> {
    let Some(icon) = app.tray_by_id(ID) else { return Ok(()) };
    icon.set_tooltip(Some(format!("{TITLE}: {words}")))?;
    icon.set_icon_templated(Some(match kind {
        "ready" => FINE,
        "trouble" => TROUBLE,
        _ => EMPTY,
    }))
}
