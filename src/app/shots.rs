//! Offscreen screenshot mode used to regenerate the images in `docs/` and to
//! review every state of the interface without clicking through it.
//!
//! It is compiled only with the `docs-shots` feature. A run started with
//! `SAC_SHOT_DIR` walks through every scene, waits for the animations to
//! settle, captures the framebuffer, writes one BMP per scene and closes.
//! `SAC_PREVIEW=<scene>` opens one scene in a real window and stays there, for
//! looking at it with the desktop behind it. Both modes register no hotkey,
//! write no settings and click nothing.
//!
//!   cargo build --release --features docs-shots
//!   SAC_SHOT_DIR=docs ./target/release/SimpleAutoClicker.exe
//!   SAC_PREVIEW=main-running ./target/release/SimpleAutoClicker.exe

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{Color32, ColorImage, Context, Id, Memory, ViewportCommand};

use crate::dialogs::Dialog;
use crate::i18n::{self, Lang};
use crate::native::MouseButtonKind;
use crate::record::RecordedEvent;
use crate::ruler::Mark;
use crate::settings::{AppTheme, VK_F6};
use crate::theme::{self, Ink, Palette};

use super::{rect, App, Menu, Screen};

/// Frames to wait before capturing, so fades finish.
const SETTLE_FRAMES: u32 = 45;

pub fn is_preview() -> bool {
    std::env::var_os("SAC_PREVIEW").is_some()
}

/// What shows through the translucent window.
#[derive(Clone, Copy)]
enum Backdrop {
    /// A soft diagonal gradient, standing in for a blurred wallpaper.
    Paper { dark: bool },
}

impl Backdrop {
    fn at(self, x: u32, y: u32, width: u32, height: u32) -> Color32 {
        let Backdrop::Paper { dark } = self;
        // The same four stops as the design sketch, or a pale daytime one.
        const NIGHT: [(f32, Color32); 4] = [
            (0.0, Color32::from_rgb(39, 64, 107)),
            (0.38, Color32::from_rgb(106, 79, 143)),
            (0.68, Color32::from_rgb(201, 138, 107)),
            (1.0, Color32::from_rgb(47, 143, 120)),
        ];
        const DAY: [(f32, Color32); 3] = [
            (0.0, Color32::from_rgb(199, 214, 238)),
            (0.5, Color32::from_rgb(243, 232, 222)),
            (1.0, Color32::from_rgb(198, 228, 214)),
        ];

        // Position along a 125 degree diagonal, as a CSS gradient runs.
        let (dx, dy) = (0.819, 0.574);
        let (cx, cy) = (width as f32 * 0.5, height as f32 * 0.5);
        let reach = dx * cx + dy * cy;
        let along = (x as f32 + 0.5 - cx) * dx + (y as f32 + 0.5 - cy) * dy;
        let t = 0.5 + along / (2.0 * reach);
        gradient(if dark { &NIGHT } else { &DAY }, t)
    }
}

fn gradient(stops: &[(f32, Color32)], t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let (from, to) = stops
        .windows(2)
        .find(|pair| t <= pair[1].0)
        .map(|pair| (pair[0], pair[1]))
        .unwrap_or((stops[0], stops[1]));
    let k = ((t - from.0) / (to.0 - from.0).max(0.0001)).clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    Color32::from_rgb(
        mix(from.1.r(), to.1.r()),
        mix(from.1.g(), to.1.g()),
        mix(from.1.b(), to.1.b()),
    )
}

// -------------------------------------------------------------------- scenes

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    dark: bool,
    lang: Lang,
    backdrop: Backdrop,
    setup: fn(&mut App, &Context),
    /// Redone every frame for states that move.
    live: Option<fn(&mut App, &Context)>,
}

fn all_scenes() -> Vec<Scene> {
    use Lang::{De, En, Es, Ru};

    vec![
        scene("main-dark", true, Ru, idle, None),
        scene("main-light", false, Ru, idle, None),
        scene("main-running", true, Ru, running, Some(live_clicks)),
        scene("main-running-light", false, Ru, running, Some(live_clicks)),
        scene("main-repeat", false, Ru, fixed_run, Some(live_clicks)),
        scene("main-stopped", true, Ru, stopped, None),
        scene("main-finished", false, Ru, finished, None),
        scene("main-en", false, En, fixed_run, Some(live_clicks)),
        scene("main-es", true, Es, idle, None),
        scene("main-de", false, De, running, Some(live_clicks)),
        scene("main-no-hotkey", false, Ru, no_hotkey, None),
        scene("main-hotkey-failed", true, Ru, hotkey_failed, None),
        scene("main-focus", true, Ru, idle, Some(live_focus)),
        scene("theme-menu", true, Ru, theme_menu, None),
        scene("language-menu", false, Ru, language_menu, None),
        scene("more-menu", false, Ru, more_menu, None),
        scene("advanced-empty", false, Ru, advanced_empty, None),
        scene("advanced", true, Ru, take, None),
        scene("advanced-recording", true, Ru, recording, Some(live_recording)),
        scene("advanced-playing", false, Ru, playing, None),
        scene("dialog-hotkey", true, Ru, hotkey_dialog, None),
        scene("dialog-settings", false, Ru, settings_dialog, None),
        scene("dialog-hotkeys", true, Ru, hotkeys_dialog, None),
        scene("dialog-pick", false, Ru, pick_dialog, None),
        scene("dialog-about", true, Ru, about_dialog, None),
        scene("dialog-warning", false, Ru, warning_dialog, None),
    ]
}

fn scene(
    name: &'static str,
    dark: bool,
    lang: Lang,
    setup: fn(&mut App, &Context),
    live: Option<fn(&mut App, &Context)>,
) -> Scene {
    Scene {
        name,
        dark,
        lang,
        // Every offscreen scene shows the barrel with the system blur on.
        backdrop: Backdrop::Paper { dark },
        setup,
        live,
    }
}

fn idle(_app: &mut App, _ctx: &Context) {}

fn running(app: &mut App, _ctx: &Context) {
    app.millis = "100".to_string();
    app.ever_started = true;
    app.preview_running = true;
    app.preview_clicks = 1284;
}

fn stopped(app: &mut App, _ctx: &Context) {
    app.millis = "100".to_string();
    app.ever_started = true;
    app.preview_clicks = 1284;
}

/// A fixed run in progress, clicking a picked point on a monitor to the left
/// of the primary one.
fn fixed_run(app: &mut App, ctx: &Context) {
    app.millis = "100".to_string();
    app.repeat_until_stopped = false;
    app.repeat_text = "50".to_string();
    app.run_total = Some(50);
    app.cursor_picked = true;
    app.x = "-1920".to_string();
    app.y = "540".to_string();
    running(app, ctx);
    // 32 of the 50 clicks are done, so the tube is a little over a third full.
    app.preview_clicks = 32;
}

/// A fixed run that ran to its end: the tube is empty.
fn finished(app: &mut App, _ctx: &Context) {
    app.repeat_until_stopped = false;
    app.repeat_text = "50".to_string();
    app.ever_started = true;
    app.tube_left = 0.0;
    app.preview_clicks = 50;
}

fn no_hotkey(app: &mut App, _ctx: &Context) {
    app.settings.hotkey = 0;
    app.hotkey_sync.registered = false;
}

fn hotkey_failed(app: &mut App, _ctx: &Context) {
    app.hotkey_sync.registered = false;
}

fn live_focus(_app: &mut App, ctx: &Context) {
    ctx.memory_mut(|m| m.request_focus(Id::unique(("edit", "hours"))));
}
fn theme_menu(app: &mut App, _ctx: &Context) {
    app.menu = Some(Menu::Theme(rect(318.0, 13.0, 30.0, 30.0)));
}

fn language_menu(app: &mut App, _ctx: &Context) {
    app.menu = Some(Menu::Language(rect(354.0, 13.0, 30.0, 30.0)));
}

fn more_menu(app: &mut App, ctx: &Context) {
    take(app, ctx);
    app.menu = Some(Menu::More(rect(24.0, 395.0, 210.0, 40.0)));
}

fn advanced_empty(app: &mut App, _ctx: &Context) {
    app.screen = Screen::Advanced;
}

fn take(app: &mut App, _ctx: &Context) {
    app.screen = Screen::Advanced;
    app.rec.events = sample_take(6_200, 6);
    app.settings.playback_hotkey = 0x76;
    app.settings.record_hotkey = 0x77;
}

fn recording(app: &mut App, _ctx: &Context) {
    app.screen = Screen::Advanced;
    app.preview_recording = true;
    app.rec.events = sample_take(2_400, 2);
    app.settings.playback_hotkey = 0x76;
    app.settings.record_hotkey = 0x77;
}

fn playing(app: &mut App, ctx: &Context) {
    take(app, ctx);
    app.preview_playing = true;
    app.preview_play_ms = 3_100;
}

fn hotkey_dialog(app: &mut App, _ctx: &Context) {
    app.dialog = Some(Dialog::Hotkey { value: VK_F6 });
}

fn settings_dialog(app: &mut App, _ctx: &Context) {
    app.dialog = Some(Dialog::AdvSettings {
        minimize_play: true,
        minimize_record: false,
    });
}

fn hotkeys_dialog(app: &mut App, _ctx: &Context) {
    app.dialog = Some(Dialog::AdvHotkeys {
        play: 0x76,
        record: 0x77,
        active: 0,
    });
}

fn pick_dialog(app: &mut App, _ctx: &Context) {
    // Long enough to hold still; the ring never shows more than three seconds.
    app.dialog = Some(Dialog::Pick {
        deadline: Instant::now() + Duration::from_secs(600),
        result: None,
    });
}

fn about_dialog(app: &mut App, _ctx: &Context) {
    app.dialog = Some(Dialog::Info {
        text: i18n::about_text(app.lang),
        warning: false,
    });
}

fn warning_dialog(app: &mut App, _ctx: &Context) {
    app.dialog = Some(Dialog::Info {
        text: i18n::t(app.lang, crate::i18n::Key::HookFailed).to_string(),
        warning: true,
    });
}

/// Ten clicks a second for the last four seconds.
fn live_clicks(app: &mut App, _ctx: &Context) {
    let now = Instant::now();
    app.ruler.clear();
    for step in 1..=40u32 {
        app.ruler.push(Mark {
            at: now - Duration::from_millis(step as u64 * 100),
            ink: Ink::Live,
            tall: true,
        });
    }
}

/// Clicks in red ink, with the shorter ticks of the mouse moving between them.
fn live_recording(app: &mut App, _ctx: &Context) {
    let now = Instant::now();
    app.ruler.clear();
    for step in (1..=30u32).rev() {
        app.ruler.push(Mark {
            at: now - Duration::from_millis(step as u64 * 130),
            ink: Ink::Record,
            tall: step % 4 == 0,
        });
    }
}

/// A recording with the shape of a real one: the cursor moves to a spot,
/// clicks it and moves on. Deterministic, so every run draws the same take.
fn sample_take(duration_ms: i64, clicks: i64) -> Vec<RecordedEvent> {
    let mut seed = 0x5AC0DEDu64;
    let mut unit = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) % 10_000) as f32 / 10_000.0
    };

    let button = MouseButtonKind::Left;
    let mut events = Vec::new();
    let (mut x, mut y) = (820i32, 460i32);
    let mut time = 180i64;
    let step = (duration_ms - 500) / clicks.max(1);
    for index in 0..clicks {
        let press_at = 420 + index * step;
        while time < press_at - 60 {
            time += 14 + (unit() * 36.0) as i64;
            x += (unit() * 260.0 - 130.0) as i32;
            y += (unit() * 160.0 - 80.0) as i32;
            events.push(RecordedEvent {
                is_move: true,
                button,
                down: false,
                x,
                y,
                time_ms: time,
            });
        }
        time = press_at;
        events.push(RecordedEvent {
            is_move: false,
            button,
            down: true,
            x,
            y,
            time_ms: time,
        });
        time += 60 + (unit() * 70.0) as i64;
        events.push(RecordedEvent {
            is_move: false,
            button,
            down: false,
            x,
            y,
            time_ms: time,
        });
    }
    // The take ends a moment after the last click.
    events.push(RecordedEvent {
        is_move: true,
        button,
        down: false,
        x,
        y: y + 12,
        time_ms: duration_ms.max(time + 1),
    });
    events
}

// ---------------------------------------------------------------- the runner

pub struct Shots {
    scenes: Vec<Scene>,
    index: usize,
    frames: u32,
    requested: bool,
    saved: Arc<AtomicUsize>,
    /// One scene in a real window, never captured, never closed.
    preview: bool,
    applied: bool,
}

impl Shots {
    pub fn new() -> Self {
        let preview = is_preview();
        let mut scenes = all_scenes();
        if preview {
            let name = std::env::var("SAC_PREVIEW").unwrap_or_default();
            let known: Vec<&str> = scenes.iter().map(|scene| scene.name).collect();
            scenes.retain(|scene| scene.name == name);
            if scenes.is_empty() {
                eprintln!("unknown scene {name:?}; known: {}", known.join(", "));
                scenes = all_scenes();
                scenes.truncate(1);
            }
        }

        Self {
            scenes,
            index: 0,
            frames: 0,
            requested: false,
            saved: Arc::new(AtomicUsize::new(0)),
            preview,
            applied: false,
        }
    }

    fn current(&self) -> Scene {
        self.scenes[self.index.min(self.scenes.len() - 1)]
    }
}

impl App {
    pub(super) fn run_shots(&mut self, ctx: &Context) {
        let Some(mut shots) = self.shots.take() else {
            return;
        };
        let scene = shots.current();

        if shots.preview {
            if !shots.applied {
                self.apply_scene(ctx, scene);
                shots.applied = true;
            }
            if let Some(live) = scene.live {
                live(self, ctx);
            }
            self.shots = Some(shots);
            return;
        }

        // One image per point, whatever the display's scaling is. The value
        // lasts a single frame, so it is set again for each one.
        ctx.set_pixels_per_point(1.0);

        shots.frames += 1;
        if shots.frames == 1 {
            self.apply_scene(ctx, scene);
        }
        if let Some(live) = scene.live {
            live(self, ctx);
        }

        if !shots.requested && shots.frames >= SETTLE_FRAMES {
            shots.requested = true;
            let path = shot_dir().join(format!("{}.bmp", scene.name));
            let backdrop = scene.backdrop;
            let saved = Arc::clone(&shots.saved);
            ctx.request_screenshot(move |image: Arc<ColorImage>| {
                write_bmp(&path, &image, backdrop);
                saved.fetch_add(1, Ordering::SeqCst);
            });
        }

        if shots.saved.load(Ordering::SeqCst) > shots.index {
            shots.index += 1;
            shots.frames = 0;
            shots.requested = false;
            if shots.index == shots.scenes.len() {
                println!("screenshots written to {}", shot_dir().display());
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
        }

        self.shots = Some(shots);
    }

    /// Puts the app into the state a scene starts from.
    fn apply_scene(&mut self, ctx: &Context, scene: Scene) {
        self.screen = Screen::Main;
        self.menu = None;
        self.dialog = None;
        self.ever_started = false;
        self.run_total = None;
        self.tube_left = 1.0;
        self.ruler.clear();
        self.ruler.reset_clicks();
        self.rec.events.clear();
        self.preview_running = false;
        self.preview_recording = false;
        self.preview_playing = false;
        self.preview_clicks = 0;

        self.hours = "0".to_string();
        self.mins = "0".to_string();
        self.secs = "0".to_string();
        self.millis = "100".to_string();
        self.button_idx = 0;
        self.type_idx = 0;
        self.repeat_until_stopped = true;
        self.repeat_text = "1".to_string();
        self.cursor_picked = false;
        self.x = "0".to_string();
        self.y = "0".to_string();
        self.settings.hotkey = VK_F6;
        self.settings.playback_hotkey = 0;
        self.settings.record_hotkey = 0;
        self.hotkey_sync.registered = true;
        ctx.memory_mut(|m| *m = Memory::default());

        self.lang = scene.lang;
        self.settings.language = Some(scene.lang);
        self.dark = scene.dark;
        // Offscreen there is no DWM blur; the scene states the barrel as it
        // looks with it on. A live preview takes it from the real window.
        self.frosted = !is_preview();
        self.settings.theme = if scene.dark {
            AppTheme::Dark
        } else {
            AppTheme::Light
        };
        self.palette = Palette::new(self.dark, self.frosted);
        theme::apply_style(ctx, &self.palette, self.dark);

        (scene.setup)(self, ctx);
    }
}

fn shot_dir() -> PathBuf {
    std::env::var_os("SAC_SHOT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs"))
}

/// Composites a premultiplied pixel over the backdrop.
fn over(px: Color32, backdrop: Color32) -> (u8, u8, u8) {
    let alpha = px.a() as u32;
    if alpha >= 255 {
        return (px.r(), px.g(), px.b());
    }
    let inv = 255 - alpha;
    let blend = |src: u8, dst: u8| (src as u32 + dst as u32 * inv / 255).min(255) as u8;
    (
        blend(px.r(), backdrop.r()),
        blend(px.g(), backdrop.g()),
        blend(px.b(), backdrop.b()),
    )
}

/// Writes a 24-bit BMP; the build converts it to a compressed PNG.
fn write_bmp(path: &Path, image: &ColorImage, backdrop: Backdrop) {
    let [w, h] = image.size;
    let row_bytes = w * 3;
    let padding = (4 - row_bytes % 4) % 4;
    let stride = row_bytes + padding;
    let data_size = stride * h;
    let file_size = 54 + data_size;

    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]);

    for y in (0..h).rev() {
        for x in 0..w {
            let (r, g, b) = over(image.pixels[y * w + x], backdrop.at(x as u32, y as u32, w as u32, h as u32));
            out.extend_from_slice(&[b, g, r]);
        }
        out.extend_from_slice(&vec![0u8; padding]);
    }

    if let Err(error) = fs::write(path, out) {
        eprintln!("could not write {}: {error}", path.display());
    }
}
