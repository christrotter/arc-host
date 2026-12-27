//! What's in front: the app, and the site if it's the browser.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use model::Front;

use crate::Parts;
use crate::computer::{Allowed, App, May};
use crate::hub::Heard;

/// Between two looks at the browser's site while it's in front. Nothing says when that changes.
const SITE: Duration = Duration::from_millis(100);
/// Between two signs of life, and two looks whether the browser may be read by now.
const IDLE: Duration = Duration::from_secs(2);

pub fn run(parts: &Parts, apps: &Receiver<(App, Instant)>) {
    let (computer, site_every, idle) = (&parts.computer, SITE / parts.faster, IDLE / parts.faster);
    let (mut app, mut since) = (App::default(), Instant::now());
    let mut last = Front::default();
    let (mut may_read, mut next_try) = (false, since);
    loop {
        parts.engine.sign("the app in front");
        let is_browser = app.bundle_id.as_deref() == Some(computer.browser());
        if is_browser && !may_read && Instant::now() >= next_try {
            may_read = computer.allows(May::ReadSite) == Allowed::Yes;
            next_try = Instant::now() + idle;
        }
        // the site comes first, so its layer is the only one that's pushed
        let site = if is_browser && may_read { computer.site() } else { None };
        let front = Front { bundle_id: app.bundle_id.clone(), exe: app.exe.clone(), name: app.name.clone(), site };
        if front != last {
            parts.engine.set_front(front.clone(), since);
            parts.hub.tell(Heard::Front(front.clone()));
            last = front;
        }
        match apps.recv_timeout(if is_browser && may_read { site_every } else { idle }) {
            Ok(first) => (app, since) = apps.try_iter().last().unwrap_or(first),
            Err(RecvTimeoutError::Timeout) => since = Instant::now(),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
