//! The desktop APIs, called from JavaScript in `examples/desktop`: fetch,
//! files, and the permission checks in front of everything. Dialogs, opening
//! links and the real clipboard are not triggered here: they would pop up on
//! whoever runs the tests.
//!
//! Build the bundle first: `pnpm run build` in the repository root.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blitz_traits::net::Url;
use sepal::SvelteDocument;
use sepal::api::{Api, Permissions, Scope, named_dir, open_target, url_allowed};
use sepal::app::{AppDir, Manifest};
use sepal::net::AppFolder;
use serde_json::{Value, json};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sepal-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    if cfg!(windows) {
        // With `/`, which Windows takes as well: these paths are written into
        // JavaScript strings, where a `\\` would start an escape.
        return PathBuf::from(dir.to_string_lossy().replace('\\', "/"));
    }
    // Temp directories are behind a symlink on macOS; tests compare real paths.
    dir.canonicalize().unwrap()
}

/// A file that is there, and outside anything a test allows.
const SYSTEM_FILE: &str = if cfg!(windows) {
    "C:/Windows/win.ini"
} else {
    "/etc/hosts"
};

/// The example app with the permissions a test wants.
fn app_with(permissions: Permissions) -> SvelteDocument {
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/desktop/dist"
    ));
    let mut app =
        AppDir::from_dir(dist).expect("run `pnpm run build` in the repository root first");
    app.manifest.permissions = permissions;
    let mut doc = SvelteDocument::for_app(&app).unwrap();
    doc.layout(640, 520);
    doc
}

/// Evaluate an expression in the app and wait for it. Returns the JSON of the
/// value it resolved to, or `ERROR: message` if it rejected.
fn run(doc: &mut SvelteDocument, expression: &str) -> String {
    let script = format!(
        "globalThis.__result = undefined;
         (async () => {{
             try {{ globalThis.__result = JSON.stringify(await ({expression})) ?? 'undefined'; }}
             catch (error) {{ globalThis.__result = 'ERROR: ' + error.message; }}
         }})();
         'started'"
    );
    doc.js().eval_string(&script).unwrap();
    let started = Instant::now();
    loop {
        doc.settle();
        let result = doc
            .js()
            .eval_string("String(globalThis.__result ?? '<pending>')")
            .unwrap();
        if result != "<pending>" {
            return result;
        }
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "{expression} never finished"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A small HTTP server on this machine. Returns its origin.
fn serve(other_origin: Option<String>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    // `/drip` sends the first part of its body and waits for a request to
    // `/release` before the rest: one thread per connection.
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let (other_origin, gate) = (other_origin.clone(), gate.clone());
            std::thread::spawn(move || answer(stream, other_origin, gate));
        }
    });
    origin
}

type Gate = Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>;

fn answer(mut stream: std::net::TcpStream, other_origin: Option<String>, gate: Gate) {
    {
        {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            if reader.read_line(&mut request_line).is_err() {
                return;
            }
            let mut parts = request_line.split(' ');
            let method = parts.next().unwrap_or("").to_owned();
            let path = parts.next().unwrap_or("/").to_owned();

            let (mut length, mut test_header) = (0usize, String::new());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                let (name, value) = line.split_once(':').unwrap_or(("", ""));
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().unwrap_or(0),
                    "x-test" => test_header = value.trim().to_owned(),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);

            let redirect = |to: String| ("302 Found", format!("Location: {to}\r\n"), Vec::new());
            let ok = |body: Vec<u8>| ("200 OK", String::new(), body);
            if path == "/drip" {
                let head = "HTTP/1.1 200 OK\r\nContent-Length: 11\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nfirst";
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.flush();
                let (released, signal) = &*gate;
                let mut released = released.lock().unwrap();
                while !*released {
                    released = signal.wait(released).unwrap();
                }
                let _ = stream.write_all(b" later");
                return;
            }
            if path == "/release" {
                *gate.0.lock().unwrap() = true;
                gate.1.notify_all();
            }
            let (status, extra, body) = match path.as_str() {
                "/hello" => ok(b"hello".to_vec()),
                "/release" => ok(b"released".to_vec()),
                "/json" => ok(br#"{"answer":42}"#.to_vec()),
                "/bytes" => ok(vec![0, 255, 1, 254, 128]),
                "/echo" => ok(format!(
                    "{method} [{}] {}",
                    test_header,
                    String::from_utf8_lossy(&body)
                )
                .into_bytes()),
                "/redirect" => redirect("/hello".into()),
                "/post-redirect" => (
                    "303 See Other",
                    "Location: /echo\r\n".to_owned(),
                    Vec::new(),
                ),
                "/leave" => redirect(format!("{}/hello", other_origin.as_deref().unwrap_or(""))),
                "/loop" => redirect("/loop".into()),
                "/into-app" => redirect("http://app.localhost/app.json".into()),
                _ => ("404 Not Found", String::new(), b"nothing here".to_vec()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nX-Served: yes\r\n{extra}Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    }
}

#[test]
fn permissions_are_read_strictly() {
    let dir = Path::new(".");
    let manifest = Manifest::parse(
        r#"{ "permissions": { "http": ["https://api.example.com"], "fs": true, "dialog": true, "open": false } }"#,
        dir,
    )
    .unwrap();
    let expected = Permissions {
        http: Scope::Some(vec!["https://api.example.com".into()]),
        fs: Scope::All,
        dialog: true,
        ..Default::default()
    };
    assert_eq!(manifest.permissions, expected);

    // `os`: `true` for its details, environment variables by name.
    let os = |block: &str| {
        let permissions = Manifest::parse(block, dir).unwrap().permissions;
        (permissions.os, permissions.os_env)
    };
    assert_eq!(os(r#"{ "permissions": { "os": true } }"#), (true, vec![]));
    assert_eq!(
        os(r#"{ "permissions": { "os": { "env": ["EDITOR"] } } }"#),
        (true, vec!["EDITOR".to_owned()])
    );

    // `process`: names and absolute paths.
    assert_eq!(
        Manifest::parse(
            r#"{ "permissions": { "process": ["git", "/usr/local/bin/ffmpeg"] } }"#,
            dir
        )
        .unwrap()
        .permissions
        .process,
        Scope::Some(vec!["git".into(), "/usr/local/bin/ffmpeg".into()])
    );

    // No block: nothing is allowed.
    assert_eq!(
        Manifest::parse("{}", dir).unwrap().permissions,
        Permissions::default()
    );

    // A typo must not turn into a decision either way.
    for bad in [
        r#"{ "permissions": { "http": "https://api.example.com" } }"#,
        r#"{ "permissions": { "fs": ["data", 7] } }"#,
        r#"{ "permissions": { "dialog": "yes" } }"#,
        r#"{ "permissions": { "os": ["HOME"] } }"#,
        r#"{ "permissions": { "os": { "env": true } } }"#,
        r#"{ "permissions": { "os": { "vars": ["HOME"] } } }"#,
        r#"{ "permissions": { "process": "git" } }"#,
        r#"{ "permissions": { "process": ["./tool"] } }"#,
        r#"{ "permissions": { "process": ["bin/tool"] } }"#,
        r#"{ "permissions": { "process": [""] } }"#,
        r#"{ "permissions": true }"#,
    ] {
        assert!(Manifest::parse(bad, dir).is_err(), "{bad}");
    }
}

#[test]
fn http_scopes() {
    let allowed = |patterns: &[&str], url: &str| {
        let scope = Scope::Some(patterns.iter().map(|p| p.to_string()).collect());
        url_allowed(&scope, &Url::parse(url).unwrap())
    };

    assert!(allowed(
        &["https://api.example.com"],
        "https://api.example.com/v1/users?x=1"
    ));
    assert!(allowed(
        &["https://api.example.com"],
        "https://API.example.com/"
    ));
    // Not: another scheme, port or host, including one that only starts the same.
    assert!(!allowed(
        &["https://api.example.com"],
        "http://api.example.com/"
    ));
    assert!(!allowed(
        &["https://api.example.com"],
        "https://api.example.com:8443/"
    ));
    assert!(!allowed(
        &["https://api.example.com"],
        "https://api.example.com.evil.net/"
    ));
    assert!(!allowed(
        &["https://api.example.com"],
        "https://evil.net/?https://api.example.com"
    ));
    assert!(!allowed(
        &["https://api.example.com"],
        "https://user@evil.net/"
    ));

    // A path prefix narrows it.
    assert!(allowed(
        &["https://example.com/api/"],
        "https://example.com/api/items"
    ));
    assert!(!allowed(
        &["https://example.com/api/"],
        "https://example.com/admin"
    ));

    // A wildcard covers the domain and what is under it, nothing alongside it.
    assert!(allowed(
        &["https://*.example.com"],
        "https://cdn.example.com/a.png"
    ));
    assert!(allowed(&["https://*.example.com"], "https://example.com/"));
    assert!(!allowed(
        &["https://*.example.com"],
        "https://notexample.com/"
    ));

    assert!(allowed(
        &["http://localhost:5173"],
        "http://localhost:5173/api"
    ));
    assert!(!allowed(
        &["http://localhost:5173"],
        "http://localhost:3000/api"
    ));

    let any = |url: &str| url_allowed(&Scope::All, &Url::parse(url).unwrap());
    assert!(any("https://anything.example/") && any("http://anything.example/"));
    assert!(!any("file:///etc/hosts") && !any("ftp://example.com/"));
    assert!(!url_allowed(
        &Scope::None,
        &Url::parse("https://example.com/").unwrap()
    ));
}

#[test]
fn fetch_from_javascript() {
    let elsewhere = serve(None);
    let origin = serve(Some(elsewhere.clone()));
    let mut doc = app_with(Permissions {
        http: Scope::Some(vec![origin.clone()]),
        ..Default::default()
    });

    let text = run(
        &mut doc,
        &format!(
            "fetch('{origin}/hello').then(async (r) => [r.status, r.ok, r.statusText, await r.text(), r.headers.get('X-SERVED'), r.redirected])"
        ),
    );
    assert_eq!(text, r#"[200,true,"OK","hello","yes",false]"#);

    assert_eq!(
        run(
            &mut doc,
            &format!("fetch('{origin}/json').then((r) => r.json())")
        ),
        r#"{"answer":42}"#
    );
    assert_eq!(
        run(
            &mut doc,
            &format!("fetch('{origin}/bytes').then((r) => r.bytes()).then((b) => Array.from(b))")
        ),
        "[0,255,1,254,128]"
    );
    assert_eq!(
        run(
            &mut doc,
            &format!(
                "fetch('{origin}/bytes').then((r) => r.arrayBuffer()).then((b) => b.byteLength)"
            )
        ),
        "5"
    );

    // A failed status is a response, not an exception.
    assert_eq!(
        run(
            &mut doc,
            &format!("fetch('{origin}/nope').then(async (r) => [r.status, r.ok, await r.text()])")
        ),
        r#"[404,false,"nothing here"]"#
    );

    // Method, headers and a body, as text and as bytes.
    let post = format!(
        "fetch('{origin}/echo', {{ method: 'POST', headers: {{ 'X-Test': 'abc' }}, body: 'ping' }}).then((r) => r.text())"
    );
    assert_eq!(run(&mut doc, &post), r#""POST [abc] ping""#);
    let bytes = format!(
        "fetch('{origin}/echo', {{ method: 'PUT', headers: [['x-test', 'b']], body: new Uint8Array([104, 105]) }}).then((r) => r.text())"
    );
    assert_eq!(run(&mut doc, &bytes), r#""PUT [b] hi""#);

    // Redirects are followed; a 303 after a POST becomes a GET without the body.
    assert_eq!(
        run(
            &mut doc,
            &format!(
                "fetch('{origin}/redirect').then(async (r) => [r.redirected, r.url.endsWith('/hello'), await r.text()])"
            )
        ),
        r#"[true,true,"hello"]"#
    );
    let see_other = format!(
        "fetch('{origin}/post-redirect', {{ method: 'POST', body: 'x' }}).then((r) => r.text())"
    );
    assert_eq!(run(&mut doc, &see_other), r#""GET [] ""#);
    assert!(run(&mut doc, &format!("fetch('{origin}/loop')")).contains("too many redirects"));

    // A body can be read once.
    let twice = format!(
        "fetch('{origin}/hello').then(async (r) => {{ await r.text(); return r.text(); }})"
    );
    assert_eq!(
        run(&mut doc, &twice),
        "ERROR: the response body was already read"
    );

    // Not in the list: refused, with the entry to add. So is a redirect that leaves the list.
    let refused = run(&mut doc, &format!("fetch('{elsewhere}/hello')"));
    assert_eq!(
        refused,
        format!(
            "ERROR: a request to {elsewhere} is not allowed: add it to `permissions.http` in sepal.config"
        )
    );
    assert!(run(&mut doc, &format!("fetch('{origin}/leave')")).contains("is not allowed"));
    // `app.localhost` is this machine: no server may send the app there.
    assert!(run(&mut doc, &format!("fetch('{origin}/into-app')")).contains("the app's own origin"),);

    // The app's own files, by path, with no permission for them.
    assert_eq!(
        run(
            &mut doc,
            "fetch('/app.json').then(async (r) => [r.status, r.headers.get('content-type'), (await r.json()).name])"
        ),
        r#"[200,"application/json","Desktop APIs"]"#
    );
    assert_eq!(
        run(
            &mut doc,
            "fetch('/no-such-file.json').then((r) => [r.status, r.ok])"
        ),
        "[404,false]"
    );
    assert!(run(&mut doc, "fetch('file:///etc/hosts')").contains("is not allowed"));
    // As in a browser, that is a path relative to the page: not there.
    assert_eq!(
        run(&mut doc, "fetch('not a url').then((r) => r.status)"),
        "404"
    );
    assert!(run(&mut doc, "fetch('http://[')").starts_with("ERROR:"));

    // Without any http permission nothing goes out at all.
    let mut closed = app_with(Permissions::default());
    assert!(run(&mut closed, &format!("fetch('{origin}/hello')")).contains("permissions.http"));
}

/// The app's own origin is its folder, served as a static web server would:
/// no permission needed, read-only, and a 404 for what is not there or lies
/// outside it, whichever way the path tries to get there.
#[test]
fn same_origin_requests_are_answered_from_the_app_folder() {
    let dir = scratch("same-origin");
    let app_dir = dir.join("app");
    fs::create_dir_all(app_dir.join("_app")).unwrap();
    fs::write(app_dir.join("_app/version.json"), r#"{"version":"1"}"#).unwrap();
    fs::write(app_dir.join("index.html"), "<p>the page</p>").unwrap();
    fs::write(dir.join("secret.txt"), "secret").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("secret.txt"), app_dir.join("link.txt")).unwrap();

    let folder = Arc::new(AppFolder::new(Some(&app_dir)));
    let api = Arc::new(Api::new(Permissions::default(), None).with_folder(folder));
    let call = |name: &str, args: Value| -> Value {
        let work = api.call(name, &args.to_string()).unwrap();
        serde_json::from_str(&work().unwrap()).unwrap()
    };
    let fetch = |url: &str, method: &str, base: Option<&str>| {
        call(
            "http.fetch",
            json!({ "url": url, "method": method, "base": base }),
        )
    };
    let body = |head: &Value| call("http.body", json!({ "id": head["id"] }));

    let head = fetch("/_app/version.json", "GET", None);
    assert_eq!(head["status"], 200);
    assert_eq!(head["url"], "http://app.localhost/_app/version.json");
    assert_eq!(body(&head), r#"{"version":"1"}"#);
    // The same file by its full URL, and relative to the page the app is on.
    assert_eq!(
        fetch("http://app.localhost/_app/version.json", "GET", None)["status"],
        200
    );
    assert_eq!(
        fetch(
            "version.json",
            "GET",
            Some("http://app.localhost/_app/page")
        )["status"],
        200
    );
    // A directory is its index.html.
    assert_eq!(body(&fetch("/", "GET", None)), "<p>the page</p>");
    // HEAD has the headers and no body.
    let head = fetch("/_app/version.json", "HEAD", None);
    assert_eq!(
        (head["status"].clone(), body(&head)),
        (json!(200), json!(""))
    );

    assert_eq!(fetch("/missing.json", "GET", None)["status"], 404);
    // Out of the folder: `..` stops at the origin's root, and a symlink that
    // leads out is as good as missing.
    for path in [
        "/../secret.txt",
        "/_app/../../secret.txt",
        "/%2e%2e/secret.txt",
        "/link.txt",
    ] {
        assert_eq!(fetch(path, "GET", None)["status"], 404, "{path}");
    }
    // Read-only.
    let post = fetch("/_app/version.json", "POST", None);
    assert_eq!(post["status"], 405);
    assert_eq!(post["headers"], json!([["allow", "GET, HEAD"]]));

    // Another origin still needs `permissions.http`.
    let refused = api
        .call(
            "http.fetch",
            &json!({ "url": "https://example.com/" }).to_string(),
        )
        .unwrap()()
    .unwrap_err();
    assert!(refused.contains("`permissions.http`"), "{refused}");
}

#[test]
fn files_from_javascript() {
    let allowed = scratch("fs-allowed");
    let outside = scratch("fs-outside");
    fs::write(outside.join("secret.txt"), "secret").unwrap();
    let mut doc = app_with(Permissions {
        fs: Scope::Some(vec![allowed.to_string_lossy().into_owned()]),
        ..Default::default()
    });
    let path = |name: &str| format!("'{}/{name}'", allowed.display());

    // Text, with parent directories created on the way.
    assert_eq!(
        run(
            &mut doc,
            &format!("__api.fs.writeTextFile({}, 'héllo ✓')", path("notes/a.txt"))
        ),
        "null"
    );
    assert_eq!(
        fs::read_to_string(allowed.join("notes/a.txt")).unwrap(),
        "héllo ✓"
    );
    assert_eq!(
        run(
            &mut doc,
            &format!("__api.fs.readTextFile({})", path("notes/a.txt"))
        ),
        r#""héllo ✓""#
    );

    // Bytes, every value, through base64 both ways.
    let all = format!(
        "__api.fs.writeFile({}, Uint8Array.from({{ length: 256 }}, (_, i) => i))",
        path("all.bin")
    );
    assert_eq!(run(&mut doc, &all), "null");
    assert_eq!(
        fs::read(allowed.join("all.bin")).unwrap(),
        (0..=255).collect::<Vec<u8>>()
    );
    let sum = format!(
        "__api.fs.readFile({}).then((b) => [b.length, b[0], b[255], b.reduce((a, x) => a + x, 0)])",
        path("all.bin")
    );
    assert_eq!(run(&mut doc, &sum), "[256,0,255,32640]");
    for length in [0, 1, 2, 3, 4] {
        let round = format!(
            "__api.fs.writeFile({0}, new Uint8Array({length}).fill(7)).then(() => __api.fs.readFile({0})).then((b) => b.length)",
            path("pad.bin")
        );
        assert_eq!(run(&mut doc, &round), length.to_string());
    }

    assert_eq!(
        run(&mut doc, &format!("__api.fs.exists({})", path("all.bin"))),
        "true"
    );
    assert_eq!(
        run(&mut doc, &format!("__api.fs.exists({})", path("nope"))),
        "false"
    );
    assert_eq!(
        run(&mut doc, &format!("__api.fs.mkdir({})", path("deep/er"))),
        "null"
    );
    assert_eq!(
        run(
            &mut doc,
            &format!("__api.fs.readDir('{}')", allowed.display())
        ),
        r#"[{"isDirectory":false,"name":"all.bin"},{"isDirectory":true,"name":"deep"},{"isDirectory":true,"name":"notes"},{"isDirectory":false,"name":"pad.bin"}]"#
    );

    // A directory with something in it is only removed when asked to.
    assert!(run(&mut doc, &format!("__api.fs.remove({})", path("notes"))).starts_with("ERROR:"));
    assert_eq!(
        run(
            &mut doc,
            &format!("__api.fs.remove({}, {{ recursive: true }})", path("notes"))
        ),
        "null"
    );
    assert_eq!(
        run(&mut doc, &format!("__api.fs.remove({})", path("all.bin"))),
        "null"
    );
    assert!(!allowed.join("notes").exists() && !allowed.join("all.bin").exists());
    assert!(
        run(
            &mut doc,
            &format!("__api.fs.readTextFile({})", path("missing.txt"))
        )
        .starts_with("ERROR:")
    );

    // Outside the allowed directory: by absolute path, by `..`, and through a symlink.
    let secret = format!("'{}/secret.txt'", outside.display());
    let refused = run(&mut doc, &format!("__api.fs.readTextFile({secret})"));
    assert!(
        refused.contains("is not allowed: add it to `permissions.fs`"),
        "{refused}"
    );
    let dotted = format!(
        "'{}/../{}/secret.txt'",
        allowed.display(),
        outside.file_name().unwrap().to_str().unwrap()
    );
    assert!(run(&mut doc, &format!("__api.fs.readTextFile({dotted})")).contains("is not allowed"));
    assert!(
        run(
            &mut doc,
            &format!(
                "__api.fs.writeTextFile('{}/new.txt', 'x')",
                outside.display()
            )
        )
        .contains("is not allowed")
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, allowed.join("way-out")).unwrap();
        assert!(
            run(
                &mut doc,
                &format!("__api.fs.readTextFile({})", path("way-out/secret.txt"))
            )
            .contains("is not allowed")
        );
        assert!(
            run(
                &mut doc,
                &format!("__api.fs.writeTextFile({}, 'x')", path("way-out/new.txt"))
            )
            .contains("is not allowed")
        );
    }
    assert_eq!(
        fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "secret"
    );
    assert!(!outside.join("new.txt").exists());

    // Relative paths need a named directory, and cannot climb out of it.
    assert!(run(&mut doc, "__api.fs.readTextFile('notes.txt')").contains("is relative"));
    assert!(
        run(&mut doc, "__api.fs.readTextFile('../x', { dir: 'data' })")
            .contains("must be a path inside")
    );
    assert!(
        run(&mut doc, "__api.fs.readTextFile('x', { dir: 'nowhere' })")
            .contains("is not a directory name")
    );

    // The data directory is named after the app, and asking where it is needs no permission.
    let data = run(&mut doc, "__api.fs.dir('data')");
    assert!(data.contains("com.example.desktop-apis"), "{data}");
    // ...but using it does, and this app was only given the scratch directory.
    assert!(
        run(
            &mut doc,
            "__api.fs.exists('settings.json', { dir: 'data' })"
        )
        .contains("is not allowed")
    );
}

#[test]
fn named_directories() {
    let data = named_dir("data", Some("com.example.app")).unwrap();
    assert!(data.is_absolute() && data.ends_with("com.example.app"));
    assert!(named_dir("data", None).is_err(), "no id, no data directory");
    for name in ["home", "documents", "downloads", "desktop"] {
        assert!(named_dir(name, None).unwrap().is_absolute(), "{name}");
    }
    assert!(named_dir("../etc", Some("x")).is_err());
}

#[test]
fn what_may_be_opened() {
    let allowed = scratch("open-allowed");
    fs::write(allowed.join("report.pdf"), "").unwrap();
    let api = |open: bool| {
        let permissions = Permissions {
            open,
            fs: Scope::Some(vec![allowed.to_string_lossy().into_owned()]),
            ..Default::default()
        };
        Api::new(permissions, None)
    };
    let open = api(true);

    assert_eq!(
        open_target(&open, "https://svelte.dev/docs").unwrap(),
        "https://svelte.dev/docs"
    );
    assert_eq!(
        open_target(&open, "mailto:someone@example.com").unwrap(),
        "mailto:someone@example.com"
    );
    let file = allowed.join("report.pdf");
    assert_eq!(
        open_target(&open, file.to_str().unwrap()).unwrap(),
        file.to_str().unwrap()
    );

    // Other schemes are how one app makes another do things: refused.
    for target in [
        "file:///etc/hosts",
        "javascript:alert(1)",
        "x-apple.systempreferences:",
        "tel:123",
        "ssh://host",
    ] {
        let error = open_target(&open, target).err().unwrap();
        assert!(error.contains("cannot be opened"), "{target}: {error}");
    }
    // A file outside what the app may read, and something that is neither.
    assert!(
        open_target(&open, SYSTEM_FILE)
            .err()
            .unwrap()
            .contains("permissions.fs")
    );
    assert!(open_target(&open, "report.pdf").is_err());

    assert!(
        open_target(&api(false), "https://svelte.dev")
            .err()
            .unwrap()
            .contains("permissions.open")
    );
}

#[test]
fn everything_is_refused_without_permission() {
    let mut doc = app_with(Permissions::default());
    let read = format!("__api.fs.readTextFile('{SYSTEM_FILE}')");
    for (call, permission) in [
        ("__api.dialog.open()", "dialog"),
        ("__api.dialog.save()", "dialog"),
        ("__api.dialog.confirm('?')", "dialog"),
        ("__api.dialog.message('!')", "dialog"),
        ("__api.clipboard.readText()", "clipboard"),
        ("__api.clipboard.writeText('x')", "clipboard"),
        ("__api.shell.open('https://svelte.dev')", "open"),
        ("__api.window.minimize()", "window"),
        ("__api.window.close()", "window"),
        ("__api.os.info()", "os"),
        ("__api.os.env('HOME')", "os.env"),
        ("__api.settings.get('theme')", "settings"),
        ("__api.settings.set('theme', 'dark')", "settings"),
        #[cfg(unix)]
        ("__api.process.run('sh', ['-c', 'true'])", "process"),
        #[cfg(unix)]
        ("__api.process.which('sh')", "process"),
        ("__api.notifications.permission()", "notifications"),
        ("__api.notifications.requestPermission()", "notifications"),
        (
            "__api.notifications.notify({ title: 'x' })",
            "notifications",
        ),
        ("__api.secrets.getSecret('token')", "secrets"),
        ("__api.secrets.setSecret('token', 'x')", "secrets"),
        ("__api.secrets.deleteSecret('token')", "secrets"),
        (read.as_str(), "fs"),
        ("fetch('https://example.com')", "http"),
    ] {
        let result = run(&mut doc, call);
        assert!(
            result.starts_with("ERROR:") && result.contains(&format!("`permissions.{permission}`")),
            "{call}: {result}"
        );
    }
    // Except the title, which is the app's own, as a page's is on the web.
    let result = run(&mut doc, "__api.window.setTitle('x')");
    assert!(!result.starts_with("ERROR:"), "setTitle: {result}");
}

/// `os.info` under `permissions.os`, an environment variable only by its
/// name in `permissions.os.env`, and the locales for every app.
#[test]
fn the_system_and_the_environment_variables_listed() {
    let mut doc = app_with(Permissions {
        os: true,
        os_env: vec!["HOME".into(), "SEPAL_NEVER_SET".into()],
        ..Default::default()
    });
    let info: Value = serde_json::from_str(&run(&mut doc, "__api.os.info()")).unwrap();
    assert_eq!(info["platform"], std::env::consts::OS);
    assert_eq!(info["arch"], sepal::updater::arch());
    assert!(["arm64", "x64"].contains(&sepal::updater::arch()));
    let locales = sepal::api::locales();
    assert!(!locales.is_empty());
    assert_eq!(info["locales"], json!(locales));
    assert_eq!(info["locale"], info["locales"][0]);
    assert!(
        info["hostname"]
            .as_str()
            .is_some_and(|name| !name.is_empty()),
        "{info}"
    );
    if cfg!(target_os = "macos") {
        assert_eq!(info["name"], "macOS");
        assert!(
            info["version"]
                .as_str()
                .is_some_and(|version| version.split('.').all(|part| part.parse::<u32>().is_ok())),
            "{info}"
        );
        assert!(info["dark"].is_boolean(), "{info}");
    }

    assert_eq!(
        run(&mut doc, "__api.os.env('HOME')"),
        json!(std::env::var("HOME").unwrap()).to_string()
    );
    assert_eq!(run(&mut doc, "__api.os.env('SEPAL_NEVER_SET')"), "null");
    let refused = run(&mut doc, "__api.os.env('PATH')");
    assert!(
        refused.contains("reading the environment variable PATH is not allowed")
            && refused.contains("`permissions.os.env`"),
        "{refused}"
    );

    // The locales and the platform are every app's, as on the web.
    let mut doc = app_with(Permissions::default());
    assert_eq!(
        run(&mut doc, "navigator.languages"),
        json!(locales).to_string()
    );
    assert_eq!(
        run(&mut doc, "navigator.language"),
        info["locale"].to_string()
    );
    assert_eq!(
        run(&mut doc, "navigator.platform"),
        json!(NAVIGATOR_PLATFORM).to_string()
    );
}

/// What a browser's `navigator.platform` says on this system.
const NAVIGATOR_PLATFORM: &str = if cfg!(target_os = "macos") {
    "MacIntel"
} else if cfg!(windows) {
    "Win32"
} else if cfg!(target_arch = "aarch64") {
    "Linux aarch64"
} else {
    "Linux x86_64"
};

/// On Linux the locales come from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and
/// `LANG`. `C` and `POSIX` name no language, and nothing set means `en-US`.
/// Each case runs in a child process (this test binary again), with only
/// those variables: setting them here would race the other tests.
#[cfg(target_os = "linux")]
#[test]
fn linux_locales_from_the_environment() {
    let locales = |vars: &[(&str, &str)]| -> Value {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "locales_of_this_process",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("SEPAL_LOCALES_CHILD", "1");
        for name in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
            child.env_remove(name);
        }
        child.envs(vars.iter().copied());
        let output = child.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout
            .lines()
            // After libtest's own `test locales_of_this_process ... `.
            .find_map(|line| line.split_once("LOCALES=").map(|(_, list)| list))
            .unwrap_or_else(|| panic!("{vars:?}: {stdout}"));
        serde_json::from_str(line).unwrap()
    };
    assert_eq!(locales(&[("LANG", "C.UTF-8")]), json!(["en-US"]));
    assert_eq!(locales(&[("LC_ALL", "POSIX")]), json!(["en-US"]));
    assert_eq!(locales(&[]), json!(["en-US"]));
    assert_eq!(
        locales(&[("LC_ALL", "C"), ("LANG", "de_DE.UTF-8")]),
        json!(["de-DE"])
    );
    assert_eq!(
        locales(&[("LANGUAGE", "fr_FR:C"), ("LANG", "C.UTF-8")]),
        json!(["fr-FR"])
    );
}

/// The child of `linux_locales_from_the_environment`; does nothing in a
/// normal run.
#[test]
fn locales_of_this_process() {
    if std::env::var_os("SEPAL_LOCALES_CHILD").is_some() {
        println!("LOCALES={}", json!(sepal::api::locales()));
    }
}

/// The settings are one JSON file, written whole and atomically on each
/// change, read by Rust as the page reads it, and held to 1 MB.
#[test]
fn the_settings_are_a_file_the_apps_rust_shares() {
    let dir = scratch("settings");
    let file = dir.join("data/settings.json");
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/desktop/dist"
    ));
    // A host of its own each time: everything one `App` loads shares its
    // store, as a dev reload does.
    let open = |file: &Path| {
        let host = sepal::App::new()
            .command(
                "put",
                |call: &sepal::Call, (key, value): (String, Value)| {
                    call.settings().set(&key, &value)
                },
            )
            .command("read", |call: &sepal::Call, key: String| {
                call.settings().get::<Value>(&key)
            });
        let mut app = host.load(dist).unwrap();
        app.manifest.permissions = Permissions {
            settings: true,
            ..Default::default()
        };
        app.commands.keep_settings_in(file.to_owned());
        let mut doc = SvelteDocument::for_app(&app).unwrap();
        doc.layout(640, 520);
        doc
    };
    let mut doc = open(&file);
    let stored = || -> Value { serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap() };

    // Nothing yet, and no file until a change.
    assert_eq!(run(&mut doc, "__api.settings.get('theme')"), "undefined");
    assert!(!file.exists());
    run(&mut doc, "__api.settings.set('theme', 'dark')");
    assert_eq!(stored(), json!({ "theme": "dark" }));
    assert_eq!(
        fs::read_dir(file.parent().unwrap()).unwrap().count(),
        1,
        "no temporary file left"
    );
    assert_eq!(
        run(&mut doc, "__api.native.invoke('read', 'theme')"),
        r#""dark""#
    );
    run(&mut doc, "__api.native.invoke('put', ['size', 14])");
    assert_eq!(run(&mut doc, "__api.settings.get('size')"), "14");
    // A stored null is not a missing setting; undefined removes.
    run(&mut doc, "__api.settings.set('none', null)");
    assert_eq!(run(&mut doc, "__api.settings.get('none')"), "null");
    run(&mut doc, "__api.settings.set('none', undefined)");
    assert_eq!(run(&mut doc, "__api.settings.get('none')"), "undefined");
    assert_eq!(stored(), json!({ "theme": "dark", "size": 14 }));

    // Past 1 MB: refused, and the file is as it was.
    let refused = run(&mut doc, "__api.settings.set('big', 'x'.repeat(1100000))");
    assert!(refused.contains("over the limit of 1048576"), "{refused}");
    assert_eq!(stored(), json!({ "theme": "dark", "size": 14 }));

    // Read from the file by a store that starts afresh.
    let mut again = open(&file);
    assert_eq!(
        run(&mut again, "__api.settings.all()"),
        json!({ "size": 14, "theme": "dark" }).to_string()
    );

    // A file that is not a JSON object is an error, and is left alone.
    let broken = dir.join("broken/settings.json");
    fs::create_dir_all(broken.parent().unwrap()).unwrap();
    fs::write(&broken, "[1]").unwrap();
    let mut doc = open(&broken);
    let error = run(&mut doc, "__api.settings.set('theme', 'dark')");
    assert!(error.contains("is not a JSON object"), "{error}");
    assert_eq!(fs::read_to_string(&broken).unwrap(), "[1]");
}

/// With permission, the window and clipboard calls reach the shell. There is
/// no window in a test, so the shell does nothing; what is checked is that the
/// calls are wired through and answer.
/// What is wrong with a call is said before the keychain is asked: these
/// never reach it (a test must not touch the user's keychain).
#[test]
fn secrets_are_checked_before_the_keychain() {
    let mut doc = app_with(Permissions {
        secrets: true,
        ..Default::default()
    });
    for (call, says) in [
        (
            "__api.secrets.getSecret('')",
            "secrets.get: the key is empty",
        ),
        ("__api.secrets.getSecret(7)", "secrets.get: bad arguments"),
        (
            "__api.secrets.setSecret('token', 7)",
            "secrets.set: bad arguments: expected { key, value }, a string",
        ),
        (
            "__api.secrets.setSecret('token', 'x'.repeat(64 * 1024 + 1))",
            "the secret token is 65537 bytes, over the limit of 65536 (64 KB)",
        ),
    ] {
        let result = run(&mut doc, call);
        assert!(
            result.starts_with("ERROR:") && result.contains(says),
            "{call}: {result}"
        );
    }
}

/// The real keychain, only where one is set up for it: the Linux container
/// (`SEPAL_TEST_KEYCHAIN=1` under `dbus-run-session` with a keyring
/// daemon), or by hand on a Mac. Under an id of its own, removed after.
#[test]
fn secrets_round_trip_in_a_real_keychain() {
    if std::env::var_os("SEPAL_TEST_KEYCHAIN").is_none() {
        return;
    }
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/desktop/dist"
    ));
    let open_as = |id: &str, dev: bool| {
        let mut app = AppDir::from_dir(dist).unwrap();
        app.dev = dev;
        app.manifest.id = Some(id.to_owned());
        app.manifest.permissions = Permissions {
            secrets: true,
            ..Default::default()
        };
        let mut doc = SvelteDocument::for_app(&app).unwrap();
        doc.layout(640, 520);
        doc
    };
    let open = |id: &str| open_as(id, false);
    let id = format!("dev.sepal.test-secrets-{}", std::process::id());
    let mut doc = open(&id);
    assert_eq!(run(&mut doc, "__api.secrets.getSecret('token')"), "null");
    assert_eq!(
        run(&mut doc, "__api.secrets.setSecret('token', 'first')"),
        "null"
    );
    assert_eq!(
        run(&mut doc, "__api.secrets.setSecret('token', 'sécond €')"),
        "null"
    );
    assert_eq!(
        run(&mut doc, "__api.secrets.getSecret('token')"),
        r#""sécond €""#
    );
    assert_eq!(
        run(
            &mut doc,
            "__api.secrets.setSecret('other', 'x'.repeat(64 * 1024))"
        ),
        "null"
    );
    assert_eq!(
        run(
            &mut doc,
            "__api.secrets.getSecret('other').then((value) => value.length)"
        ),
        "65536"
    );
    // Another app's secrets are not this one's, under the same key.
    let mut other = open(&format!("{id}-other"));
    assert_eq!(run(&mut other, "__api.secrets.getSecret('token')"), "null");

    // Nor are dev's the shipped app's: dev keeps its own, under `<id>.dev`.
    let mut dev = open_as(&id, true);
    assert_eq!(run(&mut dev, "__api.secrets.getSecret('token')"), "null");
    assert_eq!(
        run(&mut dev, "__api.secrets.setSecret('token', 'from dev')"),
        "null"
    );
    assert_eq!(
        run(&mut doc, "__api.secrets.getSecret('token')"),
        r#""sécond €""#
    );
    assert_eq!(run(&mut dev, "__api.secrets.deleteSecret('token')"), "null");

    // A Secret Service that was restarted is found again, with what it
    // kept: only where a test may restart one (the Linux container).
    if std::env::var_os("SEPAL_TEST_KEYCHAIN").is_some_and(|how| how == "restart") {
        use std::process::{Command, Stdio};
        let mut daemon = Command::new("gnome-keyring-daemon")
            .args(["--replace", "--unlock", "--components=secrets"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        daemon
            .stdin
            .take()
            .unwrap()
            .write_all(b"container")
            .unwrap();
        daemon.wait().unwrap();
        assert_eq!(
            run(&mut doc, "__api.secrets.getSecret('token')"),
            r#""sécond €""#,
            "after the Secret Service restarted"
        );
    }

    for key in ["token", "other", "never-set"] {
        let call = format!("__api.secrets.deleteSecret('{key}')");
        assert_eq!(run(&mut doc, &call), "null", "{key}");
    }
    assert_eq!(run(&mut doc, "__api.secrets.getSecret('token')"), "null");
}

/// What is wrong with a call is said before the system is asked. No test
/// shows a notification: a valid `notify` is only made where a test server
/// stands in for the desktop's (`notifications_on_a_session_bus`).
#[test]
fn notifications_are_checked_before_the_system() {
    let mut doc = app_with(Permissions {
        notifications: true,
        ..Default::default()
    });
    for (call, says) in [
        (
            "__api.notifications.notify({})",
            "notifications.notify: bad arguments: expected { title, body?, data? }",
        ),
        (
            "__api.notifications.notify({ title: '' })",
            "notifications.notify: bad arguments",
        ),
        (
            "__api.notifications.notify({ title: 'x', body: 5 })",
            "`body` must be a string",
        ),
        (
            "__api.notifications.notify({ title: 'x', data: 'y'.repeat(4096) })",
            "the notification's data is 4098 bytes of JSON, over the limit of 4096 (4 KB)",
        ),
    ] {
        let result = run(&mut doc, call);
        assert!(
            result.starts_with("ERROR:") && result.contains(says),
            "{call}: {result}"
        );
    }
    // A test binary is not an app in a bundle, which macOS needs to know
    // whose notifications these are: said, before anything is asked.
    if cfg!(target_os = "macos") {
        for call in [
            "__api.notifications.permission()",
            "__api.notifications.notify({ title: 'never shown' })",
        ] {
            let result = run(&mut doc, call);
            assert!(
                result.contains("notifications need the app to run from a bundle"),
                "{call}: {result}"
            );
        }
    }
    if cfg!(target_os = "linux") {
        assert_eq!(
            run(&mut doc, "__api.notifications.permission()"),
            r#""granted""#
        );
    }
}

/// The desktop's notification server, stood in for by a test one
/// (`SEPAL_TEST_NOTIFICATIONS=1` in the Linux container, where
/// `dev.sepal.Test.ClickLast` clicks the last notification), or absent
/// (`=none`): what is shown, and where its click goes.
#[cfg(target_os = "linux")]
#[test]
fn notifications_on_a_session_bus() {
    let Some(how) = std::env::var_os("SEPAL_TEST_NOTIFICATIONS") else {
        return;
    };
    let mut doc = app_with(Permissions {
        notifications: true,
        ..Default::default()
    });
    if how == "none" {
        let result = run(
            &mut doc,
            "__api.notifications.notify({ title: 'nobody shows this' })",
        );
        assert!(
            result
                .contains("there is nothing to show notifications: no notification server answers"),
            "{result}"
        );
        return;
    }
    let click_last = || {
        let clicked = std::process::Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "dev.sepal.Test.ClickLast",
            ])
            .output()
            .unwrap();
        assert!(clicked.status.success(), "{clicked:?}");
    };
    let heard = |doc: &mut SvelteDocument, count: usize| -> Value {
        let started = Instant::now();
        loop {
            doc.settle();
            let clicks: Value = serde_json::from_str(
                &doc.js()
                    .eval_string("JSON.stringify(globalThis.clicks)")
                    .unwrap(),
            )
            .unwrap();
            if clicks
                .as_array()
                .is_some_and(|clicks| clicks.len() >= count)
            {
                return clicks;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no click arrived: {clicks}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    };

    // Shown, and its click comes back with the data it was given.
    run(
        &mut doc,
        "(globalThis.clicks = [], globalThis.off = __api.notifications.onClick((click) => clicks.push(click)), 1)",
    );
    let first = run(
        &mut doc,
        "__api.notifications.notify({ title: 'Build done', body: '3 warnings', data: { build: 42 } })",
    );
    let first: String = serde_json::from_str(&first).unwrap();
    click_last();
    assert_eq!(
        heard(&mut doc, 1),
        json!([{ "id": first, "data": { "build": 42 } }])
    );

    // Nobody listens: the click is held, and the next listener's first.
    run(&mut doc, "(off(), 1)");
    doc.wait(0.02);
    let second = run(&mut doc, "__api.notifications.notify({ title: 'Held' })");
    let second: String = serde_json::from_str(&second).unwrap();
    click_last();
    std::thread::sleep(Duration::from_millis(200));
    doc.settle();
    assert_eq!(
        heard(&mut doc, 1).as_array().unwrap().len(),
        1,
        "not heard yet"
    );
    run(
        &mut doc,
        "(globalThis.off = __api.notifications.onClick((click) => clicks.push(click)), 1)",
    );
    assert_eq!(heard(&mut doc, 2)[1], json!({ "id": second, "data": null }));
}

#[test]
fn window_and_clipboard_calls_reach_the_shell() {
    let mut doc = app_with(Permissions {
        window: true,
        clipboard: true,
        ..Default::default()
    });
    for call in [
        "setTitle('Hello')",
        "minimize()",
        "maximize()",
        "unmaximize()",
        "setDecorations(false)",
        "startDragging()",
        "close()",
    ] {
        assert_eq!(
            run(&mut doc, &format!("__api.window.{call}")),
            "null",
            "{call}"
        );
    }
    assert_eq!(run(&mut doc, "__api.window.isMaximized()"), "false");
    // No window, so no clipboard: an error the app can show, not a crash.
    assert!(run(&mut doc, "__api.clipboard.readText()").contains("clipboard is not available"));
}

/// A slow request must not hold up the app: the UI thread keeps turning.
#[test]
fn a_request_does_not_block_the_ui() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let release = Arc::new(std::sync::Barrier::new(2));
    let gate = release.clone();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // Take the request in first: Windows resets a connection that is
        // closed with unread data on it, and the client then sees an error.
        let _ = stream.read(&mut [0; 4096]);
        gate.wait();
        let _ = stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nslow");
    });

    let mut doc = app_with(Permissions {
        http: Scope::All,
        ..Default::default()
    });
    doc.js()
        .eval_string(&format!("globalThis.__slow = 'waiting'; fetch('{origin}/').then((r) => r.text()).then((t) => (globalThis.__slow = t)); ''"))
        .unwrap();

    // The server has not answered. Turns still run, and the app still reacts.
    for _ in 0..3 {
        doc.settle();
    }
    assert_eq!(
        doc.js().eval_string("globalThis.__slow").unwrap(),
        "waiting"
    );
    doc.click(doc.query("#output").unwrap());

    release.wait();
    let started = Instant::now();
    while doc.js().eval_string("globalThis.__slow").unwrap() != "slow" {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
        doc.settle();
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A file read at module top level, while the app starts and there is no
/// window yet, is answered without waiting for one; a window call made in
/// the same breath waits for the window. Headless, "the window exists"
/// is the first poll with a task context, as in `timers_wake_the_event_loop`.
#[test]
fn calls_that_need_no_window_start_before_it_exists() {
    use blitz_dom::Document;
    use std::task::{Context, Waker};

    let data = scratch("early-calls-data");
    fs::write(data.join("early.txt"), "read early").unwrap();
    let app_dir = scratch("early-calls");
    copy_dir(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/desktop/dist"
        )),
        &app_dir,
    );
    // After the app's own module, which sets `__api`: modules run in order.
    let file = data.join("early.txt");
    let page = fs::read_to_string(app_dir.join("index.html")).unwrap().replace(
        "</head>",
        &format!(
            "<script type=\"module\">
                globalThis.early = {{ fs: 'pending', window: 'pending' }};
                __api.fs.readTextFile({file:?}).then((text) => (early.fs = text), (error) => (early.fs = 'ERROR: ' + error.message));
                __api.window.setTitle('early').then(() => (early.window = 'done'), (error) => (early.window = 'ERROR: ' + error.message));
            </script>
            </head>"
        ),
    );
    fs::write(app_dir.join("index.html"), page).unwrap();
    let mut app = AppDir::from_dir(&app_dir).unwrap();
    app.manifest.permissions = Permissions {
        fs: Scope::Some(vec![data.to_string_lossy().into_owned()]),
        ..Default::default()
    };
    let mut doc = SvelteDocument::for_window(&app).unwrap();
    let early = |doc: &SvelteDocument| -> Value {
        serde_json::from_str(&doc.js().eval_string("JSON.stringify(early)").unwrap()).unwrap()
    };

    // Turns, but no poll: the window does not exist.
    let started = Instant::now();
    while early(&doc)["fs"] == "pending" {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the file was not read before the window existed"
        );
        std::thread::sleep(Duration::from_millis(5));
        doc.settle();
    }
    assert_eq!(early(&doc)["fs"], "read early");
    assert_eq!(early(&doc)["window"], "pending", "the window call waits");

    // The window polls the document for the first time: the held call starts.
    doc.poll(Some(Context::from_waker(Waker::noop())));
    let started = Instant::now();
    while early(&doc)["window"] == "pending" {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
        doc.settle();
    }
    assert_eq!(early(&doc)["window"], "done");
}

/// The web platform's classes that `web.js` installs, in the engine itself:
/// streams, `FormData` with a file both ways, the `Response` statics and
/// `clone()`, `AbortController` with `fetch`, and a response body read a
/// chunk at a time while the server is still sending it.
#[test]
fn the_web_platform_classes_run_in_the_engine() {
    let origin = serve(None);
    let mut doc = app_with(Permissions {
        http: Scope::Some(vec![origin.clone()]),
        ..Default::default()
    });
    let globals = run(
        &mut doc,
        "Promise.resolve(['URL', 'URLSearchParams', 'TextEncoder', 'TextDecoder', 'AbortController',
          'AbortSignal', 'fetch', 'Headers', 'Request', 'Response', 'ReadableStream', 'WritableStream',
          'TransformStream', 'Blob', 'File', 'FormData', 'btoa', 'atob'].filter((name) => typeof globalThis[name] !== 'function'))",
    );
    assert_eq!(globals, "[]", "missing globals");

    let classes = run(
        &mut doc,
        "(async () => {
            const stream = new ReadableStream({ start(c) { c.enqueue(new TextEncoder().encode('a ')); c.enqueue(new TextEncoder().encode('stream')); c.close(); } });
            const from_stream = await new Response(stream).text();
            const form = new FormData();
            form.append('name', 'value');
            form.append('file', new File(['contents'], 'a.txt', { type: 'text/plain' }));
            const request = new Request('http://app.localhost/x', { method: 'POST', body: form });
            const back = await new Response(await request.arrayBuffer(), { headers: { 'content-type': request.headers.get('content-type') } }).formData();
            const file = back.get('file');
            const json = await Response.json({ ok: 1 }).json();
            const original = new Response('twice');
            const copy = original.clone();
            const both = [await original.text(), await copy.text()];
            const controller = new AbortController();
            controller.abort();
            const aborted = await fetch('/index.html', { signal: controller.signal }).then(() => 'resolved', (e) => e.name);
            // The engine's own on QuickJS-ng; web.js's on V8.
            const latin1 = String.fromCharCode(...Array.from({ length: 256 }, (_, i) => i));
            const base64 = [btoa('hello'), atob('aGVs bG8='), atob(btoa(latin1)) === latin1, (() => { try { btoa('€'); return 'accepted'; } catch (e) { return e.name; } })()];
            return { from_stream, name: back.get('name'), file: [file.name, file.type, await file.text()], json, both, aborted, base64 };
        })()",
    );
    let classes: Value = serde_json::from_str(&classes).unwrap();
    assert_eq!(classes["from_stream"], "a stream");
    assert_eq!(classes["name"], "value");
    assert_eq!(classes["file"], json!(["a.txt", "text/plain", "contents"]));
    assert_eq!(classes["json"], json!({ "ok": 1 }));
    assert_eq!(classes["both"], json!(["twice", "twice"]));
    assert_eq!(classes["aborted"], "AbortError");
    assert_eq!(
        classes["base64"],
        json!(["aGVsbG8=", "hello", true, "InvalidCharacterError"])
    );

    // `/drip` sends "first" and holds " later" back until `/release` is
    // asked for: a host that read the whole body before `fetch` resolved
    // would never get there.
    let dripped = run(
        &mut doc,
        &format!(
            "(async () => {{
                const response = await fetch('{origin}/drip');
                const reader = response.body.getReader();
                const decoder = new TextDecoder();
                const first = decoder.decode((await reader.read()).value);
                await (await fetch('{origin}/release')).text();
                let rest = '';
                for (;;) {{
                    const {{ done, value }} = await reader.read();
                    if (done) break;
                    rest += decoder.decode(value);
                }}
                return [first, rest];
            }})()"
        ),
    );
    assert_eq!(dripped, r#"["first"," later"]"#);
}
