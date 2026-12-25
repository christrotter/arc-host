//! Runs the app as it is, but with a window that nobody sees, and a script in its page. `tools/page.sh` is quicker for the
//! page alone. This is for what's around it. It never comes in front of what the user is doing.
//!
//!     cargo run --release -p app --example check SCRIPT.js [OUT]
//!
//! The script is the body of an async function. It has what's in `tools/page.js`, and
//!
//!     native.key(key, code, modifiers)  a real key, as macOS gives it to the window: ('q', 12, ['command'])
//!     native.shot(name)                 a picture of the page, in OUT
//!     native.buttons()                  where the window's own buttons are, from its top left
//!     native.window()                   whether it's visible and has the keyboard, and its size
//!     native.close(), native.show()     the window's close button, and the window again
//!     native.pick(esc)                  a click on the crosshair where the pointer is, or Esc, before it's ever seen
//!     native.folder()                   asks for a folder and cancels that before it's ever seen: what came of it
//!     native.quit(words)                prints the words and quits with ⌘Q, as the user does
//!
//! Whatever it returns is printed, and the app ends as if the user had quit it.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, process, thread};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventModifierFlags, NSEventType, NSImage,
    NSOpenPanel, NSScreenSaverWindowLevel, NSWindow, NSWindowButton,
};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSObjectNSKeyValueCoding, NSPoint, NSString, ns_string};
use objc2_web_kit::WKWebView;
use serde_json::{Value, json};
use tauri::{ActivationPolicy, AppHandle, Manager, RunEvent, WebviewWindow};

const MOST: Duration = Duration::from_secs(15);

const NATIVE: &str = r"
const asks = (window.__asks ??= []);
const native = new Proxy({}, { get: (_, what) => (...more) => new Promise((done) => asks.push({ what, more, done })) });
";

/// Does something on the main thread and waits for what comes of it.
fn on_main<T: Send + 'static>(app: &AppHandle, run: impl FnOnce(MainThreadMarker) -> T + Send + 'static) -> T {
    let (tell, done) = channel();
    let run = move || _ = tell.send(run(MainThreadMarker::new().expect("it's the main thread")));
    app.run_on_main_thread(run).unwrap();
    done.recv().unwrap()
}

/// What an expression in the page is.
fn value(window: &WebviewWindow, script: &str) -> Value {
    let (tell, done) = channel();
    window.eval_with_callback(script, move |json| _ = tell.send(json)).unwrap();
    done.recv_timeout(MOST).ok().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
}

/// The window is there for macOS and for the page, but nobody sees it or clicks on it. It can't just be off the screens:
/// macOS puts a window with a title bar back.
fn make_unseen(main: MainThreadMarker) {
    let window = ours(main);
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
}

fn ours(main: MainThreadMarker) -> Retained<NSWindow> {
    let windows = NSApplication::sharedApplication(main).windows();
    windows.iter().find(|window| window.title().to_string() == app::TITLE).expect("the app has a window")
}

/// The window first, as macOS does with a key, then the menu.
fn press(main: MainThreadMarker, key: &str, code: u16, held: &[String]) -> bool {
    let window = ours(main);
    let mut flags = NSEventModifierFlags::empty();
    for one in held {
        flags |= match one.as_str() {
            "command" => NSEventModifierFlags::Command,
            "shift" => NSEventModifierFlags::Shift,
            "option" => NSEventModifierFlags::Option,
            _ => NSEventModifierFlags::Control,
        };
    }
    let text = NSString::from_str(key);
    let mut is_menus = false;
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind, NSPoint::ZERO, flags, 0.0, window.windowNumber(), None, &text, &text, false, code,
        ).unwrap();
        if kind == NSEventType::KeyDown && !held.is_empty() {
            let menu = NSApplication::sharedApplication(main).mainMenu();
            is_menus =
                !window.performKeyEquivalent(&event) && menu.is_some_and(|menu| menu.performKeyEquivalent(&event));
        } else {
            window.sendEvent(&event);
        }
    }
    is_menus
}

/// Where the window's buttons are: left, top, width and height.
fn buttons(main: MainThreadMarker) -> Value {
    let window = ours(main);
    let height = window.frame().size.height;
    [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton]
        .into_iter()
        .filter_map(|which| {
            let button = window.standardWindowButton(which)?;
            let at = button.convertRect_toView(button.bounds(), None);
            Some(json!([at.origin.x, height - at.origin.y - at.size.height, at.size.width, at.size.height]))
        })
        .collect()
}

/// Picks an app, all in one go, so the covers never come on a screen and nobody's work is disturbed.
fn pick(main: MainThreadMarker, is_esc: bool) -> Value {
    let covers = || {
        let windows = NSApplication::sharedApplication(main).windows();
        windows
            .iter()
            .filter(|window| window.level() == NSScreenSaverWindowLevel && window.isVisible())
            .collect::<Vec<_>>()
    };
    let picked = Rc::new(RefCell::new(json!("nothing yet")));
    let to = picked.clone();
    os::pick_app("Click on a window", move |app| *to.borrow_mut() = json!(app.map(|app| app.name)));
    let shown = covers();
    let window = shown.first().expect("there's a screen");
    let hears = window.firstResponder().expect("something in it hears keys");
    if is_esc {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None,
            &NSString::from_str("\u{1b}"), &NSString::from_str("\u{1b}"), false, 53,
        ).unwrap();
        hears.keyDown(&event);
    } else {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None,
            0, 1, 1.0,
        ).unwrap();
        hears.mouseDown(&event);
    }
    json!({"covers": shown.len(), "left": covers().len(), "picked": *picked.borrow()})
}

thread_local! {
    /// what came of asking for a folder
    static FOLDER: RefCell<Value> = const { RefCell::new(Value::Null) };
}

/// Asks for a folder and cancels it, all in one go, so it never comes on a screen.
fn cancel_folder(main: MainThreadMarker) -> bool {
    FOLDER.set(json!("nothing yet"));
    os::pick_folder(app::TITLE, "Pick a folder", |folder| FOLDER.set(json!({"picked": folder})));
    let windows = NSApplication::sharedApplication(main).windows();
    let panel = windows.iter().find_map(|window| window.downcast::<NSOpenPanel>().ok());
    if let Some(panel) = &panel {
        panel.setAlphaValue(0.0);
        // SAFETY: nobody has to be its sender
        unsafe { panel.cancel(None) };
    }
    panel.is_some()
}

/// The page goes on drawing though nobody sees it. WebKit would stop that after a moment.
fn keep_drawing(window: &WebviewWindow) {
    window
        .with_webview(|view| {
            // SAFETY: on macOS that's what it is, and this is the main thread
            let view = unsafe { &*view.inner().cast::<WKWebView>() };
            // SAFETY: WebKit has this, for tests, and it's a yes or no
            unsafe {
                view.setValue_forKey(Some(&NSNumber::new_bool(false)), ns_string!("windowOcclusionDetectionEnabled"));
            }
        })
        .unwrap();
}

fn shot(window: &WebviewWindow, path: PathBuf) {
    let (tell, done) = channel();
    let save = move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit gives an image or nothing, for as long as this runs
        let png = unsafe { image.as_ref() }.and_then(|image| {
            let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
            // SAFETY: the properties are empty
            unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }
        });
        if let Some(png) = png {
            fs::write(&path, png.to_vec()).unwrap();
        }
        _ = tell.send(());
    };
    window
        .with_webview(move |view| {
            // SAFETY: on macOS that's what it is, and this is the main thread
            let view = unsafe { &*view.inner().cast::<WKWebView>() };
            // SAFETY: none given is the default one
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &RcBlock::new(save)) };
        })
        .unwrap();
    _ = done.recv_timeout(Duration::from_secs(5));
}

fn native(app: &AppHandle, window: &WebviewWindow, out: &std::path::Path, what: &str, more: &Value) -> Value {
    let text = |at: usize| more[at].as_str().unwrap_or_default().to_string();
    match what {
        "key" => {
            let (key, code) = (text(0), more[1].as_u64().unwrap_or_default() as u16);
            let held: Vec<String> = serde_json::from_value(more[2].clone()).unwrap_or_default();
            on_main(app, move |main| press(main, &key, code, &held)).into()
        }
        "shot" => {
            shot(window, out.join(text(0) + ".png"));
            Value::Null
        }
        "buttons" => on_main(app, buttons),
        "window" => {
            let size = window.inner_size().unwrap().to_logical::<f64>(window.scale_factor().unwrap());
            let is_active = on_main(app, |main| NSApplication::sharedApplication(main).isActive());
            json!({
                "isVisible": window.is_visible().unwrap(), "hasKeyboard": window.is_focused().unwrap() || is_active,
                "width": size.width, "height": size.height,
            })
        }
        "pick" => {
            let is_esc = more[0] == true;
            on_main(app, move |main| pick(main, is_esc))
        }
        "folder" => {
            let is_there = on_main(app, cancel_folder);
            let began = Instant::now();
            loop {
                let answer = on_main(app, |_| FOLDER.with_borrow(Value::clone));
                if answer != "nothing yet" || began.elapsed() > Duration::from_secs(3) {
                    return json!({"isThere": is_there, "answer": answer});
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
        "quit" => {
            println!("{}", text(0));
            on_main(app, |main| press(main, "q", 12, &["command".to_string()])).into()
        }
        "close" => {
            on_main(app, |main| ours(main).performClose(None));
            Value::Null
        }
        "show" => {
            app::show(app);
            Value::Null
        }
        _ => json!({"error": format!("there's no native.{what}")}),
    }
}

fn check(app: AppHandle, script: String, out: PathBuf) {
    let window = app.get_webview_window("main").unwrap();
    on_main(&app, make_unseen);
    app::show(&app);
    keep_drawing(&window);
    let began = Instant::now();
    while value(&window, "document.readyState === 'complete' && !!window.__TAURI__") != true {
        assert!(began.elapsed() < MOST, "the page never came");
        thread::sleep(Duration::from_millis(5));
    }
    let shared = include_str!("../../tools/page.js");
    let run = format!(
        "window.__end = null; (async () => {{ {shared} {NATIVE} return (async () => {{ {script} }})(); }})().then(
            (ok) => (window.__end = {{ ok: ok ?? null }}),
            (why) => (window.__end = {{ why: String(why) }}),
        ); null"
    );
    value(&window, &run);
    if value(&window, "window.__end === undefined") == true {
        println!("FAILED: the script can't be read, so something in it isn't JavaScript");
        return app.exit(1);
    }
    let next = "(() => { const one = window.__asks?.shift(); if (!one) return { end: window.__end };
        window.__done = one.done; return { what: one.what, more: one.more }; })()";
    let code = loop {
        let now = value(&window, next);
        if let Some(what) = now["what"].as_str() {
            let answer = native(&app, &window, &out, what, &now["more"]);
            value(&window, &format!("window.__done({answer}); null"));
        } else if let Some(why) = now["end"]["why"].as_str() {
            println!("FAILED {why}");
            break 1;
        } else if let Some(ok) = now["end"].get("ok") {
            println!("{}", ok.as_str().map_or_else(|| ok.to_string(), String::from));
            break 0;
        }
        if began.elapsed() > MOST {
            println!("FAILED: it took too long");
            break 1;
        }
        thread::sleep(Duration::from_millis(10));
    };
    app.exit(code);
}

fn main() {
    let mut arguments = env::args().skip(1);
    let Some(script) = arguments.next() else {
        eprintln!("check SCRIPT.js [OUT]");
        process::exit(2);
    };
    let script = fs::read_to_string(script).unwrap();
    let out = arguments.next().map_or_else(env::temp_dir, PathBuf::from);
    fs::create_dir_all(&out).unwrap();
    let started = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
    let script = format!("const started = {started};\n{script}");
    let mut task = Some((script, out));
    let mut app = app::build(false).unwrap();
    // macOS never brings such an app in front, so what the user types goes on to where it went
    app.set_activation_policy(ActivationPolicy::Prohibited);
    app.run(move |app, event| {
        if let RunEvent::Ready = event
            && let Some((script, out)) = task.take()
        {
            let app = app.clone();
            thread::spawn(move || check(app, script, out));
        }
    });
}
