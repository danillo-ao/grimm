//! The components every screen shares.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, Context, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontTweak, Frame, Id, Image, ImageSource, Layout, Margin, Modal, Popup, PopupCloseBehavior, Rect,
    Response, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2, Widget, WidgetInfo,
    vec2,
};

use crate::tokens::*;

pub type Icon = ImageSource<'static>;

/// A Hugeicons drawing from `assets/icons`, white so that it can be tinted.
macro_rules! icon {
    ($name:literal) => {
        eframe::egui::include_image!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/", $name, ".svg"))
    };
}
pub(crate) use icon;

pub fn paint_icon(ui: &Ui, icon: Icon, center: egui::Pos2, size: f32, color: Color32) {
    let size = Vec2::splat(size);
    Image::new(icon).fit_to_exact_size(size).tint(color).paint_at(ui, Rect::from_center_size(center, size));
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut add = |family: FontFamily, name: &str, weight: f32, files: [&'static [u8]; 2]| {
        let names = ["latin", "latin-ext"].map(|part| format!("{name}-{part}"));
        for (name, file) in names.iter().zip(files) {
            let tweak = FontTweak {
                coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
                ..Default::default()
            };
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_static(file).tweak(tweak)));
        }
        fonts.families.insert(family, names.into());
    };
    for (weight, value, name) in WEIGHTS {
        let files: [&[u8]; 2] = [
            include_bytes!("../assets/fonts/IBMPlexSans-latin.ttf"),
            include_bytes!("../assets/fonts/IBMPlexSans-latin-ext.ttf"),
        ];
        add(ui_family(weight), name, value, files);
    }
    let files: [&[u8]; 2] = [
        include_bytes!("../assets/fonts/JetBrainsMono-latin.ttf"),
        include_bytes!("../assets/fonts/JetBrainsMono-latin-ext.ttf"),
    ];
    add(FontFamily::Monospace, "code", 400.0, files);
    fonts
}

/// Fonts, colors and spacing for everything egui draws by itself.
pub fn install(ctx: &Context) {
    egui_extras::install_image_loaders(ctx);
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Body, ui_font(TEXT_MD, Weight::Regular)),
            (TextStyle::Button, ui_font(TEXT_MD, Weight::Regular)),
            (TextStyle::Small, ui_font(TEXT_SM, Weight::Regular)),
            (TextStyle::Heading, ui_font(TEXT_LG, Weight::Semibold)),
            (TextStyle::Monospace, code_font()),
        ]
        .into();
        // Sections, menus and folds are switched all day long: nothing eases (DESIGN.md).
        style.animation_time = 0.0;
        style.scroll_animation = egui::style::ScrollAnimation::none();
        style.interaction.selectable_labels = false;

        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(SPACE_2, SPACE_2);
        spacing.button_padding = vec2(SPACE_3, 0.0);
        spacing.interact_size = vec2(CONTROL, CONTROL);
        spacing.menu_margin = Margin::same(SPACE_1 as i8);
        spacing.icon_width = 16.0;
        spacing.icon_width_inner = 10.0;

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.panel_fill = BG;
        visuals.window_fill = BG_RAISED;
        visuals.window_stroke = Stroke::new(1.0, LINE_STRONG);
        visuals.window_corner_radius = CornerRadius::same(RADIUS_LG);
        visuals.menu_corner_radius = CornerRadius::same(RADIUS);
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;
        visuals.extreme_bg_color = BG;
        visuals.faint_bg_color = BG_SIDE;
        visuals.weak_text_color = Some(TEXT_SOFT);
        visuals.hyperlink_color = TEXT_SOFT;
        visuals.selection.bg_fill = SELECTION;
        visuals.selection.stroke = Stroke::new(1.0, TEXT);
        visuals.text_cursor.stroke = Stroke::new(1.5, TEXT);
        // Disabled controls choose their own colors.
        visuals.disabled_alpha = 1.0;
        let widgets = &mut visuals.widgets;
        for (state, fill, stroke, text) in [
            (&mut widgets.noninteractive, BG, LINE, TEXT),
            (&mut widgets.inactive, BG_RAISED, LINE, TEXT),
            (&mut widgets.hovered, BG_HOVER, LINE, TEXT),
            (&mut widgets.active, BG_HOVER, FOCUS, TEXT),
            (&mut widgets.open, BG_HOVER, LINE_STRONG, TEXT),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, stroke);
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = CornerRadius::same(RADIUS);
            state.expansion = 0.0;
        }
    });
}

pub fn text(text: impl Into<String>, size: f32, weight: Weight, color: Color32) -> RichText {
    RichText::new(text).font(ui_font(size, weight)).color(color)
}

/// One line that ends in an ellipsis and shows the rest on hover.
pub fn line(ui: &mut Ui, content: impl Into<egui::WidgetText>) -> Response {
    ui.add(egui::Label::new(content).truncate())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toward {
    Right,
    Bottom,
}

/// A rounded rectangle that goes from one color to the other. It cannot have a stroke of its own.
pub fn gradient(
    ctx: &Context,
    rect: Rect,
    radius: impl Into<CornerRadius>,
    colors: Fade,
    toward: Toward,
) -> egui::epaint::RectShape {
    // Two texels, sampled from the center of one to the center of the other: the GPU blends the rest.
    let (size, uv) = match toward {
        Toward::Right => ([2, 1], [(0.25, 0.5), (0.75, 0.5)]),
        Toward::Bottom => ([1, 2], [(0.5, 0.25), (0.5, 0.75)]),
    };
    let id = Id::unique(("gradient", colors, toward));
    let texture = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let image = egui::ColorImage::new(size, colors.to_vec());
        let texture = ctx.load_texture("gradient", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let uv = Rect::from_min_max(uv[0].into(), uv[1].into());
    egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture.id(), uv)
}

pub fn focus_ring(ui: &Ui, rect: Rect, response: &Response) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, FOCUS);
        ui.painter().rect_stroke(rect.expand(1.0), RADIUS, stroke, StrokeKind::Outside);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Look {
    Primary,
    #[default]
    Plain,
    Danger,
    /// Part of a group, which draws the outline.
    Joined,
}

/// With text, with an icon, or both. `label` names the ones that have no text.
#[derive(Default)]
pub struct Button<'a> {
    text: &'a str,
    icon: Option<Icon>,
    label: &'a str,
    look: Look,
    pressed: Option<bool>,
}

impl<'a> Button<'a> {
    pub fn text(text: &'a str) -> Self {
        Self { text, label: text, ..Self::default() }
    }

    pub fn icon(icon: Icon, label: &'a str) -> Self {
        Self { icon: Some(icon), label, ..Self::default() }
    }

    /// A fuller name for screen readers than the text it shows.
    pub fn named(self, label: &'a str) -> Self {
        Self { label, ..self }
    }

    pub fn look(self, look: Look) -> Self {
        Self { look, ..self }
    }

    /// Makes it a toggle.
    pub fn pressed(self, pressed: bool) -> Self {
        Self { pressed: Some(pressed), ..self }
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let bare = self.text.is_empty();
        let font = ui_font(TEXT_MD, Weight::Medium);
        let galley = ui.painter().layout_no_wrap(self.text.to_owned(), font, Color32::PLACEHOLDER);
        let width = if bare { CONTROL } else { galley.size().x.ceil() + 2.0 * SPACE_3 };
        let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| match self.pressed {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, self.label),
            None => WidgetInfo::labeled(Role::Button, enabled, self.label),
        });

        let down = response.is_pointer_button_down_on();
        let over = response.hovered();
        let (fill, border, color) = match self.look {
            _ if !enabled && bare => (Color32::TRANSPARENT, Color32::TRANSPARENT, LINE_STRONG),
            Look::Joined if !enabled => (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT_OFF),
            _ if !enabled => (BG_SIDE, Color32::TRANSPARENT, TEXT_OFF),
            Look::Primary if over && !down => (PRIMARY_HOVER, Color32::TRANSPARENT, ON_PRIMARY),
            Look::Primary => (PRIMARY, Color32::TRANSPARENT, ON_PRIMARY),
            Look::Danger if over && !down => (ALERT_WORD, ALERT, TEXT),
            Look::Danger => (ALERT_FILL, ALERT, TEXT),
            Look::Joined if down => (LINE, Color32::TRANSPARENT, TEXT),
            Look::Joined if self.pressed == Some(true) => (BG_HOVER, LINE_STRONG, TEXT),
            Look::Joined if over => (BG_HOVER, Color32::TRANSPARENT, TEXT),
            Look::Joined if self.pressed == Some(false) => {
                (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT_SOFT)
            }
            Look::Joined => (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT),
            Look::Plain if down => (LINE, LINE, TEXT),
            Look::Plain if over => (BG_HOVER, if bare { Color32::TRANSPARENT } else { LINE }, TEXT),
            Look::Plain if self.pressed == Some(true) => (BG_RAISED, LINE_STRONG, TEXT),
            Look::Plain if bare => (Color32::TRANSPARENT, Color32::TRANSPARENT, TEXT_SOFT),
            Look::Plain => (BG_RAISED, LINE, TEXT),
        };
        if ui.is_rect_visible(rect) {
            ui.painter().rect(rect, RADIUS, fill, Stroke::new(1.0, border), StrokeKind::Inside);
            if let Some(icon) = self.icon {
                paint_icon(ui, icon, rect.center(), 18.0, color);
            }
            let at = Align2::CENTER_CENTER.align_size_within_rect(galley.size(), rect).min;
            ui.painter().galley(at, galley, color);
            focus_ring(ui, rect, &response);
        }
        if bare { response.on_hover_text(self.label).on_disabled_hover_text(self.label) } else { response }
    }
}

/// Buttons that look `Joined` under one outline, with a rule between each. `content` draws them from the
/// right edge and returns their places.
pub fn group<const N: usize>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> [Rect; N]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let back = ui.painter().add(egui::Shape::Noop);
        let places = content(ui);
        let all = places.iter().copied().reduce(Rect::union).unwrap_or(Rect::NOTHING);
        let edge = Stroke::new(1.0, LINE);
        let outline = egui::epaint::RectShape::new(all, RADIUS, BG_RAISED, edge, StrokeKind::Inside);
        ui.painter().set(back, outline);
        for place in places.iter().filter(|place| place.left() > all.left()) {
            ui.painter().vline(place.left(), all.shrink(1.0).y_range(), edge);
        }
    });
}

/// Text that acts, without the weight of a button.
pub fn link(ui: &mut Ui, text: &str, label: &str) -> Response {
    let format = |color| TextFormat {
        font_id: ui_font(TEXT_SM, Weight::Regular),
        color,
        underline: Stroke::new(1.0, color),
        ..Default::default()
    };
    let galley = ui.painter().layout_job(LayoutJob::simple_format(text.into(), format(Color32::PLACEHOLDER)));
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    ui.painter().galley(rect.min, galley, if response.hovered() { TEXT } else { TEXT_SOFT });
    focus_ring(ui, rect, &response);
    response
}

pub struct Question<A> {
    pub title: String,
    pub body: String,
    pub confirm: &'static str,
    pub danger: bool,
    /// What confirming does.
    pub action: A,
}

/// Asks, and returns the action once it is confirmed.
pub fn confirm<A>(ctx: &Context, question: &mut Option<Question<A>>) -> Option<A> {
    let asked = question.as_ref()?;
    let (mut accepted, mut dismissed) = (false, false);
    let response = modal(ctx, "question", 392.0, |ui, opened| {
        ui.label(text(&asked.title, TEXT_LG, Weight::Semibold, TEXT));
        ui.label(text(&asked.body, TEXT_MD, Weight::Regular, TEXT_SOFT));
        ui.add_space(SPACE_4);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let look = if asked.danger { Look::Danger } else { Look::Primary };
            accepted = ui.add(Button::text(asked.confirm).look(look)).clicked();
            let back = ui.add(Button::text("Voltar"));
            dismissed = back.clicked();
            // The keyboard starts at the safe answer.
            if opened {
                back.request_focus();
            }
        });
    });
    if accepted {
        return question.take().map(|q| q.action);
    }
    if dismissed || response {
        *question = None;
    }
    None
}

/// A question answered with a line of text.
pub struct Prompt<A> {
    pub title: &'static str,
    pub body: String,
    pub label: &'static str,
    pub confirm: &'static str,
    /// It cannot be left empty.
    pub required: bool,
    pub value: String,
    /// What the answer is for.
    pub action: A,
}

/// Asks, and returns the action and the answer once it is confirmed.
pub fn prompt<A>(ctx: &Context, prompt: &mut Option<Prompt<A>>) -> Option<(A, String)> {
    let asked = prompt.as_mut()?;
    let (mut accepted, mut dismissed) = (false, false);
    let left = modal(ctx, "prompt", 392.0, |ui, opened| {
        ui.label(text(asked.title, TEXT_LG, Weight::Semibold, TEXT));
        ui.label(text(&asked.body, TEXT_MD, Weight::Regular, TEXT_SOFT));
        ui.add_space(SPACE_2);
        ui.label(text(asked.label, TEXT_SM, Weight::Medium, TEXT_SOFT));
        let width = ui.available_width();
        let answer = field(ui, &mut asked.value, asked.label, "", width);
        if opened {
            answer.request_focus();
        }
        let ready = !asked.required || !asked.value.trim().is_empty();
        let entered = answer.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(SPACE_4);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let confirm = Button::text(asked.confirm).look(Look::Primary);
            let clicked = ui.add_enabled_ui(ready, |ui| ui.add(confirm).clicked()).inner;
            accepted = clicked || (entered && ready);
            dismissed = ui.add(Button::text("Voltar")).clicked();
        });
    });
    if accepted {
        return prompt.take().map(|p| (p.action, p.value.trim().to_owned()));
    }
    if dismissed || left {
        *prompt = None;
    }
    None
}

/// A line of text. `label` is its name for screen readers.
pub fn field(ui: &mut Ui, value: &mut String, label: &str, hint: &str, width: f32) -> Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        for state in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered] {
            state.bg_stroke = Stroke::new(1.0, LINE_STRONG);
        }
        visuals.selection.stroke = Stroke::new(2.0, FOCUS);
        let field = TextEdit::singleline(value)
            .hint_text(text(hint, TEXT_MD, Weight::Regular, TEXT_SOFT))
            .margin(Margin::symmetric(SPACE_3 as i8, 0))
            .min_size(vec2(width, CONTROL))
            .align(Align2::LEFT_CENTER);
        let response = ui.add_sized(vec2(width, CONTROL), field);
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label));
        response
    })
    .inner
}

/// A dialog over everything. `content` learns whether it has just opened, to place the focus.
/// Returns whether it was dismissed with Esc or a click outside.
pub fn modal(ctx: &Context, name: &str, width: f32, content: impl FnOnce(&mut Ui, bool)) -> bool {
    let id = Id::unique(name);
    // Rare enough to earn an entrance: 200 ms, strong ease-out, opacity only.
    let (now, frame) = (ctx.input(|i| i.time), ctx.cumulative_frame_nr());
    let shown = ctx.data(|data| data.get_temp::<(u64, f64)>(id)).filter(|(last, _)| last + 1 >= frame);
    let started = shown.map_or(now, |(_, started)| started);
    ctx.data_mut(|data| data.insert_temp(id, (frame, started)));
    let progress = ((now - started) / 0.2).clamp(0.0, 1.0) as f32;
    if progress < 1.0 {
        ctx.request_repaint();
    }
    let opacity = 1.0 - (1.0 - progress).powi(4);
    let frame = Frame::new()
        .fill(BG_RAISED)
        .stroke(Stroke::new(1.0, LINE_STRONG))
        .corner_radius(RADIUS_LG)
        .inner_margin(SPACE_6);
    Modal::new(id)
        .backdrop_color(BG.gamma_multiply(0.7))
        .frame(frame.multiply_with_opacity(opacity))
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            ui.set_width(width);
            content(ui, shown.is_none());
        })
        .should_close()
}

/// The title of a wide dialog, and its way out.
pub fn modal_head(ui: &mut Ui, title: &str, opened: bool) -> bool {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = ui.add(Button::text("Fechar"));
            if opened {
                close.request_focus();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                line(ui, text(title, TEXT_LG, Weight::Semibold, TEXT));
            });
            close.clicked()
        })
        .inner
    })
    .inner
}

pub fn select<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    width: f32,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let shown = options.iter().find(|(v, _)| v == value).map_or("", |(_, text)| text);
    let before = *value;
    let response = ComboBox::from_id_salt(label)
        .width(width)
        .selected_text(shown)
        .icon(|ui, rect, _, _| paint_icon(ui, icon!("chevron-down"), rect.center(), 18.0, TEXT_SOFT))
        .show_ui(ui, |ui| {
            // The option in use is not selected text.
            ui.visuals_mut().selection.bg_fill = LINE;
            for (option, text) in options {
                ui.selectable_value(value, *option, *text);
            }
        })
        .response;
    let name = format!("{label}: {shown}");
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, &name));
    response.on_hover_text(label);
    before != *value
}

/// A button that opens a panel under it. Returns the button.
pub fn popover(ui: &mut Ui, icon: Icon, label: &str, stays: bool, content: impl FnOnce(&mut Ui)) -> Response {
    let button = ui.add(Button::icon(icon, label));
    let behavior =
        if stays { PopupCloseBehavior::CloseOnClickOutside } else { PopupCloseBehavior::CloseOnClick };
    // Without the menu style, which hides the borders of the controls inside.
    let popup = Popup::menu(&button).style(egui::style::StyleModifier::default());
    popup.gap(SPACE_1).close_behavior(behavior).accessible_name(label).show(|ui| {
        ui.set_min_width(220.0);
        content(ui);
    });
    button
}

pub fn menu_item(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| {
        let color = if enabled { TEXT } else { TEXT_OFF };
        let galley = ui.painter().layout_no_wrap(text.into(), ui_font(TEXT_MD, Weight::Regular), color);
        // While the menu finds its size, each item only asks for its own.
        let room = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
        let width = room.max(galley.size().x + 2.0 * SPACE_3);
        let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, enabled, text));
        if enabled && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(rect, 4.0, BG_HOVER);
        }
        let y = rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(egui::pos2(rect.left() + SPACE_3, y), galley, color);
        focus_ring(ui, rect.shrink(2.0), &response);
        response
    })
    .inner
}

pub fn checkbox(ui: &mut Ui, value: &mut bool, name: &str) {
    ui.horizontal(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered] {
            state.bg_fill = BG;
            state.bg_stroke = Stroke::new(1.0, LINE_STRONG);
        }
        ui.add_space(SPACE_3);
        ui.checkbox(value, text(name, TEXT_MD, Weight::Regular, TEXT));
        ui.add_space(SPACE_3);
    });
}

/// A band across the page, `height` tall inside its margins. The content comes from the right.
pub fn strip(ui: &mut Ui, height: f32, border: Color32, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(BG_RAISED)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(RADIUS)
        .inner_margin(Margin::symmetric(SPACE_4 as i8, SPACE_3 as i8))
        .show(ui, |ui| {
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), content);
        });
}

/// A failure the user can dismiss. Returns `true` when they do.
pub fn failure(ui: &mut Ui, message: &str) -> bool {
    let mut dismissed = false;
    strip_text(ui, ALERT, message, |ui| dismissed = ui.add(Button::text("Fechar aviso")).clicked());
    dismissed
}

/// Text on the left, as many lines as it needs, and actions on the right.
pub fn strip_text(ui: &mut Ui, border: Color32, message: &str, actions: impl FnOnce(&mut Ui)) {
    let galley = ui.painter().layout(
        message.to_owned(),
        ui_font(TEXT_MD, Weight::Regular),
        TEXT,
        (ui.available_width() - 260.0).max(200.0),
    );
    strip(ui, galley.size().y.max(CONTROL), border, |ui| {
        actions(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(egui::Label::new(message).wrap().selectable(true));
        });
    });
}
