//! What the page can have the app do. `app/ui/src/shell.ts` has the page's side.

use std::path::PathBuf;
use std::sync::mpsc::channel;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use client::error;
use os::{Known, Login, May};
use serde::Serialize;
use serde_json::Value;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, State};

use crate::logs::{Listed, Part};
use crate::service::Follower;
use crate::{TITLE, is_ready, logs, menu_bar, service, window};

/// An app on this computer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    bundle_id: String,
    name: String,
    /// its picture, as an address with all of it inside
    icon: Option<String>,
}

fn shown(Known { bundle_id, name, picture }: Known) -> Shown {
    let icon = picture.map(|png| format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png)));
    Shown { bundle_id, name, icon }
}

/// Does something that can take a while, away from the threads that the window needs.
async fn aside<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    spawn_blocking(run).await.map_err(|why| why.to_string())
}

#[tauri::command]
pub async fn ask(request: Value) -> Result<Value, Value> {
    aside(move || service::ask(request)).await.map_err(error)?
}

#[tauri::command]
pub fn listen(follower: State<Follower>) {
    follower.again();
}

#[tauri::command]
pub async fn apps() -> Result<Vec<Shown>, String> {
    aside(|| os::running_apps().into_iter().map(shown).collect()).await
}

#[tauri::command]
pub async fn app(bundle_id: Option<String>, name: Option<String>) -> Result<Option<Shown>, String> {
    let find = move || match (bundle_id, name) {
        (Some(id), _) => os::app_with_id(&id),
        (_, Some(name)) => os::app_with_name(&name),
        _ => None,
    };
    aside(move || find().map(shown)).await
}

/// Lets the user click on a window of the app that they mean. This app's own is out of the way meanwhile.
#[tauri::command]
pub async fn point(app: AppHandle) -> Result<Option<Shown>, String> {
    let (tell, picked) = channel();
    let run = move || {
        let hint = "Click on a window of the app. Esc stops";
        os::pick_app(hint, move |app| _ = tell.send(app));
    };
    let window = window(&app).ok_or("there's no window")?;
    window.hide().map_err(|why| why.to_string())?;
    app.run_on_main_thread(run).map_err(|why| why.to_string())?;
    let picked = aside(move || picked.recv().ok().flatten()).await;
    _ = window.show();
    _ = window.set_focus();
    picked.map(|picked| picked.map(shown))
}

/// Lets the user pick a folder. `what` says what it's for.
#[tauri::command]
pub async fn folder(app: AppHandle, what: String) -> Result<Option<PathBuf>, String> {
    let (tell, picked) = channel();
    let run = move || os::pick_folder(TITLE, &what, move |folder| _ = tell.send(folder));
    app.run_on_main_thread(run).map_err(|why| why.to_string())?;
    aside(move || picked.recv().ok().flatten()).await
}

#[tauri::command]
pub async fn reveal(path: PathBuf) -> Result<(), String> {
    aside(move || os::reveal(&path)).await?
}

/// Whether the service runs, now and after each login.
#[tauri::command]
pub async fn login() -> Result<&'static str, String> {
    let words = |login| match login {
        Login::On => "on",
        Login::Off => "off",
        Login::NeedsUser => "needs user",
        Login::NotFound => "not found",
    };
    aside(move || words(os::login::status())).await
}

#[tauri::command]
pub async fn start() -> Result<(), String> {
    aside(os::login::start).await?
}

#[tauri::command]
pub async fn stop() -> Result<(), String> {
    aside(os::login::stop).await?
}

/// Shows where the user allows `site` or `control`.
#[tauri::command]
pub async fn privacy(what: String) -> Result<(), String> {
    let what = if what == "site" { May::ReadSite } else { May::Control };
    aside(move || os::show_privacy(what)).await?
}

#[tauri::command]
pub async fn logs() -> Result<Vec<Listed>, String> {
    aside(logs::list).await
}

#[tauri::command]
pub async fn log(name: String, from: u64) -> Result<Part, String> {
    aside(move || logs::read(&name, from)).await?.map_err(|why| why.to_string())
}

#[tauri::command]
pub async fn browse(address: String) -> Result<(), String> {
    aside(move || os::open_address(&address)).await?
}

#[tauri::command]
pub async fn note(text: String) -> Result<(), String> {
    aside(move || service::note(text)).await
}

#[tauri::command]
pub fn ready(app: AppHandle) {
    is_ready(&app);
}

#[tauri::command]
pub fn state(app: AppHandle, words: &str, kind: &str) -> Result<(), String> {
    menu_bar::set(&app, words, kind).map_err(|why| why.to_string())
}
