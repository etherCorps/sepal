//! `fetch`: HTTP requests on behalf of the app.
//!
//! The app's own origin, `http://app.localhost/`, is answered from the app
//! folder, as a static web server would: read-only, with no permission
//! needed, and a 404 for a file that is not there or a path that leads out.
//! Everything else goes to the network, to what `permissions.http` allows.
//!
//! A response is handed over in two steps, as in the Fetch API: `fetch`
//! resolves with the status and headers as soon as they arrive, and the body
//! stays here, unread, until JavaScript asks for it: all of it, as text or as
//! bytes (`http.body`), or a chunk at a time as it comes in (`http.read`,
//! for `response.body`), until it is done or cancelled (`http.cancel`).
//!
//! An app with server code (`server: true`) has its origin answered by the
//! stem too: a `GET` or `HEAD` of a file in the app folder is still the
//! file, and everything else goes to the stem (`stem.rs`), as an
//! in-process message in the shape of a request, answered by one in the
//! shape of a response. No socket, no port.

use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use blitz_traits::net::Url;
use serde_json::{Value, json};

use super::{Api, Scope, Work, denied};
use crate::net::{ORIGIN, in_app};
use crate::stem::{Message, Reply, Request, Window};

/// Enough for any API response; a download of this size should not go
/// through JSON and base64 anyway.
const MAX_BODY_BYTES: u64 = 256 * 1024 * 1024;
const MAX_REDIRECTS: usize = 10;
/// Unread bodies kept at once. Old ones are dropped first.
const MAX_HELD_BODIES: usize = 32;
/// The most `http.read` hands over at once.
const CHUNK_BYTES: usize = 64 * 1024;

/// A response body not read yet: from the network as it arrives, or a file
/// from the app folder, already in memory.
pub(super) type Body = Box<dyn Read + Send>;

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    }
}

/// Does one `permissions.http` entry cover this URL? An entry is an origin
/// with an optional path prefix; the host may start with `*.`.
fn pattern_matches(pattern: &str, url: &Url) -> bool {
    let Some((scheme, rest)) = pattern.split_once("://") else {
        return false;
    };
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, "/".to_owned()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => (host, port.parse().ok()),
        _ => (authority, default_port(scheme)),
    };
    let Some(actual) = url.host_str() else {
        return false;
    };
    let host_matches = match host.strip_prefix("*.") {
        // `*.example.com` covers `example.com` and anything under it, and
        // nothing that merely ends in the same letters.
        Some(suffix) => {
            actual.eq_ignore_ascii_case(suffix)
                || actual
                    .to_ascii_lowercase()
                    .ends_with(&format!(".{}", suffix.to_ascii_lowercase()))
        }
        None => actual.eq_ignore_ascii_case(host),
    };
    scheme == url.scheme()
        && host_matches
        && url.port_or_known_default() == port
        && url.path().starts_with(&path)
}

/// Whether the manifest lets the app talk to this URL.
pub fn url_allowed(scope: &Scope, url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    match scope {
        Scope::None => false,
        Scope::All => true,
        Scope::Some(patterns) => patterns.iter().any(|pattern| pattern_matches(pattern, url)),
    }
}

fn check(api: &Api, url: &Url) -> Result<(), String> {
    if url_allowed(&api.permissions.http, url) {
        Ok(())
    } else {
        let origin = url.origin().ascii_serialization();
        Err(denied(&format!("a request to {origin}"), "http"))
    }
}

pub(super) fn call(api: &Api, action: &str, args: &Value) -> Result<String, String> {
    match action {
        "fetch" => fetch(api, args),
        "body" => body(api, args),
        "read" => read(api, args),
        "cancel" => cancel(api, args),
        _ => Err(format!("this host has no call named http.{action}")),
    }
}

/// What a `fetch` asks for: the URL, resolved against the page, and the method.
fn target(args: &Value) -> Result<(Url, String), String> {
    let requested = args["url"].as_str().ok_or("fetch needs a URL")?;
    // Relative to the page the app is on, as in a browser.
    let page = args["base"]
        .as_str()
        .and_then(|base| Url::parse(base).ok())
        .filter(in_app)
        .unwrap_or_else(|| Url::parse(ORIGIN).expect("the app's origin is a URL"));
    let url = page
        .join(requested)
        .map_err(|e| format!("{requested}: {e}"))?;
    let method = args["method"]
        .as_str()
        .unwrap_or("GET")
        .to_ascii_uppercase();
    Ok((url, method))
}

fn request_body(args: &Value) -> Result<Option<Vec<u8>>, String> {
    Ok(match (&args["body"], &args["body_base64"]) {
        (Value::String(text), _) => Some(text.clone().into_bytes()),
        (_, Value::String(encoded)) => Some(
            BASE64
                .decode(encoded)
                .map_err(|_| "the request body is not valid base64")?,
        ),
        _ => None,
    })
}

fn request_headers(args: &Value) -> Vec<(String, String)> {
    args["headers"]
        .as_array()
        .map(|pairs| {
            pairs
                .iter()
                .filter_map(|pair| {
                    Some((pair[0].as_str()?.to_owned(), pair[1].as_str()?.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A `fetch` the stem answers, if this one is: sent to it now, at the end
/// of the turn that made it, rather than from the thread that waits for
/// the answer. The stem then gets the page's requests in the order they
/// were made, and after any storage change made before them.
pub(super) fn to_stem(api: &Arc<Api>, args: &Value) -> Option<Result<Work, String>> {
    let stem = api.stem.get()?;
    let (mut url, method) = match target(args) {
        Ok(target) => target,
        Err(error) => return Some(Err(error)),
    };
    // Never sent, as in a browser.
    url.set_fragment(None);
    let file = matches!(method.as_str(), "GET" | "HEAD")
        && api
            .folder
            .as_ref()
            .is_some_and(|folder| folder.file(&url).is_ok());
    if !in_app(&url) || file {
        return None;
    }
    let body = match request_body(args) {
        Ok(body) => body,
        Err(error) => return Some(Err(error)),
    };
    let mut headers = request_headers(args);
    // As a browser does, the page says where its requests come from: server
    // code checks it (SvelteKit refuses a remote call other than GET without it).
    if !headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("origin"))
    {
        headers.push(("origin".into(), ORIGIN.trim_end_matches('/').into()));
    }
    let id = api.next_request.fetch_add(1, Ordering::Relaxed);
    let (reply, replies) = std::sync::mpsc::channel();
    let request = Request {
        id,
        method,
        url: url.to_string(),
        headers,
        body,
        reply,
    };
    if stem.send(Message::Request(request)).is_err() {
        return Some(Err("the app's server code has stopped".into()));
    }
    let (api, stem) = (api.clone(), stem.clone());
    Some(Ok(Box::new(move || {
        stem_response(&api, &url, id, replies, stem)
    })))
}

/// Wait for the head of the stem's response, and keep its body to be read
/// as it comes.
fn stem_response(
    api: &Api,
    url: &Url,
    id: u64,
    replies: Receiver<Reply>,
    stem: Sender<Message>,
) -> Result<String, String> {
    let stopped = "the app's server code stopped before it answered";
    let (status, headers, window) = match replies.recv().map_err(|_| stopped)? {
        Reply::Head {
            status,
            headers,
            window,
            ..
        } => (status, headers, window),
        Reply::Fail(message) => return Err(message),
        Reply::Data(_) | Reply::End => return Err("the server code answered without a head".into()),
    };
    // Ignored: there is no cookie jar yet. A cookie the server code sets
    // lasts for the request it is set in. Hidden from JavaScript, as in a
    // browser.
    let shown: Vec<[String; 2]> = headers
        .into_iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("set-cookie"))
        .map(|(name, value)| [name, value])
        .collect();
    let body = StemBody {
        replies,
        chunk: Vec::new(),
        at: 0,
        finished: false,
        stem: stem.clone(),
        id,
        window,
    };
    let cancel = Box::new(move || {
        let _ = stem.send(Message::Cancel(id));
    });
    Ok(respond(
        api,
        status,
        url,
        false,
        shown,
        Box::new(body),
        Some(cancel),
    ))
}

/// A body the stem is still sending.
struct StemBody {
    replies: Receiver<Reply>,
    chunk: Vec<u8>,
    at: usize,
    finished: bool,
    stem: Sender<Message>,
    id: u64,
    window: Arc<Window>,
}

impl Read for StemBody {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.at == self.chunk.len() {
            if self.finished {
                return Ok(0);
            }
            match self.replies.recv() {
                Ok(Reply::Data(chunk)) => {
                    // The stem waits for room only past its window; then it is told.
                    if self.window.taken(chunk.len()) {
                        let _ = self.stem.send(Message::Credit(self.id));
                    }
                    self.chunk = chunk;
                    self.at = 0;
                }
                Ok(Reply::End) => self.finished = true,
                Ok(Reply::Head { .. }) => {}
                Ok(Reply::Fail(message)) => {
                    self.finished = true;
                    return Err(std::io::Error::other(message));
                }
                Err(_) => {
                    self.finished = true;
                    return Err(std::io::Error::other(
                        "the app's server code stopped before the response ended",
                    ));
                }
            }
        }
        let count = out.len().min(self.chunk.len() - self.at);
        out[..count].copy_from_slice(&self.chunk[self.at..self.at + count]);
        self.at += count;
        Ok(count)
    }
}

impl Drop for StemBody {
    /// Unread to the end: the stem can stop making it.
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.stem.send(Message::Cancel(self.id));
        }
    }
}

fn fetch(api: &Api, args: &Value) -> Result<String, String> {
    let (mut url, mut method) = target(args)?;
    let requested = args["url"].as_str().unwrap_or_default();
    if in_app(&url) {
        return Ok(app_file(api, &url, &method));
    }
    let mut body = request_body(args)?.unwrap_or_default();
    let headers = request_headers(args);

    // Redirects are followed here, not by the client, so that every hop is
    // checked: an allowed server must not be able to send the app elsewhere.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .build()
        .into();

    let mut hops = 0;
    let response = loop {
        // The app's origin is the app folder, never a server: `app.localhost`
        // is this machine, and a redirect must not reach it through the network.
        if in_app(&url) {
            return Err(format!(
                "{requested}: a redirect to {url}, the app's own origin, was refused"
            ));
        }
        check(api, &url)?;
        let mut request = ureq::http::Request::builder()
            .method(method.as_str())
            .uri(url.as_str());
        for (name, value) in &headers {
            request = request.header(name, value);
        }
        let request = request
            .body(body.clone())
            .map_err(|e| format!("bad request: {e}"))?;
        let response = agent.run(request).map_err(|e| format!("{url}: {e}"))?;

        let status = response.status().as_u16();
        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let (true, Some(location)) = (matches!(status, 301 | 302 | 303 | 307 | 308), location)
        else {
            break response;
        };
        hops += 1;
        if hops > MAX_REDIRECTS {
            return Err(format!("{requested}: too many redirects"));
        }
        url = url
            .join(&location)
            .map_err(|e| format!("bad redirect to {location}: {e}"))?;
        // As browsers do: these turn into a plain GET.
        if matches!(status, 301 | 302 | 303) && method != "HEAD" {
            method = "GET".into();
            body.clear();
        }
    };
    let redirected = hops > 0;

    let status = response.status();
    let header_list: Vec<[String; 2]> = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            Some([name.as_str().to_owned(), value.to_str().ok()?.to_owned()])
        })
        .collect();
    // Read when JavaScript asks for it, not before.
    let body = response
        .into_body()
        .into_with_config()
        .limit(MAX_BODY_BYTES)
        .reader();
    Ok(respond(
        api,
        status.as_u16(),
        &url,
        redirected,
        header_list,
        Box::new(body),
        None,
    ))
}

/// A request to the app's own origin, answered from the app folder.
fn app_file(api: &Api, url: &Url, method: &str) -> String {
    let file = api.folder.as_ref().map(|folder| {
        folder
            .read(url)
            .map(|bytes| (bytes, content_type(url.path())))
    });
    let (status, headers, bytes) = match (method, file) {
        ("GET" | "HEAD", Some(Ok((bytes, kind)))) => {
            let headers = vec![
                ["content-type".to_owned(), kind.to_owned()],
                ["content-length".to_owned(), bytes.len().to_string()],
            ];
            let bytes = if method == "HEAD" { Vec::new() } else { bytes };
            (200, headers, bytes)
        }
        // Missing, or a path that leads out of the folder: as far as the
        // app can tell, the same.
        ("GET" | "HEAD", _) => (404, Vec::new(), Vec::new()),
        _ => (
            405,
            vec![["allow".to_owned(), "GET, HEAD".to_owned()]],
            Vec::new(),
        ),
    };
    respond(
        api,
        status,
        url,
        false,
        headers,
        Box::new(std::io::Cursor::new(bytes)),
        None,
    )
}

/// The type a static server would give a file, by its extension.
fn content_type(path: &str) -> &'static str {
    let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension.to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// What stops a body that is still being made, while a read of it waits:
/// a response from the stem.
type Cancel = Box<dyn FnOnce() + Send>;

/// Keep the body for JavaScript to read and describe the response.
fn respond(
    api: &Api,
    status: u16,
    url: &Url,
    redirected: bool,
    headers: Vec<[String; 2]>,
    body: Body,
    cancel: Option<Cancel>,
) -> String {
    let id = {
        let mut next = api.next_body.lock().unwrap();
        *next += 1;
        *next
    };
    let mut bodies = api.bodies.lock().unwrap();
    if bodies.len() >= MAX_HELD_BODIES
        && let Some(oldest) = bodies.keys().min().copied()
    {
        bodies.remove(&oldest);
        api.cancels.lock().unwrap().remove(&oldest);
    }
    bodies.insert(id, body);
    if let Some(cancel) = cancel {
        api.cancels.lock().unwrap().insert(id, cancel);
    }

    let reason = ureq::http::StatusCode::from_u16(status)
        .ok()
        .and_then(|status| status.canonical_reason());
    json!({
        "id": id,
        "status": status,
        "status_text": reason.unwrap_or(""),
        "url": url.as_str(),
        "redirected": redirected,
        "headers": headers,
    })
    .to_string()
}

/// The body with this id, taken out while it is read: the lock is not held
/// while a read waits on the network.
fn take_body(api: &Api, args: &Value) -> Result<(u64, Body), String> {
    let id = args["id"].as_u64().ok_or("a response body needs an id")?;
    let body = api
        .bodies
        .lock()
        .unwrap()
        .remove(&id)
        .ok_or("the response body was already read, or is no longer kept")?;
    Ok((id, body))
}

/// Hand over what is left of a response body, once, as text or as base64.
fn body(api: &Api, args: &Value) -> Result<String, String> {
    let (id, mut body) = take_body(api, args)?;
    let mut bytes = Vec::new();
    let read = body.read_to_end(&mut bytes);
    api.cancels.lock().unwrap().remove(&id);
    read.map_err(|e| format!("cannot read the response: {e}"))?;
    let value = match args["as"].as_str() {
        Some("base64") => BASE64.encode(bytes),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    };
    Ok(Value::String(value).to_string())
}

/// The next chunk of a response body, as it arrives: `{ chunk, done }`, the
/// chunk in base64. The body is dropped once it is done.
fn read(api: &Api, args: &Value) -> Result<String, String> {
    let (id, mut body) = take_body(api, args)?;
    let mut chunk = vec![0; CHUNK_BYTES];
    let read = loop {
        match body.read(&mut chunk) {
            Ok(read) => break read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                api.cancels.lock().unwrap().remove(&id);
                api.cancelled.lock().unwrap().remove(&id);
                return Err(format!("cannot read the response: {error}"));
            }
        }
    };
    chunk.truncate(read);
    let done = read == 0;
    let cancelled = api.cancelled.lock().unwrap().remove(&id);
    if done || cancelled {
        api.cancels.lock().unwrap().remove(&id);
    } else {
        api.bodies.lock().unwrap().insert(id, body);
    }
    Ok(json!({ "chunk": BASE64.encode(chunk), "done": done }).to_string())
}

/// The app stopped reading a body (`ReadableStream.cancel()`). A read that
/// is waiting for the stem ends.
fn cancel(api: &Api, args: &Value) -> Result<String, String> {
    let id = args["id"].as_u64().ok_or("a response body needs an id")?;
    let held = api.bodies.lock().unwrap().remove(&id);
    if held.is_none() {
        // Out with a read that waits: that read lets go of it.
        api.cancelled.lock().unwrap().insert(id);
    }
    drop(held);
    let cancel = api.cancels.lock().unwrap().remove(&id);
    if let Some(cancel) = cancel {
        cancel();
    }
    Ok("null".into())
}
