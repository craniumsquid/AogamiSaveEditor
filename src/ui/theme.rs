//! Colours, fonts and the base look of every widget.

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke,
    TextStyle, Visuals,
};

// The palette follows the game's own menus: near-black screens under a charcoal side panel,
// white bold type, the warm yellow of the MONEY and GLORY labels for anything that invites a
// click, and the red of the menus' NEW tags for what has been changed. Warnings take the
// ember orange of the menu's background, and things that are fine the green of an HP bar.

// Surfaces, darkest first.
pub const SUNKEN: Color32 = Color32::from_rgb(6, 6, 6);
pub const BG: Color32 = Color32::from_rgb(13, 12, 12);
pub const BG_HEADER: Color32 = Color32::from_rgb(19, 18, 18);
/// The side panels: the charcoal of the game's menu list.
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(44, 43, 42);
pub const PANEL: Color32 = Color32::from_rgb(26, 25, 24);
pub const PANEL_ALT: Color32 = Color32::from_rgb(21, 20, 20);
pub const DIALOG: Color32 = Color32::from_rgb(32, 31, 30);
pub const WIDGET: Color32 = Color32::from_rgb(52, 51, 49);
pub const WIDGET_HOVER: Color32 = Color32::from_rgb(68, 66, 63);
pub const WIDGET_PRESS: Color32 = Color32::from_rgb(84, 81, 77);
pub const LINE: Color32 = Color32::from_rgb(56, 54, 52);
pub const LINE_STRONG: Color32 = Color32::from_rgb(88, 85, 80);
/// The selected tab: a black band across the side panel, as the game marks its menu.
pub const BAND: Color32 = Color32::from_rgb(8, 8, 8);

pub const TEXT: Color32 = Color32::from_rgb(246, 245, 242);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(214, 211, 204);
pub const MUTED: Color32 = Color32::from_rgb(152, 148, 140);

/// The yellow of MONEY and GLORY: headings, primary buttons, what can be clicked.
pub const ACCENT: Color32 = Color32::from_rgb(238, 208, 70);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(252, 228, 120);
pub const ACCENT_BG: Color32 = Color32::from_rgb(54, 46, 14);
pub const ACCENT_LINE: Color32 = Color32::from_rgb(140, 118, 40);
/// Anything changed and not yet written: the red of the menus' NEW.
pub const CHANGED: Color32 = Color32::from_rgb(242, 72, 78);
pub const CHANGED_BG: Color32 = Color32::from_rgb(58, 18, 20);
pub const CHANGED_LINE: Color32 = Color32::from_rgb(150, 44, 50);
/// Warnings and things that cannot be done: embers.
pub const CORAL: Color32 = Color32::from_rgb(255, 148, 64);
pub const CORAL_BG: Color32 = Color32::from_rgb(58, 30, 12);
pub const CORAL_LINE: Color32 = Color32::from_rgb(140, 76, 30);
/// Things that are fine: an HP bar.
pub const FINE: Color32 = Color32::from_rgb(150, 222, 64);
/// The lavender of the menu's Demon Stock label, for quieter labels.
pub const LAVENDER: Color32 = Color32::from_rgb(176, 166, 255);
/// Text on a filled accent button.
pub const ON_ACCENT: Color32 = Color32::from_rgb(22, 19, 8);

/// A line of the given width. `Stroke::new` takes `impl Into<f32>`, and a bare float literal
/// there relies on a type fallback the compiler is phasing out.
pub fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke { width, color }
}

pub const HEADER_HEIGHT: f32 = 64.0;
pub const SIDEBAR_WIDTH: f32 = 232.0;
pub const CHANGES_WIDTH: f32 = 316.0;

const MEDIUM: &str = "barlow-medium";
const SEMIBOLD: &str = "barlow-semibold";
const BOLD: &str = "barlow-bold";

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// A page heading, bold and slanted like the game's MENU.
pub fn heading(text: &str, size: f32) -> egui::RichText {
    egui::RichText::new(text)
        .font(bold(size))
        .italics()
        .color(TEXT)
}

fn install_fonts(ctx: &Context) {
    // egui's own fonts stay as fallbacks: they supply the symbols and any script Barlow lacks.
    let mut fonts = FontDefinitions::default();
    let fallbacks: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let faces: [(&str, &'static [u8]); 4] = [
        (
            "barlow",
            include_bytes!("../../assets/fonts/Barlow-Regular.ttf"),
        ),
        (
            MEDIUM,
            include_bytes!("../../assets/fonts/Barlow-Medium.ttf"),
        ),
        (
            SEMIBOLD,
            include_bytes!("../../assets/fonts/Barlow-SemiBold.ttf"),
        ),
        (BOLD, include_bytes!("../../assets/fonts/Barlow-Bold.ttf")),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_static(bytes));
        if name != "barlow" {
            let mut chain = vec![name.to_owned()];
            chain.extend(fallbacks.iter().cloned());
            fonts.families.insert(FontFamily::Name(name.into()), chain);
        }
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "barlow".to_owned());
    ctx.set_fonts(fonts);
}

/// Applies the theme to `ctx`. Called once, when the app starts.
pub fn apply(ctx: &Context) {
    install_fonts(ctx);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Small, body(12.5)),
        (TextStyle::Body, body(15.0)),
        (TextStyle::Button, medium(15.0)),
        (TextStyle::Heading, bold(26.0)),
        (TextStyle::Monospace, mono(13.5)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 34.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.foreground_color = false;
    // Labels that can be selected take clicks from what they sit on, such as a slot's card.
    style.interaction.selectable_labels = false;

    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = DIALOG;
    visuals.extreme_bg_color = SUNKEN;
    visuals.faint_bg_color = PANEL_ALT;
    visuals.window_rounding = Rounding::same(10.0);
    visuals.window_stroke = stroke(1.0, LINE_STRONG);
    visuals.selection.bg_fill = ACCENT_BG;
    visuals.selection.stroke = stroke(1.0, ACCENT);
    visuals.hyperlink_color = ACCENT;
    let rounding = Rounding::same(6.0);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = PANEL;
    widgets.noninteractive.bg_stroke = stroke(1.0, LINE);
    widgets.noninteractive.fg_stroke = stroke(1.0, TEXT_SOFT);
    widgets.noninteractive.rounding = rounding;
    for (state, fill, line) in [
        (&mut widgets.inactive, WIDGET, LINE_STRONG),
        (&mut widgets.hovered, WIDGET_HOVER, ACCENT_LINE),
        (&mut widgets.active, WIDGET_PRESS, ACCENT),
        (&mut widgets.open, WIDGET_HOVER, ACCENT_LINE),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = stroke(1.0, line);
        state.fg_stroke = stroke(1.0, TEXT);
        state.rounding = rounding;
        state.expansion = 0.0;
    }
    style.visuals = visuals;
    ctx.set_style(style);
}
