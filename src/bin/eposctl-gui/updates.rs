//! Looks for a newer eposctl release now and then (model, no UI). It only
//! tells the user: nothing is downloaded or installed.
//!
//! GitHub answers `/releases/latest` with a redirect to the newest release, so
//! the tag in the `Location` header is all that is needed. The request carries
//! nothing but the program's name and version.

use std::fmt;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use eposctl::win::wide;
use windows_sys::Win32::Networking::WinHttp as http;

const HOST: &str = "github.com";
const LATEST: &str = "/hiyufan/eposctl/releases/latest";
const TAG_PATH: &str = "/hiyufan/eposctl/releases/tag/";

/// A release number, `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    /// `0.3.4` or `v0.3.4`; nothing else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || parts.next()?.parse().ok();
        let version = Self([next()?, next()?, next()?]);
        parts.next().is_none().then_some(version)
    }

    fn running() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has a plain version")
    }

    /// The page with this release's notes and downloads.
    pub fn url(self) -> String {
        format!("https://{HOST}{TAG_PATH}v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// What the last check found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Found {
    #[default]
    Unknown,
    UpToDate,
    Newer(Version),
    Failed,
}

#[derive(Default)]
pub struct Updates {
    found: Found,
    checked: Option<Instant>,
    pending: Option<Receiver<Option<Version>>>,
}

impl Updates {
    const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
    /// After a failed check, such as at start-up before the network is ready.
    const RETRY: Duration = Duration::from_secs(60 * 60);

    pub fn found(&self) -> Found {
        self.found
    }

    pub fn newer(&self) -> Option<Version> {
        match self.found {
            Found::Newer(version) => Some(version),
            _ => None,
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// It is time for another automatic check.
    pub fn due(&self) -> bool {
        let wait = if self.found == Found::Failed { Self::RETRY } else { Self::EVERY };
        !self.busy() && self.checked.is_none_or(|t| t.elapsed() >= wait)
    }

    /// Ask GitHub, on a thread so the UI keeps drawing.
    pub fn check(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        self.checked = Some(Instant::now());
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(latest());
            ctx.request_repaint();
        });
        self.pending = Some(rx);
    }

    /// Take in the answer of a finished check.
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        let answer = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(answer) => answer,
            Err(TryRecvError::Disconnected) => None,
        };
        self.pending = None;
        self.found = match answer {
            Some(version) if version > Version::running() => Found::Newer(version),
            Some(_) => Found::UpToDate,
            // Offline for a moment: an update found earlier still stands.
            None if self.newer().is_some() => self.found,
            None => Found::Failed,
        };
    }
}

/// The newest release, or `None` if GitHub cannot be reached or says something odd.
fn latest() -> Option<Version> {
    #[cfg(debug_assertions)]
    if let Some(version) = crate::debug::latest_version() {
        return Version::parse(&version);
    }
    version_in(&redirect_of(HOST, LATEST)?)
}

/// The version in the address of a release page.
fn version_in(location: &str) -> Option<Version> {
    Version::parse(location.rsplit_once(TAG_PATH)?.1)
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP, is not null and is closed once.
        unsafe { http::WinHttpCloseHandle(self.0) };
    }
}

/// Where `https://<host><path>` redirects to, without going there.
fn redirect_of(host: &str, path: &str) -> Option<String> {
    const HTTPS: u16 = 443;
    const TIMEOUT_MS: i32 = 10_000;
    let agent = wide(concat!("eposctl/", env!("CARGO_PKG_VERSION")));
    let (host, path, verb) = (wide(host), wide(path), wide("HEAD"));
    let null = std::ptr::null();
    let never = http::WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    let mut location = [0u16; 512];
    let mut size = size_of_val(&location) as u32;
    // SAFETY: strings are NUL-terminated and outlive the calls, handles are
    // checked and closed in reverse order; the option is a u32 and `location`
    // is writable for `size` bytes, which the call updates to the bytes written.
    unsafe {
        let session =
            Handle::new(http::WinHttpOpen(agent.as_ptr(), http::WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null, null, 0))?;
        http::WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS);
        let server = Handle::new(http::WinHttpConnect(session.0, host.as_ptr(), HTTPS, 0))?;
        let secure = http::WINHTTP_FLAG_SECURE;
        let request = Handle::new(http::WinHttpOpenRequest(
            server.0,
            verb.as_ptr(),
            path.as_ptr(),
            null,
            null,
            std::ptr::null(),
            secure,
        ))?;
        let policy = http::WINHTTP_OPTION_REDIRECT_POLICY;
        let ok = http::WinHttpSetOption(request.0, policy, (&raw const never).cast(), size_of_val(&never) as u32) != 0
            && http::WinHttpSendRequest(request.0, null, 0, std::ptr::null(), 0, 0, 0) != 0
            && http::WinHttpReceiveResponse(request.0, std::ptr::null_mut()) != 0
            && http::WinHttpQueryHeaders(
                request.0,
                http::WINHTTP_QUERY_LOCATION,
                null,
                location.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
            ) != 0;
        // `size` does not count the terminating NUL.
        ok.then(|| String::from_utf16_lossy(&location[..size as usize / 2]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(v("v0.3.10") > v("0.3.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v("v0.3.4").to_string(), "0.3.4");
        for odd in ["", "v1", "1.2", "1.2.3.4", "1.2.3-beta", "epos-gaming-suite-1.12.2"] {
            assert_eq!(Version::parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn only_this_projects_release_pages_count() {
        let page = v("0.4.0").url();
        assert_eq!(version_in(&page), Some(v("0.4.0")));
        assert_eq!(version_in("https://github.com/login"), None);
        assert_eq!(version_in("https://github.com/hiyufan/eposctl/releases/tag/v1.0.0/../evil"), None);
    }

    #[test]
    fn a_failed_check_keeps_an_update_found_earlier() {
        let mut updates = Updates::default();
        let mut answer = |a| {
            let (tx, rx) = channel();
            tx.send(a).unwrap();
            updates.pending = Some(rx);
            updates.poll();
            updates.found()
        };
        assert_eq!(answer(None), Found::Failed);
        assert_eq!(answer(Some(Version::running())), Found::UpToDate);
        let next = v("999.0.0");
        assert_eq!(answer(Some(next)), Found::Newer(next));
        assert_eq!(answer(None), Found::Newer(next));
    }
}
