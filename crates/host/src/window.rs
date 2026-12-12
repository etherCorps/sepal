//! Open a native window for a [`SvelteDocument`].
//!
//! The event loop comes from `blitz-shell` and runs with `ControlFlow::Wait`:
//! the process sleeps in the OS until there is input, a timer fires, or a
//! redraw was requested. Nothing is painted unless something changed.
//!
//! In dev (`--watch`) the host also reads lines from stdin, one per rebuild,
//! and swaps in a freshly loaded document without closing the window.
//!
//! Two more lines are understood on stdin, for driving a real window from a
//! script: `move <x> <y>` and `click <x> <y>`, in logical pixels. They enter
//! through the same function the OS's events do. `hud` shows or hides the
//! performance overlay, as Cmd+Option+P (Ctrl+Alt+P elsewhere) does.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyrender_vello_hybrid::VelloHybridWindowRenderer;
use blitz_dom::FontContext;
use blitz_shell::{
    BlitzApplication, BlitzShellEvent, BlitzShellProxy, WindowConfig, create_default_event_loop,
};
use winit::application::ApplicationHandler;
use winit::application::macos::ApplicationHandlerExtMacOS;
use winit::dpi::LogicalSize;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::icon::RgbaIcon;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{WindowAttributes, WindowId};

use crate::SvelteDocument;
use crate::app::AppDir;
use crate::stem::Stem;

/// `app.quit()`, on its way to the event loop.
struct Quit;

/// How long after the last frame the renderer lets go of the kept frame and the
/// depth buffer (`VelloHybridWindowRenderer::release_if_idle`).
const IDLE_RELEASE: Duration = Duration::from_secs(2);

/// Loads the app again from wherever it came from. Present in dev only.
pub type Reload = Box<dyn Fn() -> Result<AppDir, String>>;

enum Dev {
    Reload,
    Quit,
    /// Move the pointer to a point in logical pixels, and optionally click there.
    Pointer {
        x: f64,
        y: f64,
        click: bool,
    },
    /// Press these keys, each named as `KeyboardEvent.key` names it.
    Keys(Vec<String>),
    /// Show or hide the performance overlay.
    Hud,
}

impl Dev {
    /// What a line on stdin asks for. Anything unrecognised is a reload, which
    /// is what the Vite preset sends.
    fn parse(line: &str) -> Self {
        if line.trim() == "hud" {
            return Dev::Hud;
        }
        // `key Escape`, `key ArrowDown`; `type some text` is a key per character.
        if let Some(name) = line.strip_prefix("key ") {
            return Dev::Keys(vec![name.trim().to_owned()]);
        }
        if let Some(text) = line.strip_prefix("type ") {
            return Dev::Keys(text.chars().map(String::from).collect());
        }
        let mut words = line.split_whitespace();
        let click = match words.next() {
            Some("click") => true,
            Some("move") => false,
            _ => return Dev::Reload,
        };
        match (
            words.next().and_then(|x| x.parse().ok()),
            words.next().and_then(|y| y.parse().ok()),
        ) {
            (Some(x), Some(y)) => Dev::Pointer { x, y, click },
            _ => Dev::Reload,
        }
    }
}

/// The system's fonts, being listed on a thread since launch (`start_fonts`).
static FONTS: Mutex<Option<thread::JoinHandle<FontContext>>> = Mutex::new(None);

/// Start listing the system's fonts, for the window's document, and read
/// the user's locales. On macOS
/// that takes ~30 ms, half of it waiting on the system, and nothing needs
/// it before the page is parsed: on a thread, it runs while the event loop
/// is made. Call it as soon as a window is sure to open.
pub fn start_fonts() {
    let spawned = thread::Builder::new().name("sepal-fonts".into()).spawn(|| {
        // Every runtime's `navigator` needs the locales, and the first
        // read in a process is the slow one: here, not on the main
        // thread when the document is made. This thread is joined
        // before the engine is.
        crate::api::os::locales();
        font_context()
    });
    *FONTS.lock().unwrap() = spawned.ok();
}

/// The fonts `start_fonts` listed, or listed now if it was not called or
/// its thread failed.
fn fonts() -> FontContext {
    let thread = FONTS.lock().unwrap().take();
    thread
        .and_then(|thread| thread.join().ok())
        .unwrap_or_else(font_context)
}

/// What `BaseDocument::new` makes when it is given no fonts (the system's,
/// and Blitz's bullet font), with the one fallback list the first layout
/// waits for already asked for.
fn font_context() -> FontContext {
    use parley::fontique::{Blob, Collection, CollectionOptions, FallbackKey, Script, SourceCache};
    let mut fonts = FontContext {
        source_cache: SourceCache::new_shared(),
        collection: Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        }),
    };
    fonts
        .collection
        .register_fonts(Blob::new(Arc::new(blitz_dom::BULLET_FONT) as _), None);
    // The first text laid out asks the system for a fallback list for Han,
    // whatever the page's script: fontique adds Han to every fallback query
    // (`Query::set_fallbacks`). That one query is ~4 ms on macOS, the only
    // font work of the first layout that takes time; asked for here, it is
    // cached in the collection the document gets.
    let han = FallbackKey::new(Script::from_bytes(*b"Hani"), None);
    let _ = fonts.collection.fallback_families(han).count();
    fonts
}

/// Run an app until its window is closed. With `reload`, also follow stdin:
/// every line reloads the app, end of input quits.
pub fn run(app: AppDir, reload: Option<Reload>) -> Result<(), String> {
    // The renderer draws each glyph once and reuses it (a patch to the vendored
    // anyrender_vello_hybrid). If text ever looks wrong on some GPU, this turns
    // that off and tells us whether the atlas is to blame.
    if std::env::var_os("SEPAL_GLYPH_CACHE").is_some_and(|value| value == "0") {
        anyrender_vello_hybrid::set_glyph_cache(false);
    }
    // The GPU device and the renderer's pipelines, made on a thread while
    // the app starts; the window's surface is made on this one later (a
    // patch to the vendored anyrender_vello_hybrid).
    let mut renderer = VelloHybridWindowRenderer::new();
    renderer.prepare();
    // Before the event loop exists: winit builds the menu bar from this name.
    if let Some(name) = &app.manifest.name {
        set_app_name(name);
    }
    // Made while the fonts are listed (`start_fonts`): mostly waiting on
    // the system too.
    let event_loop = create_default_event_loop();
    // A click on a notification can be what starts the app, and comes
    // while it launches: heard from here on, and held for the page.
    if app.manifest.permissions.notifications {
        crate::api::notifications::at_launch(app.commands.clicks(), app.commands.hub());
    }
    let mut doc = SvelteDocument::for_window_with_fonts(&app, fonts())?;
    if std::env::var_os("SEPAL_HUD").is_some_and(|value| value == "1") {
        doc.set_hud(true);
    }
    let manifest = app.manifest;

    let (dev_sender, dev_events) = mpsc::channel();
    if reload.is_some() {
        let wake = event_loop.create_proxy();
        thread::Builder::new()
            .name("sepal-dev".into())
            .spawn(move || {
                // Blocks in read(), so this costs nothing between rebuilds.
                for line in std::io::stdin().lock().lines() {
                    let Ok(line) = line else { break };
                    if dev_sender
                        .send((Instant::now(), Dev::parse(&line)))
                        .is_err()
                    {
                        break;
                    }
                    wake.wake_up();
                }
                // The dev server is gone; so are we.
                let _ = dev_sender.send((Instant::now(), Dev::Quit));
                wake.wake_up();
            })
            .map_err(|e| e.to_string())?;
    }
    watch_live_resize(event_loop.create_proxy());
    let (proxy, receiver) = BlitzShellProxy::new(event_loop.create_proxy());
    let shell_proxy = proxy.clone();
    let background = manifest.background;
    adopt(&doc, &proxy);
    // Kept past the last window, until `app.quit()`. Otherwise the document
    // has the only handle, and closing the window stops the stem.
    let stem = if background { doc.stem() } else { None };

    let (width, height) = manifest.size();
    let min_size = manifest.min_size();
    // The manifest's, the page's `<title>`, the app's name. Later changes
    // to `<title>` reach the window through Blitz.
    let title = manifest
        .title
        .or_else(|| doc.title())
        .or(manifest.name)
        .unwrap_or_else(|| "Sepal".into());
    let mut attributes = WindowAttributes::default()
        .with_title(title)
        .with_surface_size(LogicalSize::new(width, height));
    if let Some((min_width, min_height)) = min_size {
        attributes = attributes.with_min_surface_size(LogicalSize::new(min_width, min_height));
    }

    let mut dock_icon = None;
    if let Some(icon) = manifest.icon {
        // Title bar and taskbar on Windows and X11. macOS has no per-window icon
        // (see `set_dock_icon`), and Wayland takes it from a .desktop file.
        let rgba = RgbaIcon::new(icon.rgba, icon.width, icon.height).map_err(|e| e.to_string())?;
        attributes = attributes.with_window_icon(Some(rgba.into()));
        dock_icon = Some(icon.png);
    }

    let mut application = BlitzApplication::new(proxy, receiver);
    application.add_window(WindowConfig::with_attributes(
        Box::new(doc),
        renderer,
        attributes,
    ));

    event_loop
        .run_app(Host {
            application,
            dock_icon,
            reload,
            dev_events,
            modifiers: ModifiersState::empty(),
            skipped_frame: None,
            input_since_frame: false,
            redraw_at: None,
            resized: false,
            presented_in_turn: false,
            held_redraw: None,
            trace: std::env::var_os("SEPAL_TRACE").map(|_| Trace {
                started: Instant::now(),
                first_frame: false,
            }),
            proxy: shell_proxy,
            before_first_paint: false,
            background,
            stem,
        })
        .map_err(|e| e.to_string())
}

/// What a document needs from the event loop: `app.quit()`.
fn adopt(doc: &SvelteDocument, proxy: &BlitzShellProxy) {
    let proxy = proxy.clone();
    doc.on_quit(move || proxy.send_event(BlitzShellEvent::embedder_event(Quit)));
}

/// `BlitzApplication`, plus what it has no hook for: work that has to wait
/// until the platform application has launched, and dev reloads. Everything
/// else forwards.
struct Host {
    application: BlitzApplication<VelloHybridWindowRenderer>,
    dock_icon: Option<Vec<u8>>,
    reload: Option<Reload>,
    /// What stdin asked for, and when it arrived.
    dev_events: Receiver<(Instant, Dev)>,
    /// Held down now, for the overlay's shortcut.
    modifiers: ModifiersState,
    /// When the renderer last skipped a frame (nothing on screen changed), whether
    /// input came in since, and a redraw put off until the next 60 Hz frame.
    /// See `defer_redraw`.
    skipped_frame: Option<Instant>,
    input_since_frame: bool,
    redraw_at: Option<(WindowId, Instant)>,
    /// The window has a new size that no frame was drawn at yet.
    resized: bool,
    /// A frame was presented since the event loop last waited, and a redraw
    /// that came after it in the same turn, put off to the next. See
    /// `hold_redraw`.
    presented_in_turn: bool,
    held_redraw: Option<WindowId>,
    /// Set by `SEPAL_TRACE`: report where the UI thread spends its time.
    trace: Option<Trace>,
    /// blitz-shell's events, for the waker of the document's first poll.
    proxy: BlitzShellProxy,
    /// The window exists and blitz-shell has not painted it yet.
    before_first_paint: bool,
    /// `background: true`: the app keeps running with no window, until it quits.
    background: bool,
    /// The stem, kept by the app running in the background.
    stem: Option<Arc<Stem>>,
}

/// Wakes the event loop to poll the window's document: what blitz-shell's
/// own waker does, which it installs only once the renderer is ready.
fn poll_waker(proxy: &BlitzShellProxy, window_id: WindowId) -> std::task::Waker {
    struct Poll(BlitzShellProxy, WindowId);
    impl std::task::Wake for Poll {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0
                .send_event(BlitzShellEvent::Poll { window_id: self.1 });
        }
    }
    std::task::Waker::from(Arc::new(Poll(proxy.clone(), window_id)))
}

/// Timing of the UI thread, written to stderr as `[trace] +<since launch> …`.
/// Input and the first frame are always reported; anything else only when it
/// held the thread for longer than a frame should take.
struct Trace {
    started: Instant,
    first_frame: bool,
}

impl Trace {
    /// A frame at 120 Hz. Work shorter than this cannot be felt.
    const SLOW: std::time::Duration = std::time::Duration::from_millis(8);

    fn note(&self, what: &str) {
        let at = self.started.elapsed().as_secs_f64();
        eprintln!("[trace] +{at:.3}s {what}");
    }

    fn report(&mut self, what: &str, began: Instant, always: bool) {
        let took = began.elapsed();
        if always || took >= Self::SLOW {
            let at = began.duration_since(self.started).as_secs_f64();
            eprintln!(
                "[trace] +{at:.3}s {what} took {:.1}ms",
                took.as_secs_f64() * 1000.0
            );
        }
    }
}

impl Host {
    /// Feed pointer events to the window as if the OS had sent them.
    fn pointer(&mut self, event_loop: &dyn ActiveEventLoop, x: f64, y: f64, click: bool) {
        use winit::event::{ButtonSource, ElementState, MouseButton, PointerSource};

        let Some((&window_id, view)) = self.application.windows.iter().next() else {
            return;
        };
        let scale = view.window.scale_factor();
        let position = winit::dpi::PhysicalPosition::new(x * scale, y * scale);
        let moved = WindowEvent::PointerMoved {
            device_id: None,
            position,
            primary: true,
            source: PointerSource::Mouse,
        };
        self.window_event(event_loop, window_id, moved);
        if click {
            for state in [ElementState::Pressed, ElementState::Released] {
                let button = WindowEvent::PointerButton {
                    device_id: None,
                    state,
                    position,
                    primary: true,
                    button: ButtonSource::Mouse(MouseButton::Left),
                    is_macos_activation_click: false,
                };
                self.window_event(event_loop, window_id, button);
            }
        }
    }

    /// Press keys in the window's document. Unlike pointer events these do
    /// not pass through winit, which has no way to make a key event: they
    /// start where Blitz would hand one to the document.
    fn keys(&mut self, keys: &[String]) {
        let Some(view) = self.application.windows.values_mut().next() else {
            return;
        };
        let began = Instant::now();
        let doc = view.downcast_doc_mut::<SvelteDocument>();
        for key in keys {
            doc.press(key);
        }
        view.request_redraw();
        if let Some(trace) = &mut self.trace {
            trace.report(&format!("keys {keys:?}"), began, true);
        }
    }

    /// Show the performance overlay, or hide it.
    fn toggle_hud(&mut self) {
        let Some(view) = self.application.windows.values_mut().next() else {
            return;
        };
        let doc = view.downcast_doc_mut::<SvelteDocument>();
        doc.set_hud(!doc.hud_shown());
        view.request_redraw();
    }

    /// Cmd+Option+P on macOS, Ctrl+Alt+P elsewhere. By the key's place, not
    /// its letter: Option turns P into π.
    fn is_hud_shortcut(&self, key: &winit::event::KeyEvent) -> bool {
        let command = if cfg!(target_os = "macos") {
            self.modifiers.meta_key()
        } else {
            self.modifiers.control_key()
        };
        command && self.modifiers.alt_key() && key.physical_key == PhysicalKey::Code(KeyCode::KeyP)
    }

    /// Hand a window event to Blitz, timing it when tracing is on.
    fn forward(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(trace) = &mut self.trace else {
            return self.application.window_event(event_loop, window_id, event);
        };
        // The variant's name: "PointerButton", "RedrawRequested", …
        let name: String = format!("{event:?}")
            .chars()
            .take_while(|c| c.is_alphanumeric())
            .collect();
        // Input and repaints are always reported: what matters is that one follows the other.
        let input = matches!(
            event,
            WindowEvent::PointerButton { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::RedrawRequested
        );
        let first_frame = matches!(event, WindowEvent::RedrawRequested) && !trace.first_frame;
        let began = Instant::now();
        self.application.window_event(event_loop, window_id, event);
        let trace = self.trace.as_mut().unwrap();
        if first_frame {
            trace.first_frame = true;
            trace.report("first frame", began, true);
        } else {
            trace.report(&name, began, input);
        }
    }

    /// The renderer skips a frame in which nothing on screen changed, and
    /// presenting nothing does not wait for the display the way presenting a
    /// frame does. Something animating without changing pixels asks for the next
    /// frame right after each one, so it would spin. Such a redraw waits for the
    /// next 60 Hz frame instead, in the OS, not on this thread: input that comes
    /// meanwhile is handled at once, and the redraw it asks for is not put off.
    fn defer_redraw(&mut self, window_id: WindowId) -> bool {
        const FRAME: Duration = Duration::from_micros(16_667);
        let Some(skipped) = self.skipped_frame else {
            return false;
        };
        let due = skipped + FRAME;
        if self.input_since_frame || Instant::now() >= due {
            return false;
        }
        self.redraw_at = Some((window_id, due));
        true
    }

    /// While a window's corner is dragged, frames are presented inside Core
    /// Animation transactions (wgpu-hal change 4), and of two presented into
    /// one transaction the screen shows the first: the second, the newer, is
    /// lost. A frame presented in the next turn of the run loop is shown
    /// (`compare/harness/present_probe.swift`: 40 of 40, against 0 of 50 for
    /// one drawn from `drawRect` in the turn of the resize). So during a live
    /// resize at most one frame is presented per turn, or per step of the
    /// resize when several come in a turn: a redraw that comes after one
    /// waits, and `about_to_wait` asks for it again, which winit delivers
    /// once the loop has gone round. The frame drawn inside a resize never
    /// waits. Not a timer: one wake-up per redraw held.
    fn hold_redraw(&mut self, window_id: WindowId) -> bool {
        if !(LIVE_RESIZE.load(Ordering::Relaxed) && self.presented_in_turn) {
            return false;
        }
        self.held_redraw = Some(window_id);
        true
    }

    /// Where winit sent this redraw from, for the trace: inside the resize
    /// (`viewFrameDidChange`), from AppKit's display pass (`drawRect:`), or
    /// because one was asked for (its observer, before the loop waits).
    fn redraw_origin(&self) -> &'static str {
        if in_draw_rect() {
            "drawRect"
        } else if self.resized && LIVE_RESIZE.load(Ordering::Relaxed) {
            // Only during a live resize does winit draw inside the resize.
            "the resize"
        } else {
            "a request"
        }
    }

    /// A window closed, by the user or the app. The last one quits the app,
    /// unless it runs in the background, with its stem.
    fn close_window(&mut self, event_loop: &dyn ActiveEventLoop, window_id: WindowId) {
        // Dropped before leaving the loop, as blitz-shell does (winit#4135).
        // With it goes the document, and the stem unless it is kept here.
        drop(self.application.windows.remove(&window_id));
        if self.application.windows.is_empty() && self.stem.is_none() {
            event_loop.exit();
        }
    }

    /// `app.quit()`: the window, then the stem, then the loop.
    fn quit(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.application.windows.clear();
        self.stem = None;
        event_loop.exit();
    }

    /// Replace the document with a freshly loaded one. The window, its size and
    /// the viewport scroll position stay; component state starts over.
    fn reload(&mut self) {
        let Some(load) = &self.reload else { return };
        let started = Instant::now();
        let doc = load().and_then(|app| SvelteDocument::for_window(&app));
        match doc {
            Ok(mut doc) => {
                adopt(&doc, &self.proxy);
                if self.background {
                    self.stem = doc.stem();
                }
                if let Some(view) = self.application.windows.values_mut().next() {
                    // The overlay stays up across a reload.
                    if view.downcast_doc_mut::<SvelteDocument>().hud_shown() {
                        doc.set_hud(true);
                    }
                    view.replace_document(Box::new(doc), true);
                    eprintln!("[host] reloaded in {:.0?}", started.elapsed());
                }
            }
            // Keep showing the last build that worked; the next save tries again.
            Err(error) => eprintln!("[host] reload failed, keeping the previous build: {error}"),
        }
    }
}

impl ApplicationHandler for Host {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        // winit calls this for the first time right after launch, once it has made
        // the process a regular (Dock-visible) application. Earlier is too early.
        if let Some(png) = self.dock_icon.take() {
            set_dock_icon(&png);
        }
        self.application.can_create_surfaces(event_loop);
        // blitz-shell polls the document only once the renderer says it is
        // ready (`ResumeReady`), an event that waits behind AppKit's pass to
        // show the window, ~45 ms. The document's first turn, which delivers
        // the answers to calls made at start-up, does not need the renderer:
        // with a waker of its own (the same `Poll` event blitz-shell's sends),
        // the document is polled now. Until `ResumeReady`, the renderer draws
        // nothing, so the first paint is still blitz-shell's, of a page that
        // already has what those answers brought.
        for view in self.application.windows.values_mut() {
            if view.waker.is_none() {
                view.waker = Some(poll_waker(&self.proxy, view.window_id()));
            }
            view.poll();
        }
        self.before_first_paint = true;
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.application.destroy_surfaces(event_loop);
    }

    fn resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.application.resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.application.suspended(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        // One clock for animations, whoever lays the page out: the shell before
        // it paints, or the document when the app measures (`SvelteDocument::settle`).
        for view in self.application.windows.values_mut() {
            view.animation_timer = Some(crate::document::animation_clock());
        }
        match &event {
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            // Hidden or minimised, the window draws no frames, and the app's
            // frame callbacks wait. blitz-shell asks for a frame when it shows.
            WindowEvent::Occluded(occluded) => {
                if let Some(view) = self.application.windows.get_mut(&window_id) {
                    view.downcast_doc_mut::<SvelteDocument>()
                        .set_visible(!occluded);
                    // A frame drawn before the window was first on screen is lost, and the
                    // redraw that follows would find nothing changed and leave it blank.
                    if !occluded {
                        view.renderer.repaint_all();
                    }
                }
            }
            // The host's own shortcut: the app never sees it.
            WindowEvent::KeyboardInput { event: key, .. } if self.is_hud_shortcut(key) => {
                if key.state.is_pressed() && !key.repeat {
                    self.toggle_hud();
                }
                return;
            }
            // blitz-shell quits on the last one; an app in the background does not.
            WindowEvent::CloseRequested => {
                self.close_window(event_loop, window_id);
                return;
            }
            _ => {}
        }
        let event = match self.application.windows.get(&window_id) {
            Some(view) => logical_wheel(event, view.window.scale_factor()),
            None => event,
        };
        if matches!(event, WindowEvent::RedrawRequested) {
            let held = self.hold_redraw(window_id);
            if let Some(trace) = &self.trace {
                let origin = self.redraw_origin();
                let held = if held { ", held for the next turn" } else { "" };
                trace.note(&format!("redraw from {origin}{held}"));
            }
            if held || self.defer_redraw(window_id) {
                return;
            }
            self.redraw_at = None;
            self.held_redraw = None;
            self.input_since_frame = false;
            let began = Instant::now();
            // `requestAnimationFrame` callbacks, before the shell lays out and
            // paints. One they queue asks for the next frame in the poll that
            // follows this one.
            if let Some(view) = self.application.windows.get_mut(&window_id) {
                let doc = view.downcast_doc_mut::<SvelteDocument>();
                doc.begin_frame();
                // One frame per size: an app that measures hears the new size
                // before this frame is painted, not after, so what it changes
                // in answer is in the frame, not in a second one.
                if std::mem::take(&mut self.resized) {
                    doc.before_resized_frame();
                }
            }
            self.forward(event_loop, window_id, event);
            let took = began.elapsed();
            // The frame was laid out to be painted. If that moved something the
            // app measures (a resize, an animation), it hears about it now.
            if let Some(view) = self.application.windows.get_mut(&window_id) {
                self.skipped_frame = view.renderer.skipped_last_frame().then(Instant::now);
                self.presented_in_turn |= self.skipped_frame.is_none();
                let doc = view.downcast_doc_mut::<SvelteDocument>();
                doc.hud_frame(took);
                if doc.after_layout() {
                    view.request_redraw();
                }
            }
            return;
        }
        if matches!(event, WindowEvent::SurfaceResized(_)) {
            self.resized = true;
            // The frame winit draws inside a resize goes with that resize's
            // transaction, whatever was presented before it since the loop
            // last waited: AppKit takes several steps of a drag without
            // waiting, each its own transaction. Held, it left the window at
            // its new size with the old frame, stretched (46-72 times a drag).
            self.presented_in_turn = false;
        }
        self.input_since_frame = true;
        self.forward(event_loop, window_id, event);
    }

    /// The event loop waited and goes round again: a new turn (`hold_redraw`).
    fn new_events(&mut self, _event_loop: &dyn ActiveEventLoop, _cause: StartCause) {
        self.presented_in_turn = false;
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.application.about_to_wait(event_loop);
        // A redraw held back in this turn (`hold_redraw`): asked for again, it
        // comes in the next.
        if let Some(view) = self
            .held_redraw
            .take()
            .and_then(|id| self.application.windows.get(&id))
        {
            view.request_redraw();
        }
        let now = Instant::now();
        // One-shot deadlines, each set again only by the next frame: nothing here
        // wakes an idle loop more than once (invariant 7).
        let mut wake: Option<Instant> = None;
        // A redraw put off to the next 60 Hz frame (`defer_redraw`).
        if let Some((window_id, due)) = self.redraw_at {
            if now < due {
                wake = Some(due);
            } else {
                self.redraw_at = None;
                if let Some(view) = self.application.windows.get(&window_id) {
                    view.request_redraw();
                }
            }
        }
        // Two seconds after the last frame presented, the renderer lets go of the
        // kept frame, the depth buffer and a live resize's third drawable: one
        // wake-up after a burst of frames.
        for view in self.application.windows.values_mut() {
            let Some(due) = view.renderer.release_due(IDLE_RELEASE) else {
                continue;
            };
            if now < due {
                wake = Some(wake.map_or(due, |w| w.min(due)));
            } else if view.renderer.release_if_idle(IDLE_RELEASE) {
                if let Some(trace) = &self.trace {
                    trace.note("released the kept frame and the depth buffer (no frame for 2 s)");
                }
            }
        }
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        // Several rebuilds may have queued up while one reload ran: do it once.
        let mut reload = false;
        let events: Vec<(Instant, Dev)> = self.dev_events.try_iter().collect();
        if !events.is_empty() {
            self.input_since_frame = true;
        }
        for (arrived, event) in events {
            if let (Some(trace), Dev::Pointer { x, y, click }) = (&mut self.trace, &event) {
                let what = if *click { "click" } else { "move" };
                trace.note(&format!(
                    "stdin {what} {x} {y}, {:.1}ms after it arrived",
                    arrived.elapsed().as_secs_f64() * 1000.0
                ));
            }
            match event {
                Dev::Reload => reload = true,
                Dev::Pointer { x, y, click } => self.pointer(event_loop, x, y, click),
                Dev::Keys(keys) => self.keys(&keys),
                Dev::Hud => self.toggle_hud(),
                Dev::Quit => {
                    // Drop the window before leaving the loop, as blitz-shell does
                    // on close (winit#4135).
                    self.application.windows.clear();
                    event_loop.exit();
                    return;
                }
            }
        }
        if reload {
            self.reload();
        }
        // The user let go of the window's corner (`watch_live_resize`): one
        // frame in full, which the renderer presents on its own again.
        if LIVE_RESIZE_ENDED.swap(false, Ordering::Relaxed) {
            self.input_since_frame = true;
            for view in self.application.windows.values_mut() {
                view.renderer.repaint_all();
                view.request_redraw();
            }
        }
        let began = Instant::now();
        // The first time blitz-shell handles its events, `ResumeReady` among
        // them paints the first frame: answers that came in while AppKit
        // showed the window reach the page before it does.
        if std::mem::take(&mut self.before_first_paint) {
            for view in self.application.windows.values_mut() {
                view.poll();
            }
        }
        // blitz-shell's own `proxy_wake_up`, with closing and quitting ours.
        while let Ok(event) = self.application.event_queue.try_recv() {
            match event {
                BlitzShellEvent::CloseWindow { window_id } => {
                    self.close_window(event_loop, window_id)
                }
                BlitzShellEvent::Embedder(event) if event.is::<Quit>() => {
                    return self.quit(event_loop);
                }
                event => self.application.handle_blitz_shell_event(event_loop, event),
            }
        }
        if let Some(trace) = &mut self.trace {
            // Polls the document, and updates the accessibility tree when it changed.
            trace.report("poll", began, false);
        }
    }

    fn macos_handler(&mut self) -> Option<&mut dyn ApplicationHandlerExtMacOS> {
        self.application.macos_handler()
    }
}

/// blitz-shell 0.3.0-beta.4 hands winit's `PixelDelta` (a trackpad, a precise
/// wheel), which is in physical pixels, to Blitz as CSS pixels, so on a 2x
/// display everything scrolled twice as far as the fingers moved. Turn it into
/// logical pixels before it gets there. `LineDelta` has no unit to fix.
pub fn logical_wheel(event: WindowEvent, scale: f64) -> WindowEvent {
    use winit::event::MouseScrollDelta;

    match event {
        WindowEvent::MouseWheel {
            device_id,
            delta: MouseScrollDelta::PixelDelta(pixels),
            phase,
        } => WindowEvent::MouseWheel {
            device_id,
            delta: MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(
                pixels.x / scale,
                pixels.y / scale,
            )),
            phase,
        },
        event => event,
    }
}

/// Set when the user lets go of a window's corner; `proxy_wake_up` takes it.
static LIVE_RESIZE_ENDED: AtomicBool = AtomicBool::new(false);
/// A window's corner or edge is being dragged (`Host::hold_redraw`).
static LIVE_RESIZE: AtomicBool = AtomicBool::new(false);

/// While a corner is dragged, frames are presented inside the window's Core
/// Animation transaction (wgpu-hal change 4), and the last one of a drag, the
/// app's answer to the final size, did not always reach the screen: the window
/// kept the frame before it until something else drew (8 of 15 drags on the
/// Tracker). So the end of a drag draws one more frame, in full and presented
/// on its own. AppKit says when, once per drag: an event, not a timer.
#[cfg(target_os = "macos")]
fn watch_live_resize(wake: winit::event_loop::EventLoopProxy) {
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSString};

    let observe =
        |name: &str, block: block2::RcBlock<dyn Fn(std::ptr::NonNull<NSNotification>)>| {
            // SAFETY: no object, no queue (the block runs where AppKit posts, on
            // the main thread), and the blocks only set flags and wake the loop.
            let observer = unsafe {
                NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(&NSString::from_str(name)),
                    None,
                    None,
                    &block,
                )
            };
            // Observed for as long as the process runs.
            std::mem::forget(observer);
        };
    observe(
        "NSWindowWillStartLiveResizeNotification",
        block2::RcBlock::new(|_| LIVE_RESIZE.store(true, Ordering::Relaxed)),
    );
    observe(
        "NSWindowDidEndLiveResizeNotification",
        block2::RcBlock::new(move |_| {
            LIVE_RESIZE.store(false, Ordering::Relaxed);
            LIVE_RESIZE_ENDED.store(true, Ordering::Relaxed);
            wake.wake_up();
        }),
    );
}

/// Whether AppKit is drawing a view now: it sets a graphics context up around
/// `drawRect:` and at no other time winit calls the app.
#[cfg(target_os = "macos")]
fn in_draw_rect() -> bool {
    objc2_app_kit::NSGraphicsContext::currentContext().is_some()
}

#[cfg(not(target_os = "macos"))]
fn in_draw_rect() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
fn watch_live_resize(_wake: winit::event_loop::EventLoopProxy) {}

/// Give the process the app's name. macOS names an app after its bundle, and an
/// unbundled binary has none, so the menu bar would say `calyx`.
#[cfg(target_os = "macos")]
fn set_app_name(name: &str) {
    use objc2_foundation::{NSProcessInfo, NSString};

    NSProcessInfo::processInfo().setProcessName(&NSString::from_str(name));
}

#[cfg(not(target_os = "macos"))]
fn set_app_name(_name: &str) {}

/// Set the Dock icon. An unbundled binary has no `Info.plist` to name one, so
/// this is the only way to get anything but the generic executable icon.
#[cfg(target_os = "macos")]
fn set_dock_icon(png: &[u8]) {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{NSBundle, NSData};

    // A bundle names its icon in Info.plist, and macOS then treats it like
    // every other app's. Overriding that at runtime would only undo it.
    if NSBundle::mainBundle().bundleIdentifier().is_some() {
        return;
    }
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    // The bytes were already decoded once by `decode_icon`, so AppKit rejecting
    // them is not expected; if it does, keep the default icon.
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png)) else {
        eprintln!("[host] AppKit could not read the app icon");
        return;
    };
    // SAFETY: the image is a valid, non-nil NSImage and we are on the main thread.
    unsafe { NSApplication::sharedApplication(main_thread).setApplicationIconImage(Some(&image)) };
}

#[cfg(not(target_os = "macos"))]
fn set_dock_icon(_png: &[u8]) {}
