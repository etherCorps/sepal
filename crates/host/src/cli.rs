//! The host's command line: the prebuilt `calyx`'s, and that of any app's
//! own host (`sepal::App::run`), which the CLI calls the same way.
//!
//! `calyx <dist>`                         open the app in a window
//! `calyx --watch <dist>`                 same, and reload on every line read from stdin
//! `calyx --screenshot out.png <dist> [WIDTHxHEIGHT]`
//! `calyx --bundle <dist> [out-dir] [--sign <identity>] [--notarize <profile>]
//!        [--update-key <file>] [--update-notes <text>] [--licenses <file>]`
//!                                        write `<name>.app` (default: next to `<dist>`, in bundle/),
//!                                        and with a key also the signed update for it; the
//!                                        third-party notices go in Contents/SharedSupport
//!                                        (default: the THIRD-PARTY-LICENSES.txt next to calyx;
//!                                        without one, a signed bundle stops)
//! `calyx --compile <dist>`               compile the app's modules to bytecode, next to them
//!                                        (QuickJS only)
//! `calyx --updater-keygen <file>`        make an update signing key; prints the public half
//! `calyx --version`                      the version, the same as the npm package it ships in
//!
//! `<dist>` is the app folder the Vite preset wrote: `index.html`, the
//! modules and stylesheets it loads, other files, and `app.json`. With no
//! arguments at all, the host runs the app it is bundled with
//! (`../Resources` next to the executable, as in a macOS `.app`).
//!
//! Every app folder is loaded with the app's commands, claiming its
//! plugins' permission keys: in a window, from inside a bundle, and for
//! `--bundle` alike. The modes that run the app (a window, `--watch`,
//! `--screenshot`) run the plugins' setups before it and their teardowns
//! after.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, fs};

use crate::app::AppDir;
use crate::bundle::{LICENSES, add_licenses, bundle_dev, bundle_macos, dev_app, find_licenses};
use crate::command::{Commands, Hooks, with_plugins};
use crate::updater;

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn parse_size(size: &str) -> Option<(u32, u32)> {
    let (width, height) = size.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

pub(crate) fn run(
    args: &[String],
    commands: Arc<Commands>,
    hooks: Vec<Hooks>,
) -> Result<(), String> {
    let all = commands.clone();
    const USAGE: &str = "usage: calyx [--dev] [--watch | --screenshot out.png] <dist> [WIDTHxHEIGHT]\n       calyx --bundle <dist> [out-dir] [--sign <identity>] [--notarize <keychain-profile>] [--update-key <file>] [--update-notes <text>] [--licenses <file>]\n       calyx --compile <dist>\n       calyx --updater-keygen <private-key-file>\n       calyx --version";

    // Launched from Finder or the Dock: no arguments, the app is inside the bundle.
    if args.is_empty()
        && let Some(resources) = bundled_resources()
    {
        #[cfg(feature = "window")]
        crate::window::start_fonts();
        // Dev's bundle, started by macOS (a notification's click after dev
        // quit, a double click): it holds no page, and runs the last build
        // where dev left it, as dev, without the reload. Its own page says
        // so when that build is gone.
        let contents = resources.parent().unwrap_or(&resources);
        let built = dev_app(contents).filter(|dist| dist.join("index.html").is_file());
        let mut app = AppDir::load(built.as_deref().unwrap_or(&resources), commands)?;
        match built {
            Some(_) => app.dev = true,
            // Resources -> Contents -> Name.app
            None => app.bundle = contents.parent().map(Path::to_owned),
        }
        let permissions = app.manifest.permissions.clone();
        keep_settings(&app);
        return with_plugins(hooks, &permissions, &all, Box::new(|| window(app, None)));
    }

    if let [flag] = args
        && flag == "--version"
    {
        // scripts/check-versions.js keeps this equal to the npm packages' version.
        println!("calyx {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    if let [flag, rest @ ..] = args
        && flag == "--updater-keygen"
    {
        return keygen(rest.first().ok_or(USAGE)?);
    }

    if let [flag, dist] = args
        && flag == "--compile"
    {
        return compile(Path::new(dist));
    }

    if let [flag, rest @ ..] = args
        && flag == "--bundle"
    {
        return bundle(rest, &commands).and_then(|done| done.ok_or(USAGE.to_owned()));
    }

    let (dev, shot, watch, args) = mode(args);
    #[cfg(feature = "window")]
    if shot.is_none() {
        crate::window::start_fonts();
    }
    let (mut app, rest) = load(args, &commands)?.ok_or(USAGE)?;
    app.dev = dev;
    let permissions = app.manifest.permissions.clone();
    #[cfg(unix)]
    if watch {
        for warning in crate::api::process::warnings(&permissions.process) {
            eprintln!("[host] warning: {warning}");
        }
    }
    keep_settings(&app);

    let body = move || match shot {
        Some(out) => {
            let size = rest.first().and_then(|size| parse_size(size));
            screenshot(out, &app, size.unwrap_or(app.manifest.size()))
        }
        None => {
            let args = args.to_vec();
            // A reload starts the page and the stem again, not the plugins.
            let reload = move || {
                let (mut app, _) = load(&args, &commands)?.ok_or(USAGE.to_owned())?;
                app.dev = true;
                Ok(app)
            };
            window(app, watch.then(|| Box::new(reload) as _))
        }
    };
    with_plugins(hooks, &permissions, &all, Box::new(body))
}

/// How the app in `args` is to be run: for development, to a screenshot,
/// with the reload, and the arguments left. `--dev` comes first and is the
/// `sepal` command's, for everything it runs from a project (`sepal run`,
/// `sepal screenshot`): what the CLI runs from the project is dev's, what
/// ships is the app, on every OS. `--watch` says it too.
fn mode(args: &[String]) -> (bool, Option<&String>, bool, &[String]) {
    let (dev, args) = match args {
        [flag, rest @ ..] if flag == "--dev" => (true, rest),
        _ => (false, args),
    };
    match args {
        [flag, out, rest @ ..] if flag == "--screenshot" => (dev, Some(out), false, rest),
        [flag, rest @ ..] if flag == "--watch" => (true, None, true, rest),
        _ => (dev, None, false, args),
    }
}

#[cfg(test)]
#[test]
fn the_cli_says_what_is_devs() {
    let args = |line: &str| -> Vec<String> { line.split(' ').map(str::to_owned).collect() };
    let dev = |line: &str| mode(&args(line)).0;
    assert!(!dev("dist"), "a bare host is the app");
    assert!(!dev("--screenshot out.png dist"));
    assert!(dev("--dev dist"), "sepal run");
    assert!(dev("--dev --screenshot out.png dist"), "sepal screenshot");
    assert!(dev("--watch dist"), "dev");
    let line = args("--dev --screenshot out.png dist 64x64");
    let (_, shot, watch, rest) = mode(&line);
    assert_eq!((shot.map(String::as_str), watch), (Some("out.png"), false));
    assert_eq!(rest, &line[3..]);
}

/// The app's settings live in its data directory, named by its id. Only
/// a path: nothing is read until the app uses them.
fn keep_settings(app: &AppDir) {
    if let Some(id) = app.manifest.app_id()
        && let Ok(data) = crate::api::named_dir("data", Some(&id))
    {
        app.commands.keep_settings_in(data.join("settings.json"));
    }
}

/// `--compile <dist>`: the app's modules to bytecode, with this binary, so
/// that the bytecode always fits the host that wrote it.
fn compile(dist: &Path) -> Result<(), String> {
    let started = std::time::Instant::now();
    let done = crate::js::compile_folder(dist)?;
    if let Some(note) = done.note {
        println!("calyx: {note}");
        return Ok(());
    }
    for (module, reason) in &done.left {
        eprintln!("{module} stays JavaScript: {reason}");
    }
    let modules = |n: usize| format!("{n} module{}", if n == 1 { "" } else { "s" });
    println!(
        "calyx: compiled {} to bytecode in {:.0} ms",
        modules(done.compiled),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

/// `--bundle <dist> [out-dir] [--sign <identity>] [--notarize <profile>]
/// [--update-key <file>] [--update-notes <text>] [--licenses <file>]`, or
/// `--dev [--sign <identity>]` for dev's throwaway bundle. `None` if
/// `<dist>` is missing.
fn bundle(args: &[String], commands: &Arc<Commands>) -> Result<Option<()>, String> {
    let (mut positional, mut identity, mut profile) = (Vec::new(), None, None);
    let (mut update_key, mut update_notes, mut licenses) = (None, None, None);
    let mut dev = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--sign" => identity = Some(args.next().ok_or("--sign needs a signing identity")?),
            "--dev" => dev = true,
            "--update-key" => {
                update_key = Some(args.next().ok_or("--update-key needs a private key file")?)
            }
            "--update-notes" => {
                update_notes = Some(args.next().ok_or("--update-notes needs the text")?)
            }
            "--notarize" => {
                profile = Some(args.next().ok_or("--notarize needs a keychain profile")?)
            }
            "--licenses" => {
                licenses = Some(Path::new(
                    args.next().ok_or("--licenses needs the file of notices")?,
                ))
            }
            _ => positional.push(arg),
        }
    }
    let Some(dist) = positional.first().map(Path::new) else {
        return Ok(None);
    };
    if dev && profile.is_some() {
        return Err("--dev makes a bundle for this machine: it is not notarised".into());
    }
    if profile.is_some() && identity.is_none() {
        return Err(
            "--notarize needs --sign: Apple only notarises Developer ID signed apps".into(),
        );
    }
    let out = match positional.get(1) {
        Some(out) => PathBuf::from(out),
        None => dist.parent().unwrap_or(Path::new("")).join("bundle"),
    };

    let host = env::current_exe().map_err(|e| format!("cannot find the host binary: {e}"))?;
    // A signed bundle is for others: it does not leave without the notices.
    // Checked before anything is written.
    let notices = find_licenses(&host, licenses);
    if notices.is_none() && identity.is_some() && !dev {
        return Err(format!(
            "no {LICENSES} next to {}, and a signed bundle is for others: the licences of the crates in the binary ask for their notices to travel with it. Pass --licenses <file>",
            host.display()
        ));
    }
    let bundle = match dev {
        true => bundle_dev(dist, &out, &host, commands.clone())?,
        false => bundle_macos(dist, &out, &host, commands.clone())?,
    };
    // Before signing: the signature seals it with the rest.
    if !dev && !add_licenses(&bundle, &host, notices.as_deref())? {
        eprintln!(
            "calyx: no {LICENSES} next to {}, so the bundle ships without the third-party notices; pass --licenses <file>",
            host.display()
        );
    }
    sign(&bundle, identity.map(String::as_str), dev)?;
    if let Some(profile) = profile {
        notarize(&bundle, profile)?;
    }

    // After signing and notarising: the update has to carry the finished app.
    // The key comes from a file, or from the environment for CI secrets.
    let private_key = match update_key {
        Some(file) => Some(read(file)?),
        None => env::var("SEPAL_UPDATER_KEY").ok(),
    };
    if let Some(private_key) = private_key {
        let manifest = AppDir::load(dist, commands.clone())?.manifest;
        let version = manifest.version.as_deref().unwrap_or("0.1.0");
        let pubkey = manifest
            .updater
            .as_ref()
            .map(|config| config.pubkey.as_str());
        let archive = updater::write_update(
            &bundle,
            &out,
            version,
            update_notes.map(String::as_str),
            &private_key,
            pubkey,
        )?;
        // stderr: stdout is the bundle path and nothing else.
        eprintln!("update: {} (+ .sig, latest.json)", archive.display());
    }
    println!("{}", bundle.display());
    Ok(Some(()))
}

/// `--updater-keygen <file>`: write a new private key to `file` and print the
/// public key that goes into the app manifest.
fn keygen(file: &str) -> Result<(), String> {
    use std::io::Write;

    let (private_key, public_key) = updater::generate_keypair()?;
    // Never overwrite: replacing the key would cut every installed app off from updates.
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options
        .open(file)
        .map_err(|e| format!("cannot create {file}: {e}"))?;
    writeln!(out, "{private_key}").map_err(|e| format!("cannot write {file}: {e}"))?;

    eprintln!(
        "Private key written to {file}. Keep it secret and backed up: without it you cannot ship updates.\nPublic key, for `updater.pubkey` in the app manifest:"
    );
    println!("{public_key}");
    Ok(())
}

/// Run a tool and fail with its name if it does. Its output goes to stderr,
/// so stdout stays the bundle path.
#[cfg(target_os = "macos")]
fn tool(command: &mut std::process::Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command
        .stdout(std::process::Stdio::from(std::io::stderr()))
        .status()
        .map_err(|e| format!("cannot run {name}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} failed ({status})"))
    }
}

/// Sign the bundle as a whole. The copied binary only carries the linker's
/// signature, which covers the executable but not the bundle around it, so
/// `codesign --verify` rejects the app until this has run.
///
/// Without an identity the signature is ad-hoc: enough for the Mac that built
/// it. With a "Developer ID Application" identity the app can be notarised
/// and then opens on other Macs; that needs the hardened runtime and a
/// timestamp, which is what the extra flags are.
///
/// Dev's bundle is signed for this Mac only, ad hoc or with the identity
/// given: no hardened runtime, and no timestamp from Apple at every start.
#[cfg(target_os = "macos")]
fn sign(bundle: &Path, identity: Option<&str>, dev: bool) -> Result<(), String> {
    let mut codesign = std::process::Command::new("codesign");
    codesign.arg("--force");
    if identity.is_some() && !dev {
        codesign.args(["--options", "runtime", "--timestamp"]);
    }
    tool(
        codesign
            .args(["--sign", identity.unwrap_or("-")])
            .arg(bundle),
    )
}

/// Send the signed bundle to Apple, wait for the verdict, and staple the
/// ticket to it so it opens offline. `profile` is a keychain profile made with
/// `xcrun notarytool store-credentials`.
#[cfg(target_os = "macos")]
fn notarize(bundle: &Path, profile: &str) -> Result<(), String> {
    use std::process::Command;

    // notarytool takes an archive, not a directory.
    let zip = bundle.with_extension("zip");
    tool(
        Command::new("ditto")
            .args(["-c", "-k", "--keepParent"])
            .args([bundle, &zip]),
    )?;
    let submitted = tool(
        Command::new("xcrun")
            .args(["notarytool", "submit"])
            .arg(&zip)
            .args(["--keychain-profile", profile, "--wait"]),
    );
    let _ = fs::remove_file(&zip);
    submitted?;
    tool(
        Command::new("xcrun")
            .args(["stapler", "staple"])
            .arg(bundle),
    )
}

#[cfg(not(target_os = "macos"))]
fn sign(_bundle: &Path, identity: Option<&str>, _dev: bool) -> Result<(), String> {
    match identity {
        // Nothing to do: an unsigned bundle is all another platform can produce.
        None => Ok(()),
        Some(_) => Err("--sign needs macOS (codesign)".into()),
    }
}

#[cfg(not(target_os = "macos"))]
fn notarize(_bundle: &Path, _profile: &str) -> Result<(), String> {
    Err("--notarize needs macOS (notarytool)".into())
}

/// `Contents/Resources` of the bundle this executable lives in, if it is in one.
fn bundled_resources() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let resources = exe.parent()?.parent()?.join("Resources");
    resources.join("index.html").is_file().then_some(resources)
}

/// Load the app folder named by the first argument and return the rest of
/// them. `None` if there are no arguments.
fn load<'a>(
    args: &'a [String],
    commands: &Arc<Commands>,
) -> Result<Option<(AppDir, &'a [String])>, String> {
    let Some((first, rest)) = args.split_first() else {
        return Ok(None);
    };
    if !Path::new(first).is_dir() {
        return Err(format!(
            "{first} is not an app folder: give the directory the build wrote, with index.html in it"
        ));
    }
    Ok(Some((
        AppDir::load(Path::new(first), commands.clone())?,
        rest,
    )))
}

#[cfg(feature = "window")]
fn window(app: AppDir, reload: Option<crate::window::Reload>) -> Result<(), String> {
    crate::window::run(app, reload)
}

#[cfg(not(feature = "window"))]
fn window(
    _app: AppDir,
    _reload: Option<Box<dyn Fn() -> Result<AppDir, String>>>,
) -> Result<(), String> {
    Err("built without the `window` feature".into())
}

#[cfg(feature = "screenshot")]
fn screenshot(out: &str, app: &AppDir, (width, height): (u32, u32)) -> Result<(), String> {
    use crate::{SvelteDocument, screenshot::render_png};

    let mut doc = SvelteDocument::for_app(app)?;
    let png = render_png(&mut doc, width, height, 1.0);
    fs::write(out, png).map_err(|e| format!("cannot write {out}: {e}"))
}

#[cfg(not(feature = "screenshot"))]
fn screenshot(_: &str, _: &AppDir, _: (u32, u32)) -> Result<(), String> {
    Err("built without the `screenshot` feature".into())
}
