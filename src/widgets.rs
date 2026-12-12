//! Hand-drawn controls in the pen's palette: buttons, segmented selectors,
//! radios, fields, key caps, the popup menu and the ink ruler.

use eframe::egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, Frame, Id, Key, Margin, Order, Painter,
    Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::icons::{draw_icon, IconKind};
use crate::theme::{
    fade, font, font_semibold, mix, soft_shadow, RADIUS_BUTTON, RADIUS_CONTROL, Palette,
};

/// 0..1 transition towards `on`; instant when Windows asks for fewer animations.
pub fn anim(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    if crate::theme::reduce_motion() {
        f32::from(on)
    } else {
        ctx.animate_bool_with_time(id, on, seconds)
    }
}

/// A section label set above a control group.
pub fn label(painter: &Painter, left_center: Pos2, text: &str, p: &Palette) {
    painter.text(left_center, Align2::LEFT_CENTER, text, font_semibold(12.5), p.ink_soft);
}

/// Secondary text that wraps inside `width`. Returns its height.
pub fn paragraph(painter: &Painter, pos: Pos2, text: &str, width: f32, color: Color32) -> f32 {
    let galley = painter.layout(text.to_owned(), font(12.5), color, width);
    let height = galley.size().y;
    painter.galley(pos, galley, color);
    height
}

// -------------------------------------------------------------------- buttons

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnStyle {
    /// Blue ink: the one action the screen is for.
    Primary,
    /// Green outline: stops something that is running now.
    Live,
    /// A hairline border: the secondary actions.
    Quiet,
    /// Nothing until hovered.
    Ghost,
    /// Title-bar icons.
    Bare,
    /// A tinted strip with plain text: the two links under the actions.
    Link,
}

/// What a key cap says about its hotkey.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    Normal,
    /// No hotkey is assigned.
    Unassigned,
    /// The key is written down, but Windows gave it to another program.
    Failed,
}

fn look(style: BtnStyle, enabled: bool, hover: f32, p: &Palette) -> (Color32, Option<Color32>, Color32) {
    match (style, enabled) {
        (BtnStyle::Primary, true) => (mix(p.blue, Color32::WHITE, 0.10 * hover), None, p.on_blue),
        (BtnStyle::Primary, false) => (fade(p.ink, 0.10), None, p.ink_faint),
        (BtnStyle::Live, true) => (fade(p.green, 0.12 * hover), Some(p.green), p.green),
        (BtnStyle::Live, false) => (Color32::TRANSPARENT, Some(p.line), p.ink_faint),
        (BtnStyle::Quiet, true) => (
            fade(p.ink, 0.04 + 0.05 * hover),
            Some(fade(p.ink, 0.24 + 0.16 * hover)),
            p.ink,
        ),
        (BtnStyle::Quiet, false) => (Color32::TRANSPARENT, Some(p.line), p.ink_faint),
        (BtnStyle::Ghost, true) => (fade(p.ink, 0.07 * hover), None, p.ink),
        (BtnStyle::Ghost, false) => (Color32::TRANSPARENT, None, p.ink_faint),
        (BtnStyle::Bare, true) => (fade(p.ink, 0.08 * hover), Some(p.line), p.ink),
        (BtnStyle::Bare, false) => (Color32::TRANSPARENT, Some(p.line), p.ink_faint),
        (BtnStyle::Link, true) => (fade(p.ink, 0.05 + 0.05 * hover), None, p.ink),
        (BtnStyle::Link, false) => (Color32::TRANSPARENT, None, p.ink_faint),
    }
}

pub fn text_width(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
        .size()
        .x
}

/// True while the user moves through the controls with the keyboard: from a
/// Tab press until the pointer is used again.
fn keyboard_focus(ctx: &Context) -> bool {
    let id = Id::unique("keyboard-focus");
    let tab = ctx.input(|i| i.key_pressed(Key::Tab));
    let pointer = ctx.input(|i| i.pointer.any_pressed());
    ctx.data_mut(|data| {
        let value = if tab {
            true
        } else if pointer {
            false
        } else {
            data.get_temp::<bool>(id).unwrap_or(false)
        };
        data.insert_temp(id, value);
        value
    })
}

/// A blue ring just outside a control: the keyboard is sitting on it.
fn focus_ring(painter: &Painter, rect: Rect, radius: u8, amount: f32, p: &Palette) {
    if amount < 0.01 {
        return;
    }
    painter.rect_stroke(
        rect.expand(3.0),
        CornerRadius::same(radius.saturating_add(3)),
        Stroke::new(1.5, fade(p.blue, amount)),
        StrokeKind::Inside,
    );
}

fn cap_width(painter: &Painter, name: &str) -> f32 {
    painter
        .layout_no_wrap(name.to_owned(), font_semibold(11.0), Color32::PLACEHOLDER)
        .size()
        .x
        + 14.0
}

/// Dashed outline: the mark for something that is not there yet, a hotkey
/// that is not assigned or a recording that is still empty.
pub fn dashed_box(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    let dash = |from: Pos2, to: Pos2| {
        let length = to - from;
        let total = length.length().max(1.0);
        let step = length / total;
        let mut at = from;
        let mut drawn = 0.0;
        while drawn < total {
            let end = if drawn + 3.0 < total { at + step * 3.0 } else { to };
            painter.line_segment([at, end], stroke);
            at += step * 5.0;
            drawn += 5.0;
        }
    };
    dash(rect.left_top(), rect.right_top());
    dash(rect.left_bottom(), rect.right_bottom());
    dash(rect.left_top(), rect.left_bottom());
    dash(rect.right_top(), rect.right_bottom());
}

fn keycap(
    painter: &Painter,
    rect: Rect,
    name: &str,
    state: KeyState,
    on_primary: bool,
    p: &Palette,
) {
    let fill = if on_primary {
        fade(Color32::WHITE, 0.22)
    } else {
        fade(p.ink, 0.05)
    };
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    match state {
        KeyState::Normal | KeyState::Failed => {
            if !on_primary {
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0, p.line),
                    StrokeKind::Inside,
                );
            }
        }
        KeyState::Unassigned => dashed_box(
            painter,
            rect.shrink(0.5),
            if on_primary { fade(p.on_blue, 0.75) } else { p.ring },
        ),
    }
    let color = if on_primary {
        p.on_blue
    } else if state == KeyState::Unassigned {
        p.ink_faint
    } else {
        p.ink
    };
    painter.text(rect.center(), Align2::CENTER_CENTER, name, font_semibold(11.0), color);
    // A hotkey Windows refused is struck through: it is written down, but it will not fire.
    if state == KeyState::Failed {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 4.0, rect.center().y),
                Pos2::new(rect.right() - 4.0, rect.center().y),
            ],
            Stroke::new(1.5, p.red),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_button(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    icon: Option<(IconKind, f32)>,
    after: Option<IconKind>,
    text: &str,
    hotkey: Option<(&str, KeyState)>,
    style: BtnStyle,
    enabled: bool,
    p: &Palette,
) -> Response {
    let id = Id::unique(("button", key));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);
    let ctx = ui.ctx();

    let hover = if enabled {
        anim(ctx, id.with("hover"), response.hovered(), 0.12)
    } else {
        0.0
    };
    let down = if enabled {
        anim(ctx, id.with("down"), response.is_pointer_button_down_on(), 0.08)
    } else {
        0.0
    };

    let (fill, border, fore) = look(style, enabled, hover, p);
    let painter = ui.painter();
    // Pressing moves the surface down by a point: the cap gives a little.
    let body = rect.translate(Vec2::new(0.0, down));
    if fill.a() > 0 {
        painter.rect_filled(body, CornerRadius::same(RADIUS_BUTTON), fill);
    }
    if let Some(border) = border {
        painter.rect_stroke(
            body,
            CornerRadius::same(RADIUS_BUTTON),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }

    let fore = if enabled { fore } else { p.ink_faint };
    // Links read as plain text; every real button carries its label in semibold.
    let text_font = if style == BtnStyle::Link {
        font(13.0)
    } else {
        font_semibold(13.5)
    };
    let galley = painter.layout_no_wrap(text.to_owned(), text_font, fore);
    let gap = 9.0;
    let cap = hotkey.map(|(name, _)| cap_width(painter, name)).unwrap_or(0.0);
    let leading = icon.map(|(_, size)| size + if text.is_empty() { 0.0 } else { gap }).unwrap_or(0.0);
    let trailing = hotkey.map(|_| gap + cap).or(after.map(|_| gap + 12.0)).unwrap_or(0.0);
    let content = leading + galley.size().x + trailing;
    let start = body.center().x - content * 0.5;
    let cy = body.center().y;

    let erase = if fill.a() > 200 { fill } else { p.plate };
    let mut x = start;
    if let Some((kind, size)) = icon {
        draw_icon(
            painter,
            Rect::from_center_size(Pos2::new(x + size * 0.5, cy), Vec2::splat(size)),
            kind,
            fore,
            erase,
        );
        x += leading;
    }
    let text_width = galley.size().x;
    painter.galley(
        Pos2::new(x, cy - galley.size().y * 0.5),
        galley.clone(),
        fore,
    );
    if let Some((name, state)) = hotkey {
        x += text_width + gap;
        keycap(
            painter,
            Rect::from_min_size(Pos2::new(x, cy - 9.0), Vec2::new(cap, 18.0)),
            name,
            state,
            style == BtnStyle::Primary && enabled,
            p,
        );
    } else if let Some(kind) = after {
        x += galley.size().x + gap;
        draw_icon(
            painter,
            Rect::from_min_size(Pos2::new(x, cy - 6.0), Vec2::splat(12.0)),
            kind,
            fore,
            erase,
        );
    }

    // The ring shows keyboard focus only: a click must not leave one behind.
    let focused = enabled && keyboard_focus(ctx) && response.has_focus();
    let ring = anim(ctx, id.with("focus"), focused, 0.10);
    focus_ring(painter, body, RADIUS_BUTTON, ring, p);

    response
}

#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    icon: Option<IconKind>,
    text: &str,
    style: BtnStyle,
    enabled: bool,
    p: &Palette,
) -> Response {
    paint_button(ui, rect, key, icon.map(|kind| (kind, 14.0)), None, text, None, style, enabled, p)
}

/// A link with an arrow after its label.
pub fn link_button(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &str,
    arrow: bool,
    enabled: bool,
    p: &Palette,
) -> Response {
    paint_button(
        ui,
        rect,
        key,
        None,
        arrow.then_some(IconKind::ArrowRight),
        text,
        None,
        BtnStyle::Link,
        enabled,
        p,
    )
}

/// A button that also shows the hotkey that triggers it.
#[allow(clippy::too_many_arguments)]
pub fn button_with_key(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    icon: Option<IconKind>,
    text: &str,
    hotkey: &str,
    key_state: KeyState,
    style: BtnStyle,
    enabled: bool,
    p: &Palette,
) -> Response {
    paint_button(
        ui,
        rect,
        key,
        icon.map(|kind| (kind, 14.0)),
        None,
        text,
        Some((hotkey, key_state)),
        style,
        enabled,
        p,
    )
}

/// Square icon button used in the title bar.
pub fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    icon: IconKind,
    size: f32,
    enabled: bool,
    p: &Palette,
) -> Response {
    paint_button(ui, rect, key, Some((icon, size)), None, "", None, BtnStyle::Bare, enabled, p)
}

// --------------------------------------------------------------------- inputs

/// A row of mutually exclusive options where one is pressed down and the
/// others stand up. Returns the index that was clicked.
pub fn segmented(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    options: &[&str],
    selected: usize,
    enabled: bool,
    p: &Palette,
) -> Option<usize> {
    let mut clicked = None;
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS_CONTROL), if enabled { p.insert } else { p.plate });
    painter.rect_stroke(rect, CornerRadius::same(RADIUS_CONTROL), Stroke::new(1.0, p.line), StrokeKind::Inside);

    let inner = rect.shrink(3.0);
    let width = inner.width() / options.len().max(1) as f32;
    for (index, option) in options.iter().enumerate() {
        let part = Rect::from_min_size(
            Pos2::new(inner.left() + index as f32 * width, inner.top()),
            Vec2::new(width, inner.height()),
        );
        let id = Id::unique(("segment", key, index));
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(part, id, sense);
        let on = index == selected;
        let hover = if enabled && !on {
            anim(ui.ctx(), id.with("hover"), response.hovered(), 0.10)
        } else {
            0.0
        };

        if on {
            painter.rect_filled(part, CornerRadius::same(6), if enabled { p.blue } else { fade(p.ink, 0.14) });
        } else if hover > 0.01 {
            painter.rect_filled(part, CornerRadius::same(6), fade(p.ink, 0.07 * hover));
        }
        let color = match (on, enabled) {
            (true, true) => p.on_blue,
            (true, false) => p.ink_faint,
            (false, true) => p.ink,
            (false, false) => p.ink_faint,
        };
        painter.text(part.center(), Align2::CENTER_CENTER, *option, font_semibold(12.5), color);
        let focused = enabled && keyboard_focus(ui.ctx()) && response.has_focus();
        focus_ring(painter, part, 6, anim(ui.ctx(), id.with("focus"), focused, 0.10), p);

        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

pub fn radio(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &str,
    selected: bool,
    enabled: bool,
    p: &Palette,
) -> Response {
    let id = Id::unique(("radio", key));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);

    let sel = anim(ui.ctx(), id.with("sel"), selected, 0.14);
    let hover = if enabled {
        anim(ui.ctx(), id.with("hover"), response.hovered(), 0.10)
    } else {
        0.0
    };

    let painter = ui.painter();
    if hover > 0.01 && enabled {
        painter.rect_filled(
            rect.expand2(Vec2::new(7.0, 2.0)),
            CornerRadius::same(8),
            fade(p.ink, 0.06 * hover),
        );
    }

    let diameter = 16.0;
    let center = Pos2::new(rect.left() + 1.0 + diameter * 0.5, rect.center().y);
    painter.circle_stroke(
        center,
        diameter * 0.5 - 0.75,
        Stroke::new(1.5, mix(if enabled { p.ring } else { p.line }, p.blue, sel)),
    );
    if sel > 0.01 {
        painter.circle_filled(center, 4.5 * sel, fade(p.blue, sel));
    }

    painter.text(
        Pos2::new(center.x + diameter * 0.5 + 9.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font(13.5),
        if enabled { p.ink } else { p.ink_faint },
    );
    let focused = enabled && keyboard_focus(ui.ctx()) && response.has_focus();
    focus_ring(
        painter,
        rect.expand2(Vec2::new(7.0, 2.0)),
        8,
        anim(ui.ctx(), id.with("focus"), focused, 0.10),
        p,
    );
    response
}

pub fn checkbox(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &str,
    checked: bool,
    enabled: bool,
    p: &Palette,
) -> Response {
    let id = Id::unique(("checkbox", key));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);

    let on = anim(ui.ctx(), id.with("check"), checked, 0.14);
    let hover = if enabled {
        anim(ui.ctx(), id.with("hover"), response.hovered(), 0.10)
    } else {
        0.0
    };

    let painter = ui.painter();
    if hover > 0.01 && enabled {
        painter.rect_filled(
            rect.expand2(Vec2::new(7.0, 2.0)),
            CornerRadius::same(8),
            fade(p.ink, 0.06 * hover),
        );
    }

    let size = 18.0;
    let box_rect = Rect::from_min_size(Pos2::new(rect.left() + 1.0, rect.center().y - size * 0.5), Vec2::splat(size));
    painter.rect_filled(box_rect, CornerRadius::same(5), if enabled { p.insert } else { p.plate });
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(5),
        Stroke::new(1.5, mix(if enabled { p.ring } else { p.line }, p.blue, on)),
        StrokeKind::Inside,
    );
    if on > 0.05 {
        painter.rect_filled(box_rect.shrink(1.5), CornerRadius::same(4), fade(p.blue, on));
        let (l, t) = (box_rect.left(), box_rect.top());
        painter.add(Shape::line(
            vec![
                Pos2::new(l + size * 0.27, t + size * 0.53),
                Pos2::new(l + size * 0.44, t + size * 0.70),
                Pos2::new(l + size * 0.74, t + size * 0.33),
            ],
            Stroke::new(2.0, fade(p.on_blue, on)),
        ));
    }

    painter.text(
        Pos2::new(box_rect.right() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font(13.5),
        if enabled { p.ink } else { p.ink_faint },
    );
    let focused = enabled && keyboard_focus(ui.ctx()) && response.has_focus();
    focus_ring(
        painter,
        rect.expand2(Vec2::new(7.0, 2.0)),
        8,
        anim(ui.ctx(), id.with("focus"), focused, 0.10),
        p,
    );
    response
}

/// Keeps an unsigned decimal number of at most nine digits.
fn keep_digits(text: &mut String) {
    text.retain(|c| c.is_ascii_digit());
    if text.len() > 9 {
        text.truncate(9);
    }
}

/// Same, but keeps a leading minus: monitors left of or above the primary one
/// have negative screen coordinates.
fn keep_signed(text: &mut String) {
    let negative = text.starts_with('-');
    keep_digits(text);
    if negative {
        text.insert(0, '-');
    }
}

#[allow(clippy::too_many_arguments)]
fn field(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &mut String,
    enabled: bool,
    p: &Palette,
    filter: fn(&mut String),
    size: f32,
    unit: Option<&str>,
) -> Response {
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        CornerRadius::same(RADIUS_CONTROL),
        if enabled { p.insert } else { fade(p.ink, 0.06) },
    );

    let response = if enabled {
        let number_font = font_semibold(size);
        let number = painter.layout_no_wrap(text.clone(), number_font.clone(), Color32::PLACEHOLDER);
        let unit_galley = unit.map(|unit| painter.layout_no_wrap(unit.to_owned(), font(12.0), Color32::PLACEHOLDER));
        let unit_width = unit_galley.as_ref().map_or(0.0, |galley| galley.size().x + 6.0);
        // The number and its unit are centred as one pair. An empty field keeps
        // a minimum width, so there is still something to click into.
        let edit_width = (number.size().x + 3.0).max(28.0);
        let start = rect.center().x - (edit_width + unit_width) * 0.5;
        let line = painter
            .layout_no_wrap("0".to_owned(), number_font.clone(), Color32::PLACEHOLDER)
            .size()
            .y
            + 4.0;
        let inner = Rect::from_min_max(
            Pos2::new(start, rect.center().y - line * 0.5),
            Pos2::new(start + edit_width, rect.center().y + line * 0.5),
        );
        let response = ui.put(
            inner,
            TextEdit::singleline(text)
                .id(Id::unique(("edit", key)))
                .frame(Frame::NONE)
                .align(Align2::LEFT_CENTER)
                .font(number_font)
                .text_color(p.ink)
                .margin(Margin::symmetric(0, 2)),
        );
        filter(text);
        if let Some(unit) = unit_galley {
            // The unit follows the number itself; only an empty field keeps
            // the minimum box between them.
            let after = (number.size().x + 6.0).max(edit_width);
            painter.galley(
                Pos2::new(start + after, rect.center().y - unit.size().y * 0.5),
                unit,
                p.ink_soft,
            );
        }
        response
    } else {
        painter.text(rect.center(), Align2::CENTER_CENTER, text.as_str(), font_semibold(size), p.ink_faint);
        ui.interact(rect, Id::unique(("field", key)), Sense::hover())
    };

    let focus = if enabled {
        anim(ui.ctx(), Id::unique(("field", key, "focus")), response.has_focus(), 0.12)
    } else {
        0.0
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_CONTROL),
        Stroke::new(1.0 + 0.5 * focus, mix(p.line, p.blue, focus)),
        StrokeKind::Inside,
    );

    response
}

/// Numeric field with an optional unit set after the number.
#[allow(clippy::too_many_arguments)]
pub fn number_field(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &mut String,
    enabled: bool,
    p: &Palette,
    size: f32,
    unit: Option<&str>,
) -> Response {
    field(ui, rect, key, text, enabled, p, keep_digits, size, unit)
}

/// Number field for a screen coordinate; the value may be negative.
pub fn coord_field(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &mut String,
    enabled: bool,
    p: &Palette,
) -> Response {
    field(ui, rect, key, text, enabled, p, keep_signed, 16.0, None)
}

/// Key capture field for the hotkey dialogs. While `listening`, a caret waits
/// after the key that is set.
pub fn key_field(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    text: &str,
    listening: bool,
    p: &Palette,
) -> Response {
    let id = Id::unique(("key-field", key));
    let response = ui.interact(rect, id, Sense::click());

    let on = anim(ui.ctx(), id.with("on"), listening, 0.14);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS_CONTROL), p.insert);
    painter.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_CONTROL),
        Stroke::new(1.0 + 0.5 * on, mix(p.line, p.blue, on)),
        StrokeKind::Inside,
    );

    let fore = mix(p.ink, p.blue, on);
    let galley = painter.layout_no_wrap(text.to_owned(), font_semibold(15.0), fore);
    let caret = if listening { 10.0 } else { 0.0 };
    let start = rect.center().x - (galley.size().x + caret) * 0.5;
    let caret_x = start + galley.size().x + 6.0;
    painter.galley(Pos2::new(start, rect.center().y - galley.size().y * 0.5), galley, fore);
    if listening {
        let time = ui.ctx().input(|i| i.time);
        let visible = crate::theme::reduce_motion() || (time * 1.6).fract() < 0.6;
        if visible {
            painter.line_segment(
                [
                    Pos2::new(caret_x, rect.center().y - 8.0),
                    Pos2::new(caret_x, rect.center().y + 8.0),
                ],
                Stroke::new(1.5, p.blue),
            );
        }
    }

    response
}

/// The refill gauge: `left` is the share of a fixed run that is still ahead.
/// `visible` is 0..1; the tube fades with it when the repeat mode changes.
#[allow(clippy::too_many_arguments)]
pub fn ink_tube(ui: &mut Ui, rect: Rect, key: &str, left: f32, tip: String, visible: f32, p: &Palette) {
    let response = ui.interact(rect.expand2(Vec2::new(0.0, 5.0)), Id::unique(("tube", key)), Sense::hover());
    if visible < 0.01 {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), fade(fade(p.ink, 0.10), visible));
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0, fade(fade(p.ink, 0.30), visible)),
        StrokeKind::Inside,
    );
    let fill = Rect::from_min_max(
        rect.min + Vec2::new(2.0, 2.0),
        Pos2::new(
            rect.left() + 2.0 + (rect.width() - 4.0) * left.clamp(0.0, 1.0),
            rect.bottom() - 2.0,
        ),
    );
    if fill.width() > 1.0 {
        painter.rect_filled(fill, CornerRadius::same(3), fade(p.blue, visible));
    }
    let _ = response.on_hover_text(tip);
}

// ------------------------------------------------------------------ the ruler

/// One tick of ink on the ruler, `at` from 0 (left) to 1 (right).
pub struct Tick {
    pub at: f32,
    pub color: Color32,
    pub tall: bool,
}

/// The signature of the design: a printed hairline under the title bar that
/// collects a tick of ink for every click, in the ink that names the state.
pub fn ink_ruler(painter: &Painter, rect: Rect, p: &Palette, ticks: &[Tick], playhead: Option<f32>) {
    let top = rect.top();
    let printed = fade(p.ink, 0.18);
    let mut x = rect.left();
    while x <= rect.right() + 0.5 {
        painter.line_segment([Pos2::new(x, top), Pos2::new(x, top + 4.0)], Stroke::new(1.0, printed));
        x += 24.0;
    }
    painter.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, fade(p.ink, 0.26)));

    for tick in ticks {
        // Ink sits on whole pixels: a tick spread across two looks faded.
        let x = (rect.left() + tick.at.clamp(0.0, 1.0) * (rect.width() - 2.0)).floor() + 1.0;
        let height = if tick.tall { 9.0 } else { 4.0 };
        painter.line_segment([Pos2::new(x, top), Pos2::new(x, top + height)], Stroke::new(2.0, tick.color));
    }

    if let Some(at) = playhead {
        let x = rect.left() + at.clamp(0.0, 1.0) * rect.width();
        painter.line_segment(
            [Pos2::new(x, top - 3.0), Pos2::new(x, top + 10.0)],
            Stroke::new(2.0, p.green),
        );
    }
}

/// The state lamp. `None` is a resting ring.
pub fn led(painter: &Painter, center: Pos2, color: Option<Color32>, p: &Palette) {
    match color {
        Some(color) => {
            painter.circle_filled(center, 4.0, color);
        }
        None => {
            painter.circle_stroke(center, 3.5, Stroke::new(1.5, p.ring));
        }
    }
}

// ---------------------------------------------------------------------- tiles

/// One of the two large selectors on the record screen. While it is active it
/// fills with its own ink.
#[allow(clippy::too_many_arguments)]
pub fn tile(
    ui: &mut Ui,
    rect: Rect,
    key: &str,
    icon: IconKind,
    title: &str,
    subtitle: &str,
    ink: Color32,
    active: bool,
    enabled: bool,
    p: &Palette,
) -> Response {
    let id = Id::unique(("tile", key));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);

    let hover = if enabled {
        anim(ui.ctx(), id.with("hover"), response.hovered(), 0.12)
    } else {
        0.0
    };
    let on = anim(ui.ctx(), id.with("on"), active, 0.16);

    let painter = ui.painter();
    let fill = mix(fade(p.ink, 0.04 + 0.05 * hover), ink, on);
    painter.rect_filled(rect, CornerRadius::same(14), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.0, mix(fade(p.ink, 0.20 + 0.15 * hover), ink, on)),
        StrokeKind::Inside,
    );

    let fore = if enabled { mix(p.ink, p.on_live, on) } else { p.ink_faint };
    let soft = if enabled { mix(p.ink_soft, fade(p.on_live, 0.82), on) } else { p.ink_faint };
    let icon_color = if enabled { mix(ink, p.on_live, on) } else { p.ink_faint };

    // The ring, the title and the subtitle sit centred in the tile's height.
    let ring = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + rect.height() * 0.40),
        Vec2::splat(48.0),
    );
    painter.circle_stroke(ring.center(), 24.0, Stroke::new(1.5, icon_color));
    draw_icon(
        painter,
        Rect::from_center_size(ring.center(), Vec2::splat(20.0)),
        icon,
        icon_color,
        fill,
    );

    painter.text(
        Pos2::new(rect.center().x, ring.center().y + 40.0),
        Align2::CENTER_CENTER,
        title,
        font_semibold(14.0),
        fore,
    );
    painter.text(
        Pos2::new(rect.center().x, ring.center().y + 62.0),
        Align2::CENTER_CENTER,
        subtitle,
        font(12.0),
        soft,
    );
    let focused = enabled && keyboard_focus(ui.ctx()) && response.has_focus();
    focus_ring(painter, rect, 14, anim(ui.ctx(), id.with("focus"), focused, 0.10), p);

    response
}

// ---------------------------------------------------------------------- menus

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Action,
    Check(bool),
    Separator,
}

pub struct MenuItem {
    pub label: &'static str,
    pub kind: ItemKind,
}

impl MenuItem {
    pub fn action(label: &'static str) -> Self {
        Self {
            label,
            kind: ItemKind::Action,
        }
    }

    pub fn check(label: &'static str, checked: bool) -> Self {
        Self {
            label,
            kind: ItemKind::Check(checked),
        }
    }

    pub fn separator() -> Self {
        Self {
            label: "",
            kind: ItemKind::Separator,
        }
    }

    fn height(&self) -> f32 {
        match self.kind {
            ItemKind::Separator => 10.0,
            _ => 30.0,
        }
    }
}

/// Where a menu opens: under the anchor, or above it when the window ends first.
/// `bounds` is the strip the menu has to stay inside; horizontally that is the
/// window without its side margins.
pub fn menu_rect(anchor: Rect, items: &[MenuItem], width: f32, bounds: Rect) -> Rect {
    let height = 12.0 + items.iter().map(|item| item.height()).sum::<f32>();
    let mut top = anchor.bottom() + 6.0;
    if top + height > bounds.bottom() - 8.0 {
        top = (anchor.top() - 6.0 - height).max(bounds.top() + 8.0);
    }
    let mut left = anchor.left();
    if left + width > bounds.right() {
        // Hang it from the anchor's right edge instead of the window's.
        left = anchor.right() - width;
    }
    Rect::from_min_size(Pos2::new(left.max(bounds.left()), top), Vec2::new(width, height))
}

/// Draws the popup at `rect`. Returns the index of the item that was clicked.
pub fn popup_menu(ctx: &Context, id: Id, rect: Rect, items: &[MenuItem], p: &Palette) -> Option<usize> {
    let mut clicked = None;
    let width = rect.width();

    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(true)
        .show(ctx, |ui| {
            // The area's own rect would be empty: nothing is allocated inside it.
            ui.expand_to_include_rect(rect);
            let painter = ui.painter();
            soft_shadow(painter, rect, 10, p.shadow);
            painter.rect_filled(rect, CornerRadius::same(10), p.plate);
            painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, p.line), StrokeKind::Inside);

            let mut y = rect.top() + 6.0;
            for (index, item) in items.iter().enumerate() {
                let height = item.height();
                match item.kind {
                    ItemKind::Separator => {
                        painter.line_segment(
                            [
                                Pos2::new(rect.left() + 12.0, y + 5.0),
                                Pos2::new(rect.right() - 12.0, y + 5.0),
                            ],
                            Stroke::new(1.0, p.line),
                        );
                    }
                    ItemKind::Action | ItemKind::Check(_) => {
                        let row = Rect::from_min_size(
                            Pos2::new(rect.left() + 6.0, y),
                            Vec2::new(width - 12.0, height),
                        );
                        let response = ui.interact(row, Id::unique((id, "row", index)), Sense::click());
                        let hover = anim(ctx, Id::unique((id, "row-hover", index)), response.hovered(), 0.10);
                        if hover > 0.01 {
                            painter.rect_filled(row, CornerRadius::same(6), fade(p.ink, 0.08 * hover));
                        }

                        let text_left = match item.kind {
                            ItemKind::Check(true) => {
                                let (l, t) = (row.left() + 11.0, row.center().y - 7.0);
                                painter.add(Shape::line(
                                    vec![
                                        Pos2::new(l + 1.0, t + 8.0),
                                        Pos2::new(l + 5.5, t + 12.5),
                                        Pos2::new(l + 13.0, t + 3.0),
                                    ],
                                    Stroke::new(2.0, p.blue),
                                ));
                                row.left() + 33.0
                            }
                            ItemKind::Check(false) => row.left() + 33.0,
                            ItemKind::Action => row.left() + 12.0,
                            ItemKind::Separator => row.left() + 12.0,
                        };
                        painter.text(
                            Pos2::new(text_left, row.center().y),
                            Align2::LEFT_CENTER,
                            item.label,
                            font(13.0),
                            p.ink,
                        );

                        if response.clicked() {
                            clicked = Some(index);
                        }
                    }
                }
                y += height;
            }
        });

    clicked
}
