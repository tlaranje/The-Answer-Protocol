use eframe::egui::*;

// Palette

pub const APP_BACKGROUND: Color32 = Color32::from_rgb(14, 20, 24);

pub const PANEL_BACKGROUND: Color32 = Color32::from_rgb(20, 30, 36);

pub const PANEL_BACKGROUND_ALTERNATE: Color32 = Color32::from_rgb(26, 38, 45);

pub const ACCENT_HIGHLIGHT: Color32 = Color32::from_rgb(64, 224, 235);

pub const ACCENT_HIGHLIGHT_SECONDARY: Color32 = Color32::from_rgb(20, 120, 135);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(214, 236, 238);

pub const TEXT_SECONDARY_MUTED: Color32 = Color32::from_rgb(128, 158, 163);

pub const STATUS_SUCCESS: Color32 = Color32::from_rgb(96, 214, 180);

pub const STATUS_DANGER: Color32 = Color32::from_rgb(232, 92, 108);

pub const PROTOCOL_LOG_TEXT: Color32 = Color32::from_rgb(110, 200, 214);

//Button
pub fn render_bordered_button(
    ui: &mut Ui,
    text: &str,
    width: impl Into<Option<f32>>,
    height: impl Into<Option<f32>>,
    font_size: impl Into<Option<f32>>,
) -> Response {
    let width = width.into().unwrap_or(130.0);
    let height = height.into().unwrap_or(30.0);
    let font_size = font_size.into().unwrap_or(16.0);

    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    let (stroke_color, stroke_width) = if response.is_pointer_button_down_on() {
        (ACCENT_HIGHLIGHT, 2.0)
    } else if response.hovered() {
        (ACCENT_HIGHLIGHT_SECONDARY, 1.5)
    } else {
        (ACCENT_HIGHLIGHT_SECONDARY.gamma_multiply(0.5), 1.0)
    };

    if ui.is_rect_visible(rect) {
        let radius = CornerRadius::same(6);

        ui.painter()
            .rect_filled(rect, radius, Color32::from_gray(60));
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(stroke_width, stroke_color),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(font_size),
            TEXT_PRIMARY,
        );
    }

    response
}

pub fn styled_button(ui: &mut Ui, text: &str, width: Option<f32>, height: Option<f32>) -> Response {
    let font_id = FontId::proportional(14.0);
    let padding_x = 10.0;

    // mede a largura do texto quando width não é fornecida
    let text_width = width.unwrap_or_else(|| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(text.to_string(), font_id.clone(), TEXT_PRIMARY)
                .size()
                .x
        }) + padding_x * 2.0
    });

    let desired_size = vec2(text_width, height.unwrap_or(24.0));

    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if response.is_pointer_button_down_on() {
            PANEL_BACKGROUND.gamma_multiply(1.3)
        } else if response.hovered() {
            PANEL_BACKGROUND.gamma_multiply(1.15)
        } else {
            PANEL_BACKGROUND
        };

        let stroke_color = if response.hovered() {
            ACCENT_HIGHLIGHT_SECONDARY
        } else {
            ACCENT_HIGHLIGHT_SECONDARY.gamma_multiply(0.5)
        };

        ui.painter().rect(
            rect,
            6.0,
            bg,
            Stroke::new(1.0, stroke_color),
            StrokeKind::Inside,
        );

        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            font_id,
            TEXT_PRIMARY,
        );
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    response
}

pub fn button_with_popup(
    ui: &mut Ui,
    id: &str,
    text: &str,
    open: &mut bool,
    window_pos: &mut Option<Pos2>,
    window_id: &mut Option<String>,
    content: impl FnOnce(&mut Ui),
) -> Response {
    let response = ui.button(text);

    if response.clicked() {
        *open = !*open;
        *window_pos = Some(response.rect.left_bottom());
        *window_id = Some(id.to_string());
    }

    if *open && window_id.as_deref() == Some(id) {
        let mut still_open = *open;

        let mut window = Window::new(id)
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .open(&mut still_open);

        if let Some(pos) = *window_pos {
            window = window.current_pos(pos);
        }

        let popup_response = window.show(ui.ctx(), |ui| {
            content(ui);
        });

        let popup_hovered = popup_response
            .as_ref()
            .is_some_and(|popup| popup.response.hovered());
        *open = still_open && (response.hovered() || popup_hovered);
    }

    response
}

// Panel
#[derive(Default, Clone, Copy)]
pub struct PanelOptions {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min_height: Option<f32>,
    pub corner_radius: Option<u8>,
    pub inner_margin_x: Option<i8>,
    pub inner_margin_y: Option<i8>,
    pub outer_margin_x: Option<i8>,
    pub outer_margin_y: Option<i8>,
    pub transparent: Option<bool>,
}

pub fn create_panel_frame(
    ui: &mut Ui,
    options: PanelOptions,
    add_contents: impl FnOnce(&mut Ui),
) -> Rect {
    let corner_radius = options.corner_radius.unwrap_or(8);
    let inner_x = options.inner_margin_x.unwrap_or(10).max(0) as f32;
    let inner_y = options.inner_margin_y.unwrap_or(8).max(0) as f32;
    let outer_x = options.outer_margin_x.unwrap_or(4).max(0) as f32;
    let outer_y = options.outer_margin_y.unwrap_or(4).max(0) as f32;
    let transparent = options.transparent.unwrap_or(false);

    match (options.width, options.height) {
        (Some(w), Some(h)) => {
            let size = vec2(w, h);

            let (rect, _) =
                ui.allocate_exact_size(size + vec2(outer_x * 2.0, outer_y * 2.0), Sense::hover());

            let panel_rect = rect.shrink2(vec2(outer_x, outer_y));

            if !transparent {
                ui.painter().rect_filled(
                    panel_rect,
                    CornerRadius::same(corner_radius),
                    PANEL_BACKGROUND,
                );

                ui.painter().rect_stroke(
                    panel_rect,
                    CornerRadius::same(corner_radius),
                    Stroke::new(1.0, ACCENT_HIGHLIGHT_SECONDARY.gamma_multiply(0.5)),
                    StrokeKind::Inside,
                );
            }

            let content_rect = panel_rect.shrink2(vec2(inner_x, inner_y));

            let mut child_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(Layout::top_down(Align::Min)),
            );

            add_contents(&mut child_ui);

            panel_rect
        }

        _ => {
            let inner_frame = if transparent {
                Frame {
                    inner_margin: Margin::symmetric(inner_x as i8, inner_y as i8),
                    outer_margin: Margin::symmetric(outer_x as i8, outer_y as i8),
                    corner_radius: CornerRadius::ZERO,
                    shadow: Shadow::NONE,
                    fill: Color32::TRANSPARENT,
                    stroke: Stroke::NONE,
                }
            } else {
                Frame {
                    inner_margin: Margin::symmetric(inner_x as i8, inner_y as i8),
                    outer_margin: Margin::symmetric(outer_x as i8, outer_y as i8),
                    corner_radius: CornerRadius::same(corner_radius),
                    shadow: Shadow::NONE,
                    fill: PANEL_BACKGROUND,
                    stroke: Stroke::new(1.0, ACCENT_HIGHLIGHT_SECONDARY.gamma_multiply(0.5)),
                }
            };

            let inner = inner_frame.show(ui, |ui| {
                if let Some(w) = options.width {
                    ui.set_min_width(w);
                    ui.set_max_width(w);
                }
                if let Some(h) = options.min_height {
                    ui.set_min_height(h);
                }
                if let Some(h) = options.height {
                    ui.set_max_height(h);
                }

                add_contents(ui);
            });

            inner.response.rect
        }
    }
}

pub fn render_clickable_frame(
    ui: &mut Ui,
    width: Option<f32>,
    height: Option<f32>,
    mut content: impl FnMut(&mut Ui),
) -> Response {
    let (final_w, final_h) = match (width, height) {
        (Some(w), Some(h)) => (w, h),
        _ => {
            const LARGE: f32 = 10_000.0;

            let max_w = width.unwrap_or_else(|| ui.available_width().clamp(1.0, LARGE).max(1.0));
            let max_h = height.unwrap_or(LARGE);

            let max_rect = Rect::from_min_size(ui.next_widget_position(), vec2(max_w, max_h));

            let mut measure_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(max_rect)
                    .layout(*ui.layout())
                    .invisible(),
            );

            content(&mut measure_ui);
            let measured = measure_ui.min_rect().size();

            (width.unwrap_or(measured.x), height.unwrap_or(measured.y))
        }
    };

    let size = vec2(final_w, final_h);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

    let btn = Button::new("").frame(false).sense(Sense::click());
    let response = ui.put(rect, btn);

    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        content(ui);
    });

    response
}

// Section title
pub fn render_section_title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .color(ACCENT_HIGHLIGHT)
            .strong()
            .size(15.0),
    );
}

// Apply Theme
pub fn apply_theme(ctx: &Context) {
    ctx.style_mut_of(Theme::Dark, |style| {
        //Theme
        style.visuals.dark_mode = true;
        style.visuals.window_fill = APP_BACKGROUND;
        style.visuals.panel_fill = APP_BACKGROUND;
        style.visuals.override_text_color = Some(TEXT_PRIMARY);

        // Non-interactive widgets
        style.visuals.widgets.noninteractive.bg_fill = PANEL_BACKGROUND;
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY_MUTED);

        // Inactive
        style.visuals.widgets.inactive.bg_fill = PANEL_BACKGROUND_ALTERNATE;

        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

        // Hovered
        style.visuals.widgets.hovered.bg_fill = ACCENT_HIGHLIGHT_SECONDARY;
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_HIGHLIGHT);

        // Active
        style.visuals.widgets.active.bg_fill = ACCENT_HIGHLIGHT;
        style.visuals.widgets.active.corner_radius = CornerRadius::same(6);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, APP_BACKGROUND);

        // Selection
        style.visuals.selection.bg_fill = ACCENT_HIGHLIGHT_SECONDARY;
        style.visuals.selection.stroke = Stroke::new(1.0, ACCENT_HIGHLIGHT);

        // Spacing
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.window_margin = Margin::same(10);
    });
}
