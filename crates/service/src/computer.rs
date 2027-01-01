//! What the service asks this computer for. The OS layer has the answers, and a test has pretend ones.

use std::io;
use std::time::Duration;

use model::Os;
pub use os::{Allowed, App, May};
use wire::signals::Time;

use crate::old_host;

pub trait Computer: Send + Sync {
    fn os(&self) -> Os;
    fn name(&self) -> String;
    fn time(&self) -> Time;
    /// The id of the app whose site can be read.
    fn browser(&self) -> &'static str;
    /// Only once it's allowed: the OS would ask the user.
    fn site(&self) -> Option<String>;
    fn allows(&self, what: May) -> Allowed;
    /// Lets the OS ask the user if it never has, and waits for the answer.
    fn ask(&self, what: May) -> Allowed;
    fn is_old_host_running(&self) -> bool;
    fn start_screensaver(&self) -> io::Result<()>;
    /// The addresses of every WLED on the local network. It takes a few seconds.
    fn find_wled(&self) -> io::Result<Vec<String>>;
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

    fn browser(&self) -> &'static str {
        os::BROWSER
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

    fn find_wled(&self) -> io::Result<Vec<String>> {
        os::find_on_network("_wled._tcp", Duration::from_secs(3))
    }
}
