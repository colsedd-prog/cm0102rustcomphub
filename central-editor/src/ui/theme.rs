//! Colours, fonts and the few shapes every screen is made of.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Response, RichText, Sense, Stroke, TextStyle, Ui, Vec2};
use std::sync::Arc;

pub struct Colors {
    pub green: Color32,
    /// A warning, always beside its sign.
    pub yellow: Color32,
    /// What the player changed.
    pub edited: Color32,
    pub red: Color32,
    pub blue: Color32,
    /// Helps and notes.
    pub grey: Color32,
    pub text: Color32,
    pub back: Color32,
    pub card: Color32,
    /// A card inside another.
    pub inner: Color32,
    pub line: Color32,
    /// Behind a button.
    pub button: Color32,
    pub hover: Color32,
    pub field: Color32,
    pub chosen: Color32,
}

const DARK: Colors = Colors {
    green: Color32::from_rgb(0x4c, 0xc3, 0x6a),
    yellow: Color32::from_rgb(0xe8, 0xb9, 0x3c),
    edited: Color32::from_rgb(0xc0, 0xa4, 0xf4),
    red: Color32::from_rgb(0xf0, 0x6e, 0x62),
    blue: Color32::from_rgb(0x6f, 0xb3, 0xe8),
    grey: Color32::from_rgb(0x98, 0xa4, 0x9d),
    text: Color32::from_rgb(0xdd, 0xe5, 0xe0),
    back: Color32::from_rgb(0x0e, 0x12, 0x10),
    card: Color32::from_rgb(0x18, 0x1e, 0x1b),
    inner: Color32::from_rgb(0x1f, 0x27, 0x23),
    line: Color32::from_rgb(0x2c, 0x36, 0x30),
    button: Color32::from_rgb(0x2a, 0x34, 0x2e),
    hover: Color32::from_rgb(0x36, 0x43, 0x3b),
    field: Color32::from_rgb(0x0c, 0x12, 0x0f),
    chosen: Color32::from_rgb(0x2d, 0x7a, 0x45),
};

const LIGHT: Colors = Colors {
    green: Color32::from_rgb(0x20, 0x77, 0x46),
    yellow: Color32::from_rgb(0x8a, 0x5a, 0x00),
    edited: Color32::from_rgb(0x6b, 0x4b, 0xb5),
    red: Color32::from_rgb(0xb0, 0x30, 0x28),
    blue: Color32::from_rgb(0x1c, 0x66, 0xa3),
    grey: Color32::from_rgb(0x5a, 0x64, 0x5f),
    text: Color32::from_rgb(0x1f, 0x26, 0x22),
    back: Color32::from_rgb(0xee, 0xf0, 0xee),
    card: Color32::WHITE,
    inner: Color32::from_rgb(0xf4, 0xf7, 0xf5),
    line: Color32::from_rgb(0xd8, 0xde, 0xda),
    button: Color32::from_rgb(0xe3, 0xe9, 0xe5),
    hover: Color32::from_rgb(0xd3, 0xdd, 0xd6),
    field: Color32::WHITE,
    chosen: Color32::from_rgb(0xc6, 0xe6, 0xcf),
};

pub fn colors(ui: &Ui) -> &'static Colors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

const TITLES: &str = "titles";

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("archivo", &include_bytes!("../../fonts/Archivo-Regular.ttf")[..]),
        ("archivo_black", &include_bytes!("../../fonts/ArchivoBlack-Regular.ttf")[..]),
        ("plex", &include_bytes!("../../fonts/IBMPlexMono-Regular.ttf")[..]),
    ] {
        fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "archivo".to_string());
    proportional.push("Hack".to_string()); // the arrows
    let titles = std::iter::once("archivo_black".to_string()).chain(proportional.iter().cloned()).collect();
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "plex".to_string());
    fonts.families.insert(FontFamily::Name(TITLES.into()), titles);
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|s| {
        for (style, size) in [(TextStyle::Body, 15.0), (TextStyle::Button, 14.5), (TextStyle::Small, 12.5)] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.text_styles.insert(TextStyle::Heading, FontId::new(22.0, FontFamily::Name(TITLES.into())));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.5));
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.tooltip_width = 420.0;
        s.spacing.menu_margin = Margin::same(8);
        s.spacing.scroll.bar_width = 9.0;
        s.interaction.selectable_labels = false;
    });
    for (theme, c) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |s| visuals(&mut s.visuals, c));
    }
}

fn visuals(v: &mut egui::Visuals, c: &Colors) {
    v.panel_fill = c.back;
    v.window_fill = c.card;
    v.window_stroke = Stroke::new(1.0_f32, c.line);
    v.extreme_bg_color = c.field;
    v.faint_bg_color = c.inner;
    v.selection.bg_fill = c.chosen;
    v.selection.stroke = Stroke::new(1.0_f32, if v.dark_mode { Color32::WHITE } else { c.text });
    v.hyperlink_color = c.green;
    v.warn_fg_color = c.yellow;
    v.error_fg_color = c.red;
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    let w = &mut v.widgets;
    for (x, fill, line) in [
        (&mut w.noninteractive, c.card, c.line),
        (&mut w.inactive, c.button, c.line),
        (&mut w.hovered, c.hover, c.green),
        (&mut w.active, c.hover, c.green),
        (&mut w.open, c.hover, c.green),
    ] {
        x.corner_radius = CornerRadius::same(7);
        x.bg_fill = fill;
        x.weak_bg_fill = fill;
        x.bg_stroke = Stroke::new(1.0_f32, line);
        x.fg_stroke = Stroke::new(1.0_f32, c.text);
        x.expansion = 0.0;
    }
}

/// A text in the font of the titles.
pub fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).family(FontFamily::Name(TITLES.into())).size(size)
}

pub fn small(ui: &Ui, text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(12.5).color(colors(ui).grey)
}

/// A card with the width there is.
pub fn card<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let c = colors(ui);
    Frame::new().fill(c.card).corner_radius(14.0).inner_margin(Margin::symmetric(18, 14)).stroke(Stroke::new(1.0_f32, c.line)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui)
    })
}

/// A lighter box inside a card.
pub fn inner<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let c = colors(ui);
    Frame::new().fill(c.inner).corner_radius(10.0).inner_margin(Margin::symmetric(12, 8)).stroke(Stroke::new(1.0_f32, c.line)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui)
    })
}

/// A small word in a coloured pill.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    Frame::new().fill(color.gamma_multiply(if ui.visuals().dark_mode { 0.18 } else { 0.12 })).corner_radius(99.0).inner_margin(Margin::symmetric(9, 2)).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).extend());
    }).response
}

/// A symbol that is a button, without a frame until the mouse or the keyboard is on it. `color` is the one at rest; a
/// transparent one leaves the place empty.
pub fn mini(ui: &mut Ui, symbol: &str, tip: &str, size: f32, color: Option<Color32>) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    if ui.is_rect_visible(rect) {
        let hot = r.hovered() || r.has_focus();
        if hot {
            ui.painter().rect_filled(rect, 6.0, colors(ui).hover);
        }
        let color = if hot { colors(ui).text } else { color.unwrap_or(colors(ui).grey) };
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, symbol, FontId::proportional((size * 0.58).clamp(11.0, 15.0)), color);
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
}

/// The button of the main action of a screen.
pub fn primary(ui: &mut Ui, text: impl Into<String>, enabled: bool) -> Response {
    let c = colors(ui);
    let fill = if ui.visuals().dark_mode { Color32::from_rgb(0x2d, 0x8a, 0x4c) } else { Color32::from_rgb(0x24, 0x7d, 0x46) };
    let text = text.into();
    if enabled {
        return ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(fill).stroke(Stroke::NONE));
    }
    // (egui would fade the grey again, down to a stain)
    let r = ui.add(egui::Button::new(RichText::new(text.as_str()).color(c.grey)).fill(c.button).stroke(Stroke::NONE).sense(Sense::hover()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, false, text.as_str()));
    r
}

/// Green with the ball at the right: on.
pub fn switch(ui: &mut Ui, on: bool, enabled: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, on, ""));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(r.id, on);
        let off = if ui.visuals().dark_mode { Color32::from_rgb(0x4a, 0x52, 0x4e) } else { Color32::from_rgb(0x9b, 0xa5, 0x9f) };
        let mut fill = if on { Color32::from_rgb(0x2d, 0x9a, 0x52) } else { off };
        if !enabled {
            fill = fill.gamma_multiply(0.45);
        }
        let radius = rect.height() / 2.0;
        ui.painter().rect_filled(rect, radius, fill);
        if r.has_focus() {
            ui.painter().rect_stroke(rect.expand(2.0), radius + 2.0, Stroke::new(1.5_f32, colors(ui).green), egui::StrokeKind::Outside);
        }
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, Color32::WHITE);
    }
    if enabled { r.on_hover_cursor(egui::CursorIcon::PointingHand) } else { r }
}

/// A box to tick; `some` when only a part of what it stands for is on.
pub fn check(ui: &mut Ui, on: &mut bool, some: bool, text: impl Into<egui::WidgetText>) -> Response {
    ui.scope(|ui| {
        let c = colors(ui);
        let w = &mut ui.visuals_mut().widgets;
        for x in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            x.bg_fill = c.field;
            x.corner_radius = CornerRadius::same(4);
        }
        w.inactive.bg_stroke = Stroke::new(1.0_f32, c.grey);
        ui.add(egui::Checkbox::new(on, text).indeterminate(some))
    }).inner
}

/// A name with its help at the left and the value at the right.
pub fn setting(ui: &mut Ui, name: &str, help: &str, body: impl FnOnce(&mut Ui)) -> egui::Rect {
    let r = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let left = (ui.available_width() * 0.34).clamp(170.0, 320.0);
        column(ui, left, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(4.0);
            ui.label(RichText::new(name).color(colors(ui).text));
            if !help.is_empty() {
                ui.label(small(ui, help));
            }
        });
        let right = ui.available_width();
        column(ui, right, body);
    }).response.rect;
    ui.add_space(6.0);
    r
}

/// Two or more words side by side, one of them chosen.
pub fn choice<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, options: &[(T, &str)]) -> bool {
    let before = *now;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (v, text) in options {
            let on = *now == *v;
            let c = colors(ui);
            let words = RichText::new(*text).size(13.5).color(if on { ui.visuals().selection.stroke.color } else { c.text });
            if ui.add(egui::Button::new(words).fill(if on { c.chosen } else { c.button })).clicked() {
                *now = *v;
            }
        }
    });
    *now != before
}

/// A name at the left of a control, in the middle of the row's height; the whole of it in the tip when it is cut.
pub fn beside(ui: &mut Ui, width: f32, name: RichText) {
    ui.allocate_ui_with_layout(Vec2::new(width, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(name).truncate());
    });
}

/// A part of a row with a width of its own.
pub fn column<R>(ui: &mut Ui, width: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(width);
        body(ui)
    }).inner
}
