//! Theme palette, typography setup, and reusable macOS-style egui widgets.

use std::sync::Arc;

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Shape, Stroke, Ui,
};

pub const ACCENT: Color32 = Color32::from_rgb(0x0A, 0x7A, 0xFF);
pub const GREEN: Color32 = Color32::from_rgb(0x30, 0xB0, 0x50);
pub const RED: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);

pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub line: Color32,
    pub text: Color32,
    pub sub: Color32,
    pub track: Color32,
    pub accent_soft: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            card: Color32::from_rgb(0x2C, 0x2C, 0x2E),
            line: Color32::from_rgb(0x3A, 0x3A, 0x3C),
            text: Color32::from_rgb(0xF2, 0xF2, 0xF7),
            sub: Color32::from_rgb(0x98, 0x98, 0x9F),
            track: Color32::from_rgb(0x3A, 0x3A, 0x3C),
            accent_soft: Color32::from_rgba_unmultiplied(0x0A, 0x7A, 0xFF, 40),
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xF2, 0xF2, 0xF7),
            card: Color32::WHITE,
            line: Color32::from_rgb(0xE0, 0xE0, 0xE6),
            text: Color32::from_rgb(0x1C, 0x1C, 0x1E),
            sub: Color32::from_rgb(0x6E, 0x6E, 0x73),
            track: Color32::from_rgb(0xE3, 0xE3, 0xE8),
            accent_soft: Color32::from_rgba_unmultiplied(0x0A, 0x7A, 0xFF, 22),
        }
    }
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/AppleSDGothicNeo.ttc") {
        // Face 0 = Regular, face 4 = SemiBold.
        let mut regular = egui::FontData::from_owned(bytes.clone());
        regular.index = 0;
        let mut bold = egui::FontData::from_owned(bytes);
        bold.index = 4;
        fonts.font_data.insert("sd-regular".into(), Arc::new(regular));
        fonts.font_data.insert("sd-bold".into(), Arc::new(bold));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "sd-regular".into());
        fonts.families.entry(FontFamily::Monospace).or_default().push("sd-regular".into());
        let mut bold_family = vec!["sd-bold".to_string()];
        bold_family.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
        fonts.families.insert(FontFamily::Name("bold".into()), bold_family);
    } else {
        let p = fonts.families[&FontFamily::Proportional].clone();
        fonts.families.insert(FontFamily::Name("bold".into()), p);
    }
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.hyperlink_color = ACCENT;
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
    });
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn card(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
}

pub fn section_title(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).font(bold(13.0)).color(pal.text));
}

pub fn divider(ui: &mut Ui, pal: &Palette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, pal.line));
}

pub fn app_icon(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    let top = Color32::from_rgb(0x4F, 0xA8, 0xFF);
    let bottom = Color32::from_rgb(0x0A, 0x5C, 0xE0);
    p.rect_filled(rect, CornerRadius::same((size * 0.24) as u8), bottom);
    let mesh_rect = rect.shrink(0.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(mesh_rect.left_top(), top);
    mesh.colored_vertex(mesh_rect.right_top(), top);
    mesh.colored_vertex(mesh_rect.left_bottom(), bottom);
    mesh.colored_vertex(mesh_rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    let clip = ui.painter().with_clip_rect(rect.shrink(size * 0.07));
    clip.add(Shape::mesh(mesh));
    let cx = rect.center().x;
    for i in 0..5 {
        let y = rect.top() + size * 0.18 + i as f32 * size * 0.11;
        let (x0, x1) = if i % 2 == 0 { (cx - size * 0.12, cx) } else { (cx, cx + size * 0.12) };
        p.rect_filled(Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + size * 0.06)), 1.0, Color32::WHITE);
    }
    let pull = Rect::from_center_size(Pos2::new(cx, rect.top() + size * 0.78), vec2(size * 0.22, size * 0.2));
    p.rect_filled(pull, CornerRadius::same(3), Color32::WHITE);
}

pub fn drop_zone(ui: &mut Ui, pal: &Palette, hovering: bool, title: &str, sub: &str) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 150.0), Sense::click());
    let active = hovering || resp.hovered();
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(16), if active { pal.accent_soft } else { pal.card });
    let border = if active { ACCENT } else { pal.sub.gamma_multiply(0.6) };
    let r = rect.shrink(1.0);
    let pts = rounded_rect_points(r, 16.0);
    p.extend(Shape::dashed_line(&pts, Stroke::new(1.5, border), 7.0, 5.0));
    let c = Pos2::new(rect.center().x, rect.top() + 50.0);
    p.circle_filled(c, 26.0, if active { ACCENT } else { pal.accent_soft });
    let fg = if active { Color32::WHITE } else { ACCENT };
    let s = Stroke::new(2.6, fg);
    p.line_segment([c + vec2(0.0, -12.0), c + vec2(0.0, 6.0)], s);
    p.line_segment([c + vec2(-7.0, -1.0), c + vec2(0.0, 6.0)], s);
    p.line_segment([c + vec2(7.0, -1.0), c + vec2(0.0, 6.0)], s);
    p.line_segment([c + vec2(-11.0, 12.0), c + vec2(11.0, 12.0)], s);
    p.text(rect.center_top() + vec2(0.0, 94.0), Align2::CENTER_CENTER, title, bold(15.0), pal.text);
    p.text(rect.center_top() + vec2(0.0, 119.0), Align2::CENTER_CENTER, sub, FontId::proportional(12.5), ACCENT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn rounded_rect_points(r: Rect, radius: f32) -> Vec<Pos2> {
    let mut pts = Vec::new();
    let corners = [
        (Pos2::new(r.right() - radius, r.top() + radius), -90.0f32),
        (Pos2::new(r.right() - radius, r.bottom() - radius), 0.0),
        (Pos2::new(r.left() + radius, r.bottom() - radius), 90.0),
        (Pos2::new(r.left() + radius, r.top() + radius), 180.0),
    ];
    for (center, start) in corners {
        for step in 0..=8 {
            let a = (start + step as f32 * 90.0 / 8.0).to_radians();
            pts.push(center + vec2(a.cos(), a.sin()) * radius);
        }
    }
    pts.push(pts[0]);
    pts
}

pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    pal: &Palette,
    items: &[(T, &str)],
    value: &mut T,
    height: f32,
    size: f32,
) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), pal.track);
    let n = items.len() as f32;
    let seg_w = (rect.width() - 4.0) / n;
    for (i, (item, label)) in items.iter().enumerate() {
        let seg = Rect::from_min_size(rect.min + vec2(2.0 + i as f32 * seg_w, 2.0), vec2(seg_w, height - 4.0));
        let resp = ui.interact(seg, ui.scope_id().with(("seg", i, label)), Sense::click());
        let selected = *item == *value;
        if selected {
            ui.painter().rect_filled(seg.translate(vec2(0.0, 0.5)), CornerRadius::same(7), Color32::from_black_alpha(18));
            ui.painter().rect_filled(seg, CornerRadius::same(7), pal.card);
        } else if resp.hovered() {
            ui.painter().rect_filled(seg, CornerRadius::same(7), pal.card.gamma_multiply(0.4));
        }
        let font = if selected { bold(size) } else { FontId::proportional(size) };
        let color = if selected { pal.text } else { pal.sub };
        ui.painter().text(seg.center(), Align2::CENTER_CENTER, *label, font, color);
        if resp.clicked() {
            *value = *item;
        }
    }
}

pub fn chip(ui: &mut Ui, pal: &Palette, text: &str, selected: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), bold(12.5), Color32::WHITE);
    let size = vec2(galley.size().x + 24.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, stroke, color) = if selected {
        (ACCENT, ACCENT, Color32::WHITE)
    } else if resp.hovered() {
        (pal.accent_soft, ACCENT, pal.text)
    } else {
        (pal.card, pal.line, pal.text)
    };
    ui.painter().rect(rect, CornerRadius::same(14), fill, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, bold(12.5), color);
    resp
}

pub fn badge(ui: &mut Ui, pal: &Palette, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(11.5), pal.sub);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(11), pal.track);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(11.5), pal.sub);
}

pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(bold(13.0)).color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 30.0)),
    )
}

pub fn secondary_button(ui: &mut Ui, pal: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(ACCENT))
            .fill(pal.track)
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(0.0, 30.0)),
    )
}

pub fn progress_bar(ui: &mut Ui, pal: &Palette, fraction: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(40.0), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(3), pal.track);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, CornerRadius::same(3), ACCENT);
}

pub fn toggle(ui: &mut Ui, pal: &Palette, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let bg = if *on { GREEN } else { pal.track };
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    let x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    let knob = Pos2::new(x, rect.center().y);
    ui.painter().circle_filled(knob + vec2(0.0, 0.8), 10.0, Color32::from_black_alpha(30));
    ui.painter().circle_filled(knob, 10.0, Color32::WHITE);
    resp
}

pub fn toggle_row(ui: &mut Ui, pal: &Palette, title: &str, sub: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        let text_w = ui.available_width() - 52.0;
        ui.allocate_ui_with_layout(vec2(text_w, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(title).size(13.5));
            if !sub.is_empty() {
                ui.add(egui::Label::new(RichText::new(sub).size(11.5).color(pal.sub)).wrap());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            toggle(ui, pal, on);
        });
    });
}
