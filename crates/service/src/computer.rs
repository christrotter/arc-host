//! What the service asks this computer for. The OS layer has the answers, and a test has pretend ones.

use std::io;

use model::Os;
pub use os::{Allowed, App};
use wire::signals::Time;

use crate::old_host;

/// Something that the user has to allow first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    /// read the browser's site
    ReadSite,
    /// control other apps, for the meeting keys in Zoom, Teams and Slack
    Control,
}

pub trait Computer: Send + Sync {
    fn os(&self) -> Os;
    fn name(&self) -> String;
    fn time(&self) -> Time;
    /// Whether it's the one whose site can be read.
    fn is_browser(&self, app: &App) -> bool;
    /// Only once it's allowed: the OS would ask the user.
    fn site(&self) -> Option<String>;
    fn allows(&self, what: May) -> Allowed;
    /// Lets the OS ask the user if it never has, and waits for the answer.
    fn ask(&self, what: May) -> Allowed;
    fn is_old_host_running(&self) -> bool;
    fn start_screensaver(&self) -> io::Result<()>;
}

/// The one that this runs on.
pub struct ThisComputer {
    name: String,
}

impl ThisComputer {
    pub fn new() -> ThisComputer {
        ThisComputer { name: os::computer_name() }
    }
}

impl Default for ThisComputer {
    fn default() -> ThisComputer {
        ThisComputer::new()
    }
}

impl Computer for ThisComputer {
    fn os(&self) -> Os {
        os::OS
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn time(&self) -> Time {
        os::time()
    }

    fn is_browser(&self, app: &App) -> bool {
        app.bundle_id.as_deref() == Some(os::BROWSER)
    }

    fn site(&self) -> Option<String> {
        os::site()
    }

    fn allows(&self, what: May) -> Allowed {
        match what {
            May::ReadSite => os::allow_site(false),
            May::Control => os::allow_control(false),
        }
    }

    fn ask(&self, what: May) -> Allowed {
        match what {
            May::ReadSite => os::allow_site(true),
            May::Control => os::allow_control(true),
        }
    }

    fn is_old_host_running(&self) -> bool {
        os::is_running(old_host::PROGRAM)
    }

    fn start_screensaver(&self) -> io::Result<()> {
        os::start_screensaver()
    }
}
