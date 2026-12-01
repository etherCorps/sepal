//! `notifications.*`: the system's notifications (`sepal/notifications`),
//! under `permissions.notifications`. A title, a body, and a click on the
//! notification itself.
//!
//! macOS: `UNUserNotificationCenter`, which needs the app to run from a
//! bundle and the user's permission. Linux: inside Flatpak the Notification
//! portal, otherwise `org.freedesktop.Notifications`, on the session bus
//! the host opens at first use.
//!
//! A click is the event `notifications.click`, `{ id, data }`, for the
//! runtime that showed the notification, or for every runtime that listens
//! when that one has gone. When none takes it, it is held ([`Clicks`]) for
//! the first that listens: on macOS a click can be what starts the app,
//! and arrives before any script has run.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};

use super::{Api, denied};
use crate::events::{Emitted, Events, Hub, Sink};

/// How many clicks wait for a first listener: the last ones.
pub const HELD: usize = 16;
/// The most `data` a notification carries, in bytes of JSON.
pub const DATA_LIMIT: usize = 4096;
/// How many notifications the host remembers the runtime and data of.
const SHOWN: usize = 256;

const CLICK: &str = "notifications.click";

/// Where clicks go, for everything an `App` loads.
#[derive(Default)]
pub struct Clicks {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Clicks no runtime took, oldest first.
    held: VecDeque<Value>,
    /// The notifications shown in this run, oldest first.
    shown: VecDeque<Shown>,
}

// Where no system shows notifications (macOS without a window, a plugin's
// build of the host; other platforms) nothing is ever clicked.
#[cfg_attr(
    not(any(target_os = "linux", all(target_os = "macos", feature = "window"))),
    allow(dead_code)
)]
struct Shown {
    id: String,
    by: Weak<Sink>,
    data: Value,
}

impl Clicks {
    /// A notification was shown, by the runtime `by`.
    fn showed(&self, id: &str, by: Weak<Sink>, data: Value) {
        let mut state = self.state.lock().unwrap();
        if state.shown.len() == SHOWN {
            state.shown.pop_front();
        }
        state.shown.push_back(Shown {
            id: id.to_owned(),
            by,
            data,
        });
    }

    /// The notification `id` was clicked. `data` is what the system kept
    /// with it, if it keeps any: otherwise what this run remembers.
    #[cfg_attr(
        not(any(target_os = "linux", all(target_os = "macos", feature = "window"))),
        allow(dead_code)
    )]
    pub(crate) fn clicked(&self, hub: &Arc<Hub>, id: &str, data: Option<Value>) {
        let mut state = self.state.lock().unwrap();
        let shown = state.shown.iter().find(|shown| shown.id == id);
        let by = shown.map(|shown| shown.by.clone());
        let data = data
            .or_else(|| shown.map(|shown| shown.data.clone()))
            .unwrap_or(Value::Null);
        let click = json!({ "id": id, "data": data });
        // To the runtime that showed it; gone (a dev reload, another run
        // of the app), to every runtime that listens; unheard, kept.
        let taken = by.is_some_and(|by| {
            Events::new(hub.clone(), Some(by), None).emit(CLICK, &click) == Emitted::Sent
        }) || Events::new(hub.clone(), None, None).emit(CLICK, &click) == Emitted::Sent;
        if !taken {
            if state.held.len() == HELD {
                state.held.pop_front();
            }
            state.held.push_back(click);
        }
    }

    /// The runtime `to` listens for clicks now: it gets the ones held.
    pub(crate) fn listening(&self, hub: &Arc<Hub>, to: Weak<Sink>) {
        let held = std::mem::take(&mut self.state.lock().unwrap().held);
        let events = Events::new(hub.clone(), Some(to), None);
        for click in held {
            events.emit(CLICK, &click);
        }
    }

    /// The notification is gone from the screen for good.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn closed(&self, id: &str) {
        let mut state = self.state.lock().unwrap();
        state.shown.retain(|shown| shown.id != id);
    }
}

/// An id no other notification of this app has, in this run or an earlier
/// one (the system keeps notifications after the app has quit).
fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    format!("{now:x}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Refused here, before a thread starts: what needs no system to know.
pub(super) fn check(api: &Api, action: &str, args: &Value) -> Result<(), String> {
    if !api.permissions.notifications {
        return Err(denied("showing notifications", "notifications"));
    }
    match action {
        "permission" | "request" => Ok(()),
        "notify" => {
            if !args["title"]
                .as_str()
                .is_some_and(|title| !title.is_empty())
            {
                return Err(
                    "notifications.notify: bad arguments: expected { title, body?, data? }".into(),
                );
            }
            if !(args["body"].is_null() || args["body"].is_string()) {
                return Err("notifications.notify: `body` must be a string".into());
            }
            let data = args["data"].to_string().len();
            if data > DATA_LIMIT {
                return Err(format!(
                    "the notification's data is {data} bytes of JSON, over the limit of {DATA_LIMIT} (4 KB): send what names the thing, and look the rest up"
                ));
            }
            Ok(())
        }
        _ => Err(format!(
            "this host has no call named notifications.{action}"
        )),
    }
}

/// What a `notifications.*` call needs of the app.
pub(super) struct Caller {
    pub clicks: Arc<Clicks>,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub hub: Arc<Hub>,
    /// The runtime that asks: a click on what it shows is its own.
    pub runtime: Weak<Sink>,
    /// The app's name, which the Linux server shows.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub app: String,
}

/// `notifications.*`, on a worker thread.
pub(super) fn call(by: &Caller, action: &str, args: &Value) -> Result<String, String> {
    let answer = match action {
        "permission" => json!(system::permission()?),
        "request" => json!(system::request()?),
        _ => {
            let id = new_id();
            let data = args["data"].clone();
            // Remembered first: a click can come before `show` returns.
            by.clicks.showed(&id, by.runtime.clone(), data.clone());
            let shown = system::show(
                by,
                &id,
                args["title"].as_str().unwrap_or_default(),
                args["body"].as_str().unwrap_or_default(),
                &data,
            );
            if let Err(error) = shown {
                by.clicks.closed(&id);
                return Err(error);
            }
            json!(id)
        }
    };
    Ok(answer.to_string())
}

/// Hear clicks from the moment the app starts, where the system can start
/// the app with one: before the event loop runs. Only for an app with the
/// key; nothing of the system's is loaded otherwise.
pub fn at_launch(clicks: &Arc<Clicks>, hub: &Arc<Hub>) {
    system::at_launch(clicks, hub);
}

#[cfg(all(target_os = "macos", feature = "window"))]
mod system {
    use std::ptr::NonNull;
    use std::sync::mpsc;
    use std::sync::{Arc, OnceLock};

    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, ProtocolObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
    use objc2_foundation::{NSBundle, NSDictionary, NSError, NSObject, NSObjectProtocol, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotification, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationResponse, UNNotificationSettings, UNUserNotificationCenter,
        UNUserNotificationCenterDelegate,
    };
    use serde_json::Value;

    use super::{Caller, Clicks};
    use crate::events::Hub;

    /// Where the delegate sends clicks: the app's, set once.
    static CLICKS: OnceLock<(Arc<Clicks>, Arc<Hub>)> = OnceLock::new();

    /// The key of the app's `data` in a notification's `userInfo`.
    const DATA: &str = "sepal";

    /// The notification centre, which only an app in a bundle has: asked
    /// for from a bare binary, it throws.
    fn center() -> Result<Retained<UNUserNotificationCenter>, String> {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Err(
                "notifications need the app to run from a bundle, which names it to macOS: `sepal run`, dev and `sepal bundle` make one; a bare `calyx <dist>` has none"
                    .into(),
            );
        }
        Ok(UNUserNotificationCenter::currentNotificationCenter())
    }

    fn status(center: &UNUserNotificationCenter) -> Result<&'static str, String> {
        let (said, answer) = mpsc::channel();
        let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the centre hands a valid object for the call's time.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let _ = said.send(status);
        });
        center.getNotificationSettingsWithCompletionHandler(&block);
        let status = answer
            .recv()
            .map_err(|_| "macOS did not say whether notifications are allowed".to_owned())?;
        Ok(if status == UNAuthorizationStatus::NotDetermined {
            "default"
        } else if status == UNAuthorizationStatus::Denied {
            "denied"
        } else {
            "granted"
        })
    }

    pub fn permission() -> Result<&'static str, String> {
        let center = center()?;
        status(&center)
    }

    /// Ask the user, where they have not answered yet. Waits for the answer.
    pub fn request() -> Result<&'static str, String> {
        let center = center()?;
        let (said, answer) = mpsc::channel();
        let block = RcBlock::new(move |_granted: Bool, error: *mut NSError| {
            // SAFETY: null, or an error valid for the call's time.
            let error =
                unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
            let _ = said.send(error);
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &block,
        );
        let refused = answer.recv().ok().flatten();
        match (status(&center)?, refused) {
            // Not asked, and not for the user's saying no: macOS would not
            // ask for this app at all.
            ("default", Some(error)) => Err(format!(
                "macOS did not ask the user about this app's notifications: {error}"
            )),
            (status, _) => Ok(status),
        }
    }

    pub fn show(_: &Caller, id: &str, title: &str, body: &str, data: &Value) -> Result<(), String> {
        let center = center()?;
        // The first notification is where macOS asks; a user who said no
        // is told so, instead of nothing showing.
        match request()? {
            "granted" => {}
            "denied" => {
                return Err(
                    "the user has turned this app's notifications off (System Settings, Notifications)"
                        .into(),
                );
            }
            _ => return Err("the user has not allowed this app's notifications".into()),
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        let info = NSDictionary::from_slices(
            &[&*NSString::from_str(DATA)],
            &[&*NSString::from_str(&data.to_string())],
        );
        // SAFETY: a dictionary of strings, which a property list may hold,
        // seen as the untyped dictionary the setter takes.
        unsafe { content.setUserInfo(&Retained::cast_unchecked::<NSDictionary>(info)) };
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(id),
            &content,
            None,
        );
        let (said, answer) = mpsc::channel();
        let block = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: null, or an error valid for the call's time.
            let error =
                unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
            let _ = said.send(error);
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&block));
        match answer.recv() {
            Ok(None) => Ok(()),
            Ok(Some(error)) => Err(format!("macOS did not show the notification: {error}")),
            Err(_) => Err("macOS did not answer for the notification".into()),
        }
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing rules, and this has no
        // `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "SepalNotifications"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            // Shown while the app is in front too: an app that says "build
            // done" means it, whichever window has the focus.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                done.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &DynBlock<dyn Fn()>,
            ) {
                let request = response.notification().request();
                let id = request.identifier().to_string();
                let info = request.content().userInfo();
                // SAFETY: read as an object, and only used if it is a string.
                let data: Option<Retained<NSObject>> =
                    unsafe { msg_send![&*info, objectForKey: &*NSString::from_str(DATA)] };
                let data = data
                    .and_then(|data| data.downcast::<NSString>().ok())
                    .and_then(|data| serde_json::from_str(&data.to_string()).ok());
                if let Some((clicks, hub)) = CLICKS.get() {
                    clicks.clicked(hub, &id, data);
                }
                done.call(());
            }
        }
    );

    pub fn at_launch(clicks: &Arc<Clicks>, hub: &Arc<Hub>) {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        if CLICKS.set((clicks.clone(), hub.clone())).is_err() {
            return;
        }
        let Ok(center) = center() else { return };
        // SAFETY: a plain `init` of a class with no fields.
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(main), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // The centre holds its delegate weakly; this one is the app's for
        // as long as it runs.
        std::mem::forget(delegate);
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::collections::HashMap;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};

    use async_io::block_on;
    use serde_json::Value;
    use zbus::export::futures_core::Stream;
    use zbus::wire::Variant;

    use super::{Caller, Clicks};
    use crate::events::Hub;

    const SERVER: &str = "org.freedesktop.Notifications";
    const SERVER_PATH: &str = "/org/freedesktop/Notifications";
    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
    const PORTAL_INTERFACE: &str = "org.freedesktop.portal.Notification";

    /// The server's numbers for the notifications shown, and the
    /// connection whose signals are listened to.
    #[derive(Default)]
    struct Shown {
        ids: HashMap<u32, String>,
        listening_on: Option<String>,
    }

    static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

    fn flatpak() -> bool {
        std::path::Path::new("/.flatpak-info").exists()
    }

    /// Neither the server nor the portal asks the user.
    pub fn permission() -> Result<&'static str, String> {
        Ok("granted")
    }

    pub fn request() -> Result<&'static str, String> {
        Ok("granted")
    }

    /// Clicks start nothing here: the server tells the connection that
    /// showed the notification, which is gone with the app.
    pub fn at_launch(_: &Arc<Clicks>, _: &Arc<Hub>) {}

    pub fn show(by: &Caller, id: &str, title: &str, body: &str, _: &Value) -> Result<(), String> {
        let shown = block_on(async {
            let bus = crate::api::session_bus().await?;
            listen(&bus, by).await?;
            if flatpak() {
                let notification: HashMap<&str, Variant<'_>> = HashMap::from([
                    ("title", Variant::from(title)),
                    ("body", Variant::from(body)),
                    ("default-action", Variant::from("click")),
                ]);
                bus.call_method(
                    Some(PORTAL),
                    PORTAL_PATH,
                    Some(PORTAL_INTERFACE),
                    "AddNotification",
                    &(id, notification),
                )
                .await
                .map_err(|error| format!("the Notification portal did not take it: {error}"))?;
                return Ok(());
            }
            let hints: HashMap<&str, Variant<'_>> = HashMap::new();
            let reply = bus
                .call_method(
                    Some(SERVER),
                    SERVER_PATH,
                    Some(SERVER),
                    "Notify",
                    // No number to replace, no icon, the click as the one
                    // action, and the server's own time on screen.
                    &(
                        by.app.as_str(),
                        0u32,
                        "",
                        title,
                        body,
                        ["default", ""].as_slice(),
                        hints,
                        -1i32,
                    ),
                )
                .await
                .map_err(|error| {
                    format!(
                        "there is nothing to show notifications: no notification server answers on the session bus: {error}"
                    )
                })?;
            let number: u32 = reply.body().deserialize().map_err(|error| {
                format!("the notification server's answer is not a number: {error}")
            })?;
            if let Some(shown) = &mut *SHOWN.lock().unwrap() {
                shown.ids.insert(number, id.to_owned());
            }
            Ok(())
        });
        if shown.is_err() {
            // The bus may be what failed: the next call connects again,
            // and listens on the new connection.
            crate::api::forget_session_bus();
        }
        shown
    }

    /// Hear the server's signals on this connection, once for it: on a
    /// thread that waits for them in the bus's socket, which is not polling.
    async fn listen(bus: &zbus::Connection, by: &Caller) -> Result<(), String> {
        let name = bus.unique_name().map(|name| name.to_string());
        {
            let mut shown = SHOWN.lock().unwrap();
            let shown = shown.get_or_insert_with(Shown::default);
            if shown.listening_on == name {
                return Ok(());
            }
            *shown = Shown {
                ids: HashMap::new(),
                listening_on: name,
            };
        }
        let (interface, path) = if flatpak() {
            (PORTAL_INTERFACE, PORTAL_PATH)
        } else {
            (SERVER, SERVER_PATH)
        };
        let rule = format!("type='signal',interface='{interface}',path='{path}'");
        let mut signals = zbus::MessageStream::for_match_rule(rule.as_str(), bus, None)
            .await
            .map_err(|error| format!("cannot hear the notification server: {error}"))?;
        let (clicks, hub) = (by.clicks.clone(), by.hub.clone());
        let started = std::thread::Builder::new()
            .name("sepal-notifications".into())
            .spawn(move || {
                block_on(async {
                    while let Some(Ok(signal)) =
                        std::future::poll_fn(|context| Pin::new(&mut signals).poll_next(context))
                            .await
                    {
                        heard(&clicks, &hub, &signal);
                    }
                });
                // The connection has gone: the next `show` listens again.
                if let Some(shown) = &mut *SHOWN.lock().unwrap() {
                    shown.listening_on = None;
                }
            });
        started
            .map(|_| ())
            .map_err(|error| format!("cannot start a thread for the notification server: {error}"))
    }

    fn heard(clicks: &Clicks, hub: &Arc<Hub>, signal: &zbus::Message) {
        let header = signal.header();
        let member = header.member().map(|member| member.as_str().to_owned());
        let body = signal.body();
        match member.as_deref() {
            Some("ActionInvoked") if flatpak() => {
                // `(id, action, parameter)`: the id is the one given.
                if let Ok((id, _, _)) =
                    body.deserialize::<(String, String, Vec<zbus::wire::OwnedVariant>)>()
                {
                    clicks.clicked(hub, &id, None);
                }
            }
            Some("ActionInvoked") => {
                if let Ok((number, _)) = body.deserialize::<(u32, String)>()
                    && let Some(id) = ours(number)
                {
                    clicks.clicked(hub, &id, None);
                }
            }
            // Dismissed, expired, or closed by its click: its number may
            // be another app's next.
            Some("NotificationClosed") => {
                if let Ok((number, _)) = body.deserialize::<(u32, u32)>() {
                    let id = SHOWN
                        .lock()
                        .unwrap()
                        .as_mut()
                        .and_then(|shown| shown.ids.remove(&number));
                    if let Some(id) = id {
                        clicks.closed(&id);
                    }
                }
            }
            _ => {}
        }
    }

    /// Our id for a number of the server's: the signals are everyone's,
    /// and most numbers are other apps'.
    fn ours(number: u32) -> Option<String> {
        SHOWN
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|shown| shown.ids.get(&number).cloned())
    }
}

#[cfg(not(any(all(target_os = "macos", feature = "window"), target_os = "linux")))]
mod system {
    use std::sync::Arc;

    use serde_json::Value;

    use super::{Caller, Clicks};
    use crate::events::Hub;

    const NONE: &str = "notifications are not there in this build of the host";

    pub fn permission() -> Result<&'static str, String> {
        Err(NONE.into())
    }
    pub fn request() -> Result<&'static str, String> {
        Err(NONE.into())
    }
    pub fn show(_: &Caller, _: &str, _: &str, _: &str, _: &Value) -> Result<(), String> {
        Err(NONE.into())
    }
    pub fn at_launch(_: &Arc<Clicks>, _: &Arc<Hub>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(sink: &Sink) -> Vec<Value> {
        sink.take()
            .iter()
            .map(|event| serde_json::from_str::<Value>(event).unwrap()[1].clone())
            .collect()
    }

    /// A click goes to the runtime that showed the notification; with that
    /// one gone, to whoever listens; with nobody, it waits for the first
    /// who does, the last `HELD` of them.
    #[test]
    fn a_click_finds_a_listener_or_waits_for_one() {
        let hub = Arc::new(Hub::default());
        let clicks = Clicks::default();
        let (page, stem) = (hub.sink(|| {}), hub.sink(|| {}));
        page.listen(CLICK, true);
        stem.listen(CLICK, true);

        clicks.showed("a", Arc::downgrade(&stem), json!({ "issue": 12 }));
        clicks.clicked(&hub, "a", None);
        assert_eq!(
            taken(&stem),
            [json!({ "id": "a", "data": { "issue": 12 } })]
        );
        assert!(taken(&page).is_empty(), "the stem showed it");

        // The stem has gone (a reload): the page hears its notification.
        drop(stem);
        clicks.clicked(&hub, "a", None);
        assert_eq!(
            taken(&page),
            [json!({ "id": "a", "data": { "issue": 12 } })]
        );

        // What the system kept wins over what this run remembers, and a
        // notification of another run has only that.
        clicks.clicked(&hub, "from-before", Some(json!("kept")));
        assert_eq!(
            taken(&page),
            [json!({ "id": "from-before", "data": "kept" })]
        );

        // Nobody listens: held, the oldest dropped past the limit.
        page.listen(CLICK, false);
        for n in 0..HELD + 2 {
            clicks.clicked(&hub, &format!("n{n}"), Some(json!(n)));
        }
        assert!(taken(&page).is_empty());
        let late = hub.sink(|| {});
        late.listen(CLICK, true);
        clicks.listening(&hub, Arc::downgrade(&late));
        let heard = taken(&late);
        assert_eq!(heard.len(), HELD);
        assert_eq!(heard[0], json!({ "id": "n2", "data": 2 }));
        assert_eq!(heard[HELD - 1]["data"], HELD + 1);
        // Given once.
        clicks.listening(&hub, Arc::downgrade(&late));
        assert!(taken(&late).is_empty());
    }

    #[test]
    fn ids_differ() {
        assert_ne!(new_id(), new_id());
    }
}
