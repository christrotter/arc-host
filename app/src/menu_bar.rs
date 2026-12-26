//! The icon in the menu bar. A click on it shows the window or hides it, and one with the other button has a menu.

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

fn menu(app: &AppHandle, newer: Option<&str>) -> tauri::Result<Menu<Wry>> {
    let mut menu = MenuBuilder::new(app).text("open", format!("Open {TITLE}"));
    if let Some(version) = newer {
        menu = menu.text("update", format!("Update to {version}…"));
    }
    menu.separator().text("quit", format!("Quit {TITLE}")).build()
}

/// Has the newer app's version in the menu, if there's one.
pub fn offer(app: &AppHandle, newer: Option<&str>) -> tauri::Result<()> {
    app.tray_by_id(ID).map_or(Ok(()), |icon| icon.set_menu(Some(menu(app, newer)?)))
}

pub fn add(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon_templated(EMPTY)
        .tooltip(TITLE)
        .menu(&menu(app, None)?)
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
