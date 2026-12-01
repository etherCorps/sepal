//! `os.*`: the system the app runs on (`sepal/os`). `info()` under
//! `permissions.os`; an environment variable only by name, listed in
//! `permissions.os.env`. The locales are every runtime's, without a key, as
//! `navigator.language` (`navigator_script`).

use serde_json::{Value, json};

use super::{Api, denied};

/// The user's preferred locales, in order, as BCP 47 tags (`en-IN`); never
/// empty, so `navigator.language` and `info().locale` always have one.
///
/// Read once per process: the first read asks the system for the
/// preferences (0.7 ms in a window, a few without AppKit), and every
/// runtime needs them before its first script. A window has it done on the
/// font thread (`window::start_fonts`), off the main thread; anything else
/// reads at its first use. A change of language is seen at the next
/// launch, as apps on macOS do.
pub fn locales() -> Vec<String> {
    static LOCALES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LOCALES
        .get_or_init(|| usable(sys_locale::get_locales()))
        .clone()
}

/// Language tags only. On Linux sys-locale reads `LANG` and the `LC_*`
/// variables, and `C.UTF-8` or `POSIX` come out as `C` and `POSIX`, which
/// name no language; with none of them set it finds nothing. `en-US` then,
/// as a browser with no preference says.
fn usable(locales: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut tags: Vec<String> = locales
        .into_iter()
        .filter(|tag| !tag.is_empty() && tag != "C" && tag != "POSIX")
        .collect();
    if tags.is_empty() {
        tags.push("en-US".to_owned());
    }
    tags
}

/// What `navigator.platform` says in a browser on this system: libraries
/// read it to choose between Cmd and Ctrl. `MacIntel` on Apple silicon too.
fn navigator_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", _) => "MacIntel",
        ("windows", _) => "Win32",
        ("linux", "aarch64") => "Linux aarch64",
        ("linux", _) => "Linux x86_64",
        _ => "",
    }
}

/// The script that hands a new runtime what `navigator` says, before any
/// script of its own (`web.js` makes `navigator` from it).
pub fn navigator_script() -> String {
    format!(
        "__sb_host.locales = {}; __sb_host.platform = {};",
        json!(locales()),
        json!(navigator_platform())
    )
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
        // The names the npm packages and the update feed use.
        "arch": crate::updater::arch(),
        "name": name,
        "version": version,
        "locale": locales[0],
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

#[cfg(test)]
mod tests {
    use super::usable;

    #[test]
    fn locales_are_language_tags_and_never_none() {
        let tags = |list: &[&str]| usable(list.iter().map(|tag| tag.to_string()));
        assert_eq!(tags(&["C"]), ["en-US"]);
        assert_eq!(tags(&["POSIX"]), ["en-US"]);
        assert_eq!(tags(&[]), ["en-US"]);
        assert_eq!(tags(&["fr-FR", "", "C", "de-DE"]), ["fr-FR", "de-DE"]);
    }
}
