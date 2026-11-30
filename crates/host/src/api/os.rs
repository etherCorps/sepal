//! `os.*`: the system the app runs on (`sepal/os`). `info()` under
//! `permissions.os`; an environment variable only by name, listed in
//! `permissions.os.env`. The locales are every runtime's, without a key, as
//! `navigator.language` (`locales_script`).

use serde_json::{Value, json};

use super::{Api, denied};

/// The user's preferred locales, in order, as BCP 47 tags (`en-IN`).
pub fn locales() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// The script that hands a new runtime its locales, before any of its own
/// (`web.js` makes `navigator` from them).
pub fn locales_script() -> String {
    format!("__sb_host.locales = {};", json!(locales()))
}

/// Refused here, before a thread starts: what the key does not allow.
pub(super) fn check(api: &Api, action: &str, args: &Value) -> Result<(), String> {
    match action {
        "info" if !api.permissions.os => Err(denied("reading the system's details", "os")),
        "env" => {
            let name = args["name"]
                .as_str()
                .ok_or("os.env: bad arguments: expected { name }")?;
            if api.permissions.os_env.iter().any(|allowed| allowed == name) {
                Ok(())
            } else {
                Err(denied(
                    &format!("reading the environment variable {name}"),
                    "os.env",
                ))
            }
        }
        "info" => Ok(()),
        _ => Err(format!("this host has no call named os.{action}")),
    }
}

pub(super) fn call(action: &str, args: &Value) -> Result<String, String> {
    let answer = match action {
        "env" => json!(
            args["name"]
                .as_str()
                .and_then(|name| std::env::var(name).ok())
        ),
        _ => info(),
    };
    Ok(answer.to_string())
}

fn info() -> Value {
    let locales = locales();
    let (name, version) = system();
    json!({
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "name": name,
        "version": version,
        "locale": locales.first().map_or("en-US", String::as_str),
        "locales": locales,
        "hostname": hostname(),
        "dark": dark(),
    })
}

/// The system's name and version: `macOS 15.3`, or the Linux distribution's
/// from os-release.
fn system() -> (Option<String>, Option<String>) {
    #[cfg(target_os = "macos")]
    {
        (Some("macOS".to_owned()), sysctl("kern.osproductversion"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let release = std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .unwrap_or_default();
        let field = |key: &str| {
            release.lines().find_map(|line| {
                let value = line.strip_prefix(key)?.strip_prefix('=')?;
                Some(value.trim_matches('"').to_owned())
            })
        };
        (field("NAME"), field("VERSION_ID"))
    }
}

#[cfg(target_os = "macos")]
fn sysctl(name: &str) -> Option<String> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut buffer = [0u8; 64];
    let mut size = buffer.len();
    // SAFETY: the buffer and its size go together; sysctl writes at most `size` bytes.
    let failed = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0;
    if failed {
        return None;
    }
    let text = std::ffi::CStr::from_bytes_until_nul(&buffer[..size]).ok()?;
    Some(text.to_string_lossy().into_owned())
}

fn hostname() -> Option<String> {
    #[cfg(unix)]
    {
        let mut buffer = [0u8; 256];
        // SAFETY: as for sysctl; a name that does not fit is cut, and
        // `from_bytes_until_nul` then finds no end and gives none.
        if unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) } != 0 {
            return None;
        }
        let name = std::ffi::CStr::from_bytes_until_nul(&buffer).ok()?;
        Some(name.to_string_lossy().into_owned())
    }
    #[cfg(not(unix))]
    {
        std::env::var("COMPUTERNAME").ok()
    }
}

/// Whether the user chose a dark appearance. On macOS the global
/// `AppleInterfaceStyle` default, which `Auto` keeps up to date; on Linux it
/// comes with the settings portal, once the D-Bus stack is in (step 6).
fn dark() -> Option<bool> {
    #[cfg(all(target_os = "macos", feature = "window"))]
    {
        use objc2_foundation::{NSString, NSUserDefaults};
        let defaults = NSUserDefaults::standardUserDefaults();
        let style = defaults.stringForKey(&NSString::from_str("AppleInterfaceStyle"));
        Some(style.is_some_and(|style| style.to_string().eq_ignore_ascii_case("dark")))
    }
    #[cfg(not(all(target_os = "macos", feature = "window")))]
    {
        None
    }
}
