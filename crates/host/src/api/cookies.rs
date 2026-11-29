//! The cookie jar of the app's own origin, `app.localhost`, as a browser
//! keeps one: what the stem sets with `Set-Cookie` goes back to it with every
//! later request whose path the cookie covers. JavaScript never sees
//! `Set-Cookie`, as on the web.
//!
//! Cookies with an expiry outlive the app, in `cookies.json` in its data
//! directory; the others last until it quits. There is one origin, so
//! `Domain` only has to name it, and `Secure` is kept: `app.localhost` is
//! this machine, which browsers count as secure too.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// As RFC 6265 asks a browser to allow at least, per cookie and per site.
const MAX_COOKIE_BYTES: usize = 4096;
const MAX_COOKIES: usize = 150;

struct Cookie {
    name: String,
    value: String,
    path: String,
    /// Seconds since the Unix epoch. `None` lasts until the app quits.
    expires: Option<u64>,
    http_only: bool,
}

pub(super) struct Jar {
    /// In the order they were first set, which is the order among cookies of
    /// equally long paths in the `Cookie` header.
    cookies: Vec<Cookie>,
    /// Where cookies with an expiry are kept. None: the app has no data directory.
    file: Option<PathBuf>,
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

impl Jar {
    /// The jar, with the cookies kept in `file` that have not expired.
    pub fn open(file: Option<PathBuf>) -> Self {
        let now = now();
        let kept: Vec<Value> = file
            .as_ref()
            .and_then(|file| std::fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let cookies = kept
            .iter()
            .filter_map(|cookie| {
                Some(Cookie {
                    name: cookie["name"].as_str()?.to_owned(),
                    value: cookie["value"].as_str()?.to_owned(),
                    path: cookie["path"].as_str()?.to_owned(),
                    expires: Some(cookie["expires"].as_u64()?),
                    http_only: cookie["http_only"].as_bool().unwrap_or(false),
                })
            })
            .filter(|cookie| cookie.expires.is_some_and(|at| at > now))
            .collect();
        Self { cookies, file }
    }

    /// The `Cookie` header for a request to `path`, if any cookie covers it.
    pub fn header(&mut self, path: &str) -> Option<String> {
        let now = now();
        let before = self.cookies.len();
        self.cookies
            .retain(|cookie| cookie.expires.is_none_or(|at| at > now));
        if self.cookies.len() != before {
            self.save();
        }
        let mut matching: Vec<&Cookie> = self
            .cookies
            .iter()
            .filter(|cookie| path_matches(&cookie.path, path))
            .collect();
        // Longer paths first; among equals, the one set first (a stable sort).
        matching.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
        (!matching.is_empty()).then(|| {
            matching
                .iter()
                .map(|cookie| format!("{}={}", cookie.name, cookie.value))
                .collect::<Vec<_>>()
                .join("; ")
        })
    }

    /// Take in one `Set-Cookie` header of a response to a request for `path`.
    /// One the jar cannot take (another domain, too big) is ignored, as a
    /// browser ignores it.
    pub fn store(&mut self, header: &str, path: &str) {
        let Some(cookie) = parse(header, path, now()) else {
            return;
        };
        let persistent = cookie.expires.is_some();
        let same = self
            .cookies
            .iter()
            .position(|old| old.name == cookie.name && old.path == cookie.path);
        let was_persistent = same.is_some_and(|at| self.cookies[at].expires.is_some());
        let expired = cookie.expires.is_some_and(|at| at <= now());
        match (same, expired) {
            (Some(at), true) => {
                self.cookies.remove(at);
            }
            (None, true) => return,
            // Replaced in place: it keeps its creation order.
            (Some(at), false) => self.cookies[at] = cookie,
            (None, false) => {
                if self.cookies.len() == MAX_COOKIES {
                    self.cookies.remove(0);
                }
                self.cookies.push(cookie);
            }
        }
        if persistent || was_persistent {
            self.save();
        }
    }

    /// Write the cookies that have an expiry. A failure loses them at the
    /// next start, which is not worth stopping the app for.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let kept: Vec<Value> = self
            .cookies
            .iter()
            .filter_map(|cookie| {
                Some(json!({
                    "name": cookie.name,
                    "value": cookie.value,
                    "path": cookie.path,
                    "expires": cookie.expires?,
                    "http_only": cookie.http_only,
                }))
            })
            .collect();
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                // Whole or not at all: a half-written file would lose them all.
                let partial = file.with_extension("json.partial");
                std::fs::write(&partial, Value::Array(kept).to_string())?;
                std::fs::rename(&partial, file)
            });
        if let Err(error) = written {
            eprintln!(
                "[host] cannot keep the app's cookies in {}: {error}",
                file.display()
            );
        }
    }
}

/// RFC 6265 5.1.4: a cookie for `/a` is sent to `/a`, `/a/` and `/a/b`, not `/ab`.
fn path_matches(cookie: &str, request: &str) -> bool {
    request == cookie
        || (request.starts_with(cookie)
            && (cookie.ends_with('/') || request[cookie.len()..].starts_with('/')))
}

/// RFC 6265 5.1.4's default path: the request's, up to its last `/`.
fn default_path(request: &str) -> String {
    match request.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(at) => request[..at].to_owned(),
    }
}

fn parse(header: &str, request_path: &str, now: u64) -> Option<Cookie> {
    let mut parts = header.split(';');
    let (name, value) = parts.next()?.split_once('=')?;
    let (name, value) = (name.trim(), value.trim());
    if name.is_empty() || name.len() + value.len() > MAX_COOKIE_BYTES {
        return None;
    }
    let mut cookie = Cookie {
        name: name.to_owned(),
        value: value.to_owned(),
        path: default_path(request_path),
        expires: None,
        http_only: false,
    };
    let mut max_age = None;
    for attribute in parts {
        let (key, value) = attribute.split_once('=').unwrap_or((attribute, ""));
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "path" if value.starts_with('/') => cookie.path = value.to_owned(),
            "expires" => {
                if let Some(at) = cookie_date(value) {
                    cookie.expires = Some(at);
                }
            }
            "max-age" => {
                if let Ok(seconds) = value.parse::<i64>() {
                    max_age = Some(seconds);
                }
            }
            "httponly" => cookie.http_only = true,
            // One origin: a cookie for any other domain is not this app's.
            "domain" => {
                let domain = value.trim_start_matches('.').to_ascii_lowercase();
                if !domain.is_empty() && domain != "app.localhost" {
                    return None;
                }
            }
            _ => {}
        }
    }
    // Max-Age wins over Expires (RFC 6265 5.3 step 3).
    if let Some(seconds) = max_age {
        cookie.expires = Some(if seconds <= 0 {
            0
        } else {
            now.saturating_add(seconds as u64)
        });
    }
    Some(cookie)
}

/// RFC 6265 5.1.1, the date in `Expires`, in seconds since the Unix epoch:
/// a time, a day, a month and a year, in any order, as browsers read it.
fn cookie_date(text: &str) -> Option<u64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    let tokens = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == ':'))
        .filter(|token| !token.is_empty());
    for token in tokens {
        let digits = token.chars().take_while(char::is_ascii_digit).count();
        if time.is_none() && token.contains(':') {
            let fields: Vec<Option<u64>> = token.split(':').map(|f| f.parse().ok()).collect();
            if let [Some(h), Some(m), Some(s)] = fields[..] {
                time = Some((h, m, s));
                continue;
            }
        }
        if day.is_none() && (1..=2).contains(&digits) && digits == token.len() {
            day = token.parse::<u64>().ok();
            continue;
        }
        if month.is_none()
            && let Some(at) = MONTHS
                .iter()
                .position(|name| token.to_ascii_lowercase().starts_with(name))
        {
            month = Some(at as u64 + 1);
            continue;
        }
        if year.is_none() && (2..=4).contains(&digits) && digits == token.len() {
            year = token.parse::<u64>().ok();
        }
    }
    let (hour, minute, second) = time?;
    let (day, month) = (day?, month?);
    let year = match year? {
        year @ 70..=99 => year + 1900,
        year @ 0..=69 => year + 2000,
        year => year,
    };
    if !(1..=31).contains(&day) || year < 1601 || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // Days from 1970-01-01 to the date (Howard Hinnant's days_from_civil).
    let (y, m) = if month <= 2 {
        (year as i64 - 1, month + 9)
    } else {
        (year as i64, month - 3)
    };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * m as i64 + 2) / 5 + day as i64 - 1;
    let of_era_days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146_097 + of_era_days - 719_468;
    let seconds = days * 86_400 + (hour * 3600 + minute * 60 + second) as i64;
    // Before 1970 is as expired as anything.
    Some(seconds.max(0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_read_as_browsers_read_them() {
        // `Date.prototype.toUTCString()`, what SvelteKit's `cookies.set` writes.
        assert_eq!(
            cookie_date("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(784111777)
        );
        assert_eq!(
            cookie_date("Sunday, 06-Nov-94 08:49:37 GMT"),
            Some(784111777)
        );
        assert_eq!(cookie_date("Sun Nov  6 08:49:37 1994"), Some(784111777));
        assert_eq!(cookie_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(cookie_date("tomorrow"), None);
    }

    #[test]
    fn cookies_go_back_to_the_paths_they_cover() {
        let mut jar = Jar::open(None);
        jar.store("theme=dark; Path=/", "/");
        jar.store("session=abc; Path=/account; HttpOnly", "/account/login");
        jar.store("step=2", "/wizard/step");
        assert_eq!(jar.header("/").as_deref(), Some("theme=dark"));
        // Longer paths first.
        assert_eq!(
            jar.header("/account/settings").as_deref(),
            Some("session=abc; theme=dark")
        );
        assert_eq!(jar.header("/accounts").as_deref(), Some("theme=dark"));
        // Without `Path`, the directory of the request.
        assert_eq!(
            jar.header("/wizard/x").as_deref(),
            Some("step=2; theme=dark")
        );

        // Set again: replaced, in its place. Max-Age=0: gone.
        jar.store("theme=light; Path=/", "/");
        assert_eq!(jar.header("/").as_deref(), Some("theme=light"));
        jar.store("theme=; Path=/; Max-Age=0", "/");
        assert_eq!(jar.header("/"), None);
        // Another domain's is not taken at all.
        jar.store("x=1; Domain=example.com", "/");
        assert_eq!(jar.header("/"), None);
        jar.store("y=1; Domain=app.localhost", "/");
        assert_eq!(jar.header("/").as_deref(), Some("y=1"));
    }

    #[test]
    fn cookies_with_an_expiry_are_kept_for_the_next_start() {
        let dir = std::env::temp_dir().join(format!("sepal-cookies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("cookies.json");
        {
            let mut jar = Jar::open(Some(file.clone()));
            jar.store("kept=1; Path=/; Max-Age=3600", "/");
            jar.store("session=1; Path=/", "/");
            jar.store("old=1; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT", "/");
        }
        let mut jar = Jar::open(Some(file.clone()));
        assert_eq!(jar.header("/").as_deref(), Some("kept=1"));
        // Expired since: dropped, from the file too.
        jar.store("kept=1; Path=/; Max-Age=0", "/");
        let mut jar = Jar::open(Some(file));
        assert_eq!(jar.header("/"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
