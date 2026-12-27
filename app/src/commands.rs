//! What the page can have the app do. `app/ui/src/shell.ts` has the page's side.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use client::error;
use os::{Known, Login, May};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, State};

use crate::logs::{Listed, Part};
use crate::service::Follower;
use crate::themes::{self, Themes};
use crate::update::Newer;
use crate::{TITLE, end, is_ready, logs, menu_bar, service, update, window};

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

/// Lets the user pick a release file, and has the service keep it. The panel is what lets this program read it, wherever it
/// is. It gives the service's answer, or nothing if they don't pick one.
#[tauri::command]
pub async fn open_firmware(app: AppHandle) -> Result<Option<Value>, Value> {
    /// far more than one has
    const BIGGEST: u64 = 64 << 20;
    let (tell, picked) = channel();
    let run = move || os::pick_file(TITLE, "Pick a firmware file (.arcfirmware)", move |file| _ = tell.send(file));
    app.run_on_main_thread(run).map_err(error)?;
    let open = move || {
        let Some(path) = picked.recv().ok().flatten() else { return Ok(None) };
        let size = fs::metadata(&path).map_err(error)?.len();
        let text = if size > BIGGEST { None } else { String::from_utf8(fs::read(&path).map_err(error)?).ok() };
        let text = text.ok_or_else(|| error("it isn't a firmware file"))?;
        service::ask(json!({"do": "openFirmware", "text": text})).map(Some)
    };
    aside(open).await.map_err(error)?
}

/// Has the service put a build in a release file, and writes that to a folder that the user picks. It gives where it is.
#[tauri::command]
pub async fn save_firmware(app: AppHandle, firmware: String) -> Result<Option<PathBuf>, Value> {
    let folder = folder(app, "Pick a folder for the firmware file".into()).await.map_err(error)?;
    let Some(folder) = folder else { return Ok(None) };
    let save = move || {
        let made = service::ask(json!({"do": "makeRelease", "firmware": firmware}))?;
        let (Some(name), Some(text)) = (made["name"].as_str(), made["text"].as_str()) else {
            return Err(error("the service made nothing"));
        };
        let path = folder.join(name);
        fs::write(&path, text).map_err(error)?;
        Ok(Some(path))
    };
    aside(save).await.map_err(error)?
}

#[tauri::command]
pub async fn reveal(path: PathBuf) -> Result<(), String> {
    aside(move || os::reveal(&path)).await?
}

/// When this app was built, and from what. It's none if it isn't an installed one.
#[tauri::command]
pub async fn build() -> Result<Option<String>, String> {
    aside(os::update::build).await
}

/// Looks for a newer app in the releases. If there's one, the icon's menu has it too.
#[tauri::command]
pub async fn look_for_update(app: AppHandle) -> Result<Option<Newer>, String> {
    let found = aside(update::look).await??;
    let version = found.as_ref().map(|found| found.version.clone());
    menu_bar::offer(&app, version.as_deref()).map_err(|why| why.to_string())?;
    Ok(found)
}

/// Gets the newer app that was found, puts it in this one's place, and starts the service and the app again.
#[tauri::command]
pub async fn get_update(app: AppHandle) -> Result<(), String> {
    aside(move || {
        update::install_found()?;
        end(&app, update::start_again);
        Ok(())
    })
    .await?
}

/// Lets the user pick a newer app, puts it in this one's place, and starts the service and the app again. Unsaved changes
/// are kept by the page. It gives whether they picked one.
#[tauri::command]
pub async fn update(app: AppHandle) -> Result<bool, String> {
    let (tell, picked) = channel();
    let run = move || os::pick_file(TITLE, "Pick an Arc Host update (.zip)", move |file| _ = tell.send(file));
    app.run_on_main_thread(run).map_err(|why| why.to_string())?;
    let install = move || {
        let Some(file) = picked.recv().ok().flatten() else { return Ok(false) };
        update::install(&file, None)?;
        end(&app, update::start_again);
        Ok(true)
    };
    aside(install).await?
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
    aside(|| {
        os::login::start()?;
        service::wait_until(true)
    })
    .await?
}

/// Stops the service until it's started again, or until the next login.
#[tauri::command]
pub async fn stop() -> Result<(), String> {
    aside(|| {
        update::refuse_while_busy("Stop it")?;
        os::login::end()?;
        service::wait_until(false)
    })
    .await?
}

#[tauri::command]
pub async fn restart() -> Result<(), String> {
    aside(|| {
        update::refuse_while_busy("Restart it")?;
        os::login::restart()?;
        service::wait_until(true)
    })
    .await?
}

/// Stops the service, and it isn't started at login any more.
#[tauri::command]
pub async fn disable() -> Result<(), String> {
    aside(|| {
        update::refuse_while_busy("Turn it off")?;
        os::login::stop()?;
        service::wait_until(false)
    })
    .await?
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
pub async fn themes(seen: String) -> Result<Option<Themes>, String> {
    aside(move || themes::read(&seen)).await
}

#[tauri::command]
pub async fn save_palette(id: String, text: String) -> Result<(), String> {
    aside(move || themes::save_palette(&id, &text)).await?
}

#[tauri::command]
pub async fn delete_palette(id: String) -> Result<(), String> {
    aside(move || themes::delete_palette(&id)).await?
}

/// Shows the folder for the user's own themes.
#[tauri::command]
pub async fn show_themes() -> Result<(), String> {
    aside(|| os::reveal(&themes::make_folder().map_err(|why| why.to_string())?)).await?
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
