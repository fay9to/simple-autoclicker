//! Palette, typography and style. The colours are the four inks of a click
//! pen: blue selects and starts, black prints, green is live, red records. The
//! window is a frosted translucent barrel holding opaque white inserts.

use std::sync::OnceLock;

pub use crate::icons::{draw_icon, IconKind};
use eframe::egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Painter, Rect, Stroke, TextStyle, Vec2,
    Visuals,
};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use crate::settings::AppTheme;

pub const RADIUS_CONTROL: u8 = 8;
pub const RADIUS_BUTTON: u8 = 10;
/// Corner radius of the window shell. It matches the rounding Windows 11 puts
/// on the native window: any wider and the blurred desktop would show in the
/// corners between the two arcs.
pub const RADIUS_SHELL: u8 = 8;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The barrel, painted over whatever is behind the window.
    pub shell: Color32,
    /// The same colour made opaque, for surfaces that must stay legible:
    /// menus, dialogs and anything that must not show the desktop.
    pub plate: Color32,
    /// An opaque insert: a field, a selector track.
    pub insert: Color32,
    pub insert_hover: Color32,
    /// One-pixel rules and resting borders.
    pub line: Color32,
    /// The rim of the barrel.
    pub edge: Color32,
    /// Black ink: text and printed marks.
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_faint: Color32,
    /// Resting ring of a radio button.
    pub ring: Color32,
    /// Blue ink: selection and the primary action.
    pub blue: Color32,
    pub on_blue: Color32,
    /// Green ink: something is running or playing.
    pub green: Color32,
    /// Red ink: something is being recorded.
    pub red: Color32,
    /// The colour that reads on a surface filled with green or red ink.
    pub on_live: Color32,
    pub shadow: Color32,
}

/// The two inks that name a live state. Black and blue never do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Live,
    Record,
}

impl Ink {
    pub fn color(self, p: &Palette) -> Color32 {
        match self {
            Ink::Live => p.green,
            Ink::Record => p.red,
        }
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Palette {
    /// `frosted` is set when DWM blurs the desktop behind the window. Without
    /// that blur the barrel takes a higher alpha, so text stays readable over
    /// whatever a person has open.
    pub fn light(frosted: bool) -> Self {
        Self {
            shell: if frosted {
                rgba(250, 250, 248, 197)
            } else {
                rgba(250, 250, 248, 240)
            },
            plate: rgb(243, 243, 241),
            insert: rgb(255, 255, 255),
            insert_hover: rgb(238, 238, 236),
            line: rgba(27, 27, 29, 30),
            edge: rgba(255, 255, 255, 150),
            ink: rgb(27, 27, 29),
            ink_soft: rgb(72, 72, 79),
            ink_faint: rgb(150, 150, 156),
            ring: rgb(139, 139, 145),
            blue: rgb(31, 79, 216),
            on_blue: rgb(255, 255, 255),
            green: rgb(14, 122, 54),
            red: rgb(198, 40, 40),
            on_live: rgb(255, 255, 255),
            shadow: Color32::from_black_alpha(70),
        }
    }

    pub fn dark(frosted: bool) -> Self {
        Self {
            shell: if frosted {
                rgba(22, 23, 25, 216)
            } else {
                rgba(22, 23, 25, 246)
            },
            plate: rgb(27, 28, 31),
            insert: rgb(27, 28, 31),
            insert_hover: rgb(38, 39, 43),
            line: rgba(255, 255, 255, 30),
            edge: rgba(255, 255, 255, 26),
            ink: rgb(241, 241, 238),
            ink_soft: rgb(174, 178, 185),
            ink_faint: rgb(105, 110, 118),
            ring: rgb(139, 143, 152),
            blue: rgb(53, 98, 232),
            on_blue: rgb(255, 255, 255),
            green: rgb(79, 200, 111),
            red: rgb(255, 107, 98),
            on_live: rgb(16, 18, 20),
            shadow: Color32::from_black_alpha(110),
        }
    }

    pub fn new(dark: bool, frosted: bool) -> Self {
        if dark {
            Self::dark(frosted)
        } else {
            Self::light(frosted)
        }
    }
}

// ------------------------------------------------------------------- helpers

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Scales the alpha of `color` by `t`.
pub fn fade(color: Color32, t: f32) -> Color32 {
    let a = (color.a() as f32 * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Shadow for overlays only: menus and dialogs. It carries an offset and a
/// soft blur; nothing else in the window is lifted off the barrel.
pub fn soft_shadow(painter: &Painter, rect: Rect, radius: u8, color: Color32) {
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        let grow = 10.0 * t;
        let alpha = color.a() as f32 * (1.0 - t) * (1.0 - t);
        painter.rect_filled(
            rect.translate(Vec2::new(0.0, 3.0)).expand(grow),
            CornerRadius::same((radius as f32 + grow).round() as u8),
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha as u8),
        );
    }
}

/// True when Windows is set to show fewer animations.
pub fn reduce_motion() -> bool {
    static REDUCE: OnceLock<bool> = OnceLock::new();
    *REDUCE.get_or_init(|| {
        let mut on = BOOL(0);
        let found = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut on as *mut BOOL as *mut core::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
        };
        !found || !on.as_bool()
    })
}

/// Reads the Windows "dark mode for apps" preference.
pub fn system_prefers_dark() -> bool {
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    status == ERROR_SUCCESS && value == 0
}

pub fn resolve(mode: AppTheme) -> bool {
    match mode {
        AppTheme::Dark => true,
        AppTheme::Light => false,
        AppTheme::System => system_prefers_dark(),
    }
}

/// Loads Segoe UI and its semibold weight, which carry Cyrillic and Western
/// European glyphs. Numerals default to tabular widths, so measured values do
/// not jitter as they change.
pub fn install_fonts(ctx: &Context) {
    use eframe::egui::FontDefinitions;
    use std::sync::Arc;

    let mut fonts = FontDefinitions::default();
    let Ok(regular) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") else {
        return;
    };

    fonts
        .font_data
        .insert("segoe".to_owned(), Arc::new(eframe::egui::FontData::from_owned(regular)));
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "segoe".to_owned());

    let semibold = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf")
        .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf"));
    let semibold_key = match semibold {
        Ok(data) => {
            fonts.font_data.insert(
                "segoe-semibold".to_owned(),
                Arc::new(eframe::egui::FontData::from_owned(data)),
            );
            "segoe-semibold"
        }
        Err(_) => "segoe",
    };

    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec![semibold_key.to_owned(), "segoe".to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// Installs the egui style used by the whole app.
pub fn apply_style(ctx: &Context, palette: &Palette, dark: bool) {
    let mut style = (*ctx.global_style()).clone();

    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.override_text_color = Some(palette.ink);
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = palette.plate;
    visuals.window_stroke = Stroke::new(1.0, palette.line);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_SHELL);
    visuals.extreme_bg_color = palette.insert;
    visuals.selection.bg_fill = fade(palette.blue, 0.28);
    visuals.selection.stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.noninteractive.bg_fill = palette.insert;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.inactive.bg_fill = palette.insert;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.hovered.bg_fill = palette.insert_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.active.bg_fill = palette.insert_hover;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.text_cursor.stroke = Stroke::new(1.6, palette.blue);
    style.visuals = visuals;

    style.spacing.item_spacing = Vec2::new(8.0, 8.0);

    // A tight scale: each step is about 1.1, as on a working screen.
    style.text_styles = [
        (TextStyle::Small, font(11.5)),
        (TextStyle::Body, font(13.5)),
        (TextStyle::Button, font_semibold(13.5)),
        (TextStyle::Heading, font_semibold(16.0)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ]
    .into();

    let style = std::sync::Arc::new(style);
    ctx.set_theme(if dark {
        eframe::egui::Theme::Dark
    } else {
        eframe::egui::Theme::Light
    });
    ctx.set_style_of(eframe::egui::Theme::Dark, style.clone());
    ctx.set_style_of(eframe::egui::Theme::Light, style);
}
