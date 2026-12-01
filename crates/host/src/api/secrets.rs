//! `secrets.*`: the OS's keychain (`sepal/secrets`), under
//! `permissions.secrets`. The app's secrets are its own: they are kept
//! under the app's id, which no call can name. Values are strings, up to
//! [`LIMIT`] bytes.
//!
//! macOS: the login keychain, as generic passwords whose service is the
//! app's id. Linux: inside Flatpak the Secret portal, otherwise the Secret
//! Service (GNOME Keyring, KWallet), on the session bus; with neither, an
//! error that says so, never a file in the clear.

use serde_json::{Value, json};

use super::{Api, denied};

/// The longest secret, in bytes.
pub const LIMIT: usize = 64 * 1024;

/// Refused here, before a thread starts: what needs no keychain to know.
pub(super) fn check(api: &Api, action: &str, args: &Value) -> Result<(), String> {
    if !api.permissions.secrets {
        return Err(denied("using the keychain", "secrets"));
    }
    if !matches!(action, "get" | "set" | "delete") {
        return Err(format!("this host has no call named secrets.{action}"));
    }
    if api.app_id.is_none() {
        return Err("the app needs an `id` or a `name` to have secrets".into());
    }
    let key = args["key"]
        .as_str()
        .ok_or_else(|| format!("secrets.{action}: bad arguments: expected {{ key }}"))?;
    if key.is_empty() {
        return Err(format!("secrets.{action}: the key is empty"));
    }
    if action == "set" {
        let value = args["value"]
            .as_str()
            .ok_or("secrets.set: bad arguments: expected { key, value }, a string")?;
        if value.len() > LIMIT {
            return Err(format!(
                "the secret {key} is {} bytes, over the limit of {LIMIT} (64 KB): keep large data in a file",
                value.len()
            ));
        }
    }
    Ok(())
}

/// What the app's secrets are kept under: its id, and in dev `<id>.dev`.
/// On macOS dev's host and the shipped app are different programs to the
/// keychain, each asked before it reads what the other stored: with one
/// name, a write from dev would put the shipped app's own secret behind a
/// prompt.
pub(super) fn service(id: &str, dev: bool) -> String {
    if dev {
        format!("{id}.dev")
    } else {
        id.to_owned()
    }
}

/// `secrets.*`, on a worker thread, kept under `id` (`service`).
pub(super) fn call(id: &str, action: &str, args: &Value) -> Result<String, String> {
    let key = args["key"].as_str().unwrap_or_default();
    let answer = match action {
        "get" => json!(keychain::get(id, key)?),
        "set" => {
            keychain::set(id, key, args["value"].as_str().unwrap_or_default())?;
            Value::Null
        }
        _ => {
            keychain::delete(id, key)?;
            Value::Null
        }
    };
    Ok(answer.to_string())
}

#[cfg(target_os = "macos")]
mod keychain {
    use security_framework::passwords;

    /// `errSecItemNotFound`.
    const NOT_FOUND: i32 = -25300;
    /// `errSecInvalidOwnerEdit`.
    const NOT_THE_OWNER: i32 = -25244;

    fn failed(what: &str, error: security_framework::base::Error) -> String {
        format!("the keychain did not {what}: {error}")
    }

    pub fn get(id: &str, key: &str) -> Result<Option<String>, String> {
        match passwords::get_generic_password(id, key) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| format!("the secret {key} is not text")),
            Err(error) if error.code() == NOT_FOUND => Ok(None),
            Err(error) => Err(failed("give the secret", error)),
        }
    }

    pub fn set(id: &str, key: &str, value: &str) -> Result<(), String> {
        passwords::set_generic_password(id, key, value.as_bytes())
            .map_err(|error| failed("take the secret", error))
    }

    pub fn delete(id: &str, key: &str) -> Result<(), String> {
        match passwords::delete_generic_password(id, key) {
            // An item another build of the app made, an earlier version's:
            // `SecItemDelete` refuses it as not the owner's to change, even
            // for a build with the same signing identity, which may read
            // and replace it. The older call deletes what the app may read.
            Err(error) if error.code() == NOT_THE_OWNER => {
                use security_framework::os::macos::passwords::find_generic_password;
                match find_generic_password(None, id, key) {
                    Ok((_, item)) => {
                        item.delete();
                        Ok(())
                    }
                    Err(error) if error.code() == NOT_FOUND => Ok(()),
                    Err(error) => Err(failed("delete the secret", error)),
                }
            }
            Err(error) if error.code() != NOT_FOUND => Err(failed("delete the secret", error)),
            _ => Ok(()),
        }
    }
}

#[cfg(target_os = "linux")]
mod keychain {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use async_io::block_on;
    use oo7::Keyring;

    /// The keyring, opened by the first call and kept: an app that never
    /// uses secrets has no connection and no thread for one.
    static KEYRING: Mutex<Option<Arc<Keyring>>> = Mutex::new(None);

    fn failed(error: oo7::Error) -> String {
        format!("the keychain failed: {error}")
    }

    fn keyring() -> Result<Arc<Keyring>, String> {
        let mut kept = KEYRING.lock().unwrap();
        if let Some(keyring) = &*kept {
            return Ok(keyring.clone());
        }
        let opened = block_on(async {
            // Inside Flatpak the portal gives a key, and the secrets are a
            // file of the app's own that it encrypts.
            if std::path::Path::new("/.flatpak-info").exists() {
                return Keyring::sandboxed().await.map_err(failed);
            }
            let bus = crate::api::session_bus().await?;
            let keyring = Keyring::host_with_connection(bus).await.map_err(|error| {
                format!(
                    "there is no keychain to keep secrets in: no Secret Service answers on the session bus (GNOME Keyring and KWallet provide one): {error}"
                )
            })?;
            Ok(keyring)
        });
        if opened.is_err() {
            // The bus may be what failed: the next call connects again.
            crate::api::forget_session_bus();
        }
        let keyring = Arc::new(opened?);
        *kept = Some(keyring.clone());
        Ok(keyring)
    }

    /// Whether what the kept keyring talks to has gone: the bus, the
    /// Secret Service (restarted, or replaced by another), or its
    /// collection. Not the user turning a prompt down, nor a full disk.
    fn gone(error: &oo7::Error) -> bool {
        use oo7::dbus::{Error, ServiceError};
        matches!(
            error,
            oo7::Error::DBus(
                Error::ZBus(_)
                    | Error::IO(_)
                    | Error::Deleted
                    | Error::NotFound(_)
                    | Error::Service(
                        ServiceError::ZBus(_)
                            | ServiceError::NoSession(_)
                            | ServiceError::NoSuchObject(_)
                    )
            )
        )
    }

    /// Do `work` with the keyring. When it fails because the service or
    /// the connection has gone, the kept keyring is dropped and the work
    /// done once more on a new one: a restarted Secret Service costs
    /// nothing but that. Still failing, the next call starts afresh too.
    fn with<T>(work: impl AsyncFn(&Keyring) -> Result<T, oo7::Error>) -> Result<T, String> {
        let mut again = true;
        loop {
            let keyring = keyring()?;
            let outcome = block_on(async {
                keyring.unlock().await?;
                work(&keyring).await
            });
            match outcome {
                Ok(value) => return Ok(value),
                Err(error) if gone(&error) => {
                    *KEYRING.lock().unwrap() = None;
                    crate::api::forget_session_bus();
                    if !again {
                        return Err(failed(error));
                    }
                    again = false;
                }
                Err(error) => return Err(failed(error)),
            }
        }
    }

    fn attributes<'a>(id: &'a str, key: &'a str) -> HashMap<&'static str, &'a str> {
        HashMap::from([("app", id), ("key", key)])
    }

    pub fn get(id: &str, key: &str) -> Result<Option<String>, String> {
        let secret = with(async |keyring| {
            let items = keyring.search_items(&attributes(id, key)).await?;
            match items.first() {
                Some(item) => Ok(Some(item.secret().await?.as_bytes().to_vec())),
                None => Ok(None),
            }
        })?;
        secret
            .map(|bytes| {
                String::from_utf8(bytes).map_err(|_| format!("the secret {key} is not text"))
            })
            .transpose()
    }

    pub fn set(id: &str, key: &str, value: &str) -> Result<(), String> {
        with(async |keyring| {
            keyring
                .create_item(
                    &format!("{id}: {key}"),
                    &attributes(id, key),
                    oo7::Secret::text(value),
                    true,
                )
                .await
        })
    }

    pub fn delete(id: &str, key: &str) -> Result<(), String> {
        with(async |keyring| keyring.delete(&attributes(id, key)).await)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod keychain {
    const NONE: &str = "secrets are not there on this system yet";

    pub fn get(_: &str, _: &str) -> Result<Option<String>, String> {
        Err(NONE.into())
    }
    pub fn set(_: &str, _: &str, _: &str) -> Result<(), String> {
        Err(NONE.into())
    }
    pub fn delete(_: &str, _: &str) -> Result<(), String> {
        Err(NONE.into())
    }
}
