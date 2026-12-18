//! Custom painted, animated widgets: knobs, meters, oscilloscope, envelope
//! graph, pill toggles and the play button.

use std::f32::consts::PI;

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

pub const ACCENT: Color32 = Color32::from_rgb(46, 230, 197);
pub const BG_CARD: Color32 = Color32::from_rgb(22, 24, 31);
pub const BG_SUNK: Color32 = Color32::from_rgb(17, 19, 25);
pub const BG_DEEP: Color32 = Color32::from_rgb(10, 11, 14);
pub const LINE: Color32 = Color32::from_rgb(40, 44, 56);
pub const TEXT_DIM: Color32 = Color32::from_rgb(138, 145, 162);

/// Mix two opaque colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

fn arc(painter: &egui::Painter, c: Pos2, r: f32, a0: f32, a1: f32, stroke: Stroke) {
    let n = ((a1 - a0).abs() * r / 3.0).ceil().max(2.0) as usize;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

pub struct Knob<'a> {
    pub label: &'a str,
    pub value_text: String,
    pub color: Color32,
    pub default: f32,
    /// Value range -1..1 with the arc drawn from the centre.
    pub bipolar: bool,
    pub size: f32,
    /// Snap to this many positions (choice parameters).
    pub steps: Option<usize>,
    /// Small tag above the knob, e.g. which DDJ knob controls it.
    pub badge: Option<&'a str>,
    /// Highlighted as the target of the right jog wheel.
    pub focused: bool,
}

impl<'a> Knob<'a> {
    pub fn new(label: &'a str, value_text: String, color: Color32) -> Self {
        Self {
            label,
            value_text,
            color,
            default: 0.0,
            bipolar: false,
            size: 40.0,
            steps: None,
            badge: None,
            focused: false,
        }
    }
    pub fn focused(mut self, f: bool) -> Self {
        self.focused = f;
        self
    }
    pub fn default(mut self, d: f32) -> Self {
        self.default = d;
        self
    }
    pub fn bipolar(mut self) -> Self {
        self.bipolar = true;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn steps(mut self, n: Option<usize>) -> Self {
        self.steps = n;
        self
    }
    pub fn badge(mut self, b: Option<&'a str>) -> Self {
        self.badge = b;
        self
    }
}

/// Rotary knob: drag up/right to increase (Shift = fine), double-click resets.
pub fn knob(ui: &mut Ui, value: &mut f32, k: Knob<'_>) -> Response {
    let w = k.size.max(66.0);
    // A small row on top holds the badge (which DDJ control moves this knob).
    let badge_h = 11.0;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, badge_h + k.size + 30.0), Sense::click_and_drag());
    let id = resp.id;
    let to_t = |v: f32| if k.bipolar { (v + 1.0) * 0.5 } else { v };
    let from_t = |t: f32| if k.bipolar { t * 2.0 - 1.0 } else { t };
    let mut t = to_t(*value).clamp(0.0, 1.0);

    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(id, t));
    }
    if resp.dragged() {
        let d = resp.drag_delta();
        let speed = if ui.input(|i| i.modifiers.shift) { 0.0015 } else { 0.006 };
        let raw: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(t);
        let raw = (raw + (d.x - d.y) * speed).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, raw));
        let snapped = match k.steps {
            Some(n) if n > 1 => (raw * (n - 1) as f32).round() / (n - 1) as f32,
            _ => raw,
        };
        if (snapped - t).abs() > f32::EPSILON {
            t = snapped;
            *value = from_t(t);
            resp.mark_changed();
        }
    }
    if resp.double_clicked() {
        *value = k.default;
        t = to_t(k.default);
        resp.mark_changed();
    }

    let ctx = ui.ctx().clone();
    let shown = ctx.animate_value_with_time(id.with("shown"), t, 0.10);
    let hot = ctx.animate_bool_with_time(id.with("hot"), resp.hovered() || resp.dragged(), 0.15);
    let painter = ui.painter();
    let c = pos2(rect.center().x, rect.top() + badge_h + k.size * 0.5);
    let r = k.size * 0.5 - 2.0;
    let (a0, a1) = (PI * 0.75, PI * 2.25);

    let focus = ctx.animate_bool_with_time(id.with("focus"), k.focused, 0.18);
    if focus > 0.01 {
        // Jog target: soft halo plus a bright ring that grows in.
        painter.circle_filled(c, r + 8.0 * focus, k.color.gamma_multiply(0.14 * focus));
        painter.circle_stroke(c, r + 3.5 * focus, Stroke::new(2.0, mix(k.color, Color32::WHITE, 0.55).gamma_multiply(focus)));
    }
    if hot > 0.01 {
        painter.circle_filled(c, r + 4.0, k.color.gamma_multiply(0.10 * hot));
    }
    painter.circle_filled(c, r, Color32::from_rgb(29, 32, 41));
    painter.circle_stroke(c, r, Stroke::new(1.0, Color32::from_rgb(50, 55, 68)));
    let ring = r - 5.0;
    arc(painter, c, ring, a0, a1, Stroke::new(3.0, Color32::from_rgb(46, 50, 62)));
    let ang = a0 + (a1 - a0) * shown;
    let from = if k.bipolar { PI * 1.5 } else { a0 };
    if (ang - from).abs() > 0.01 {
        arc(painter, c, ring, from, ang, Stroke::new(7.0, k.color.gamma_multiply(0.18 + 0.2 * hot)));
        arc(painter, c, ring, from, ang, Stroke::new(3.0, k.color));
    }
    painter.circle_filled(c, r * 0.52, Color32::from_rgb(40, 44, 56));
    let dir = vec2(ang.cos(), ang.sin());
    painter.line_segment([c + dir * (r * 0.15), c + dir * (r * 0.5)], Stroke::new(2.5, Color32::WHITE));
    painter.circle_filled(c + dir * ring, 2.5 + hot, Color32::WHITE);

    let label_color = mix(TEXT_DIM, Color32::WHITE, hot.max(focus));
    let text_top = rect.top() + badge_h + k.size;
    painter.text(pos2(c.x, text_top + 5.0), Align2::CENTER_TOP, k.label, FontId::proportional(11.0), label_color);
    let value_color = mix(Color32::from_rgb(98, 104, 120), k.color, 0.35 + 0.65 * hot);
    painter.text(pos2(c.x, text_top + 18.0), Align2::CENTER_TOP, &k.value_text, FontId::proportional(10.0), value_color);
    if let Some(b) = k.badge {
        let galley = painter.layout_no_wrap(b.to_string(), FontId::proportional(8.5), Color32::from_rgb(12, 12, 16));
        let tag = Rect::from_center_size(pos2(c.x, rect.top() + 5.0), galley.size() + vec2(8.0, 1.0));
        painter.rect_filled(tag, 4.0, k.color.gamma_multiply(0.85));
        painter.galley(tag.center() - galley.size() * 0.5, galley, Color32::from_rgb(12, 12, 16));
    }
    resp
}

fn meter_color(frac: f32) -> Color32 {
    if frac < 0.65 {
        Color32::from_rgb(80, 220, 140)
    } else if frac < 0.88 {
        Color32::from_rgb(255, 205, 80)
    } else {
        Color32::from_rgb(255, 80, 90)
    }
}

/// Vertical segmented level meter.
pub fn vmeter(painter: &egui::Painter, rect: Rect, level: f32) {
    painter.rect_filled(rect, 2.0, BG_DEEP);
    let seg = 3.0;
    let n = ((rect.height() + 1.0) / (seg + 1.0)).floor().max(1.0) as usize;
    let lit = (level.clamp(0.0, 1.0) * n as f32).round() as usize;
    for i in 0..lit {
        let y = rect.bottom() - (i as f32 + 1.0) * (seg + 1.0) + 1.0;
        let r = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), seg));
        painter.rect_filled(r, 1.0, meter_color(i as f32 / n as f32));
    }
}

/// Horizontal segmented level meter.
pub fn hmeter(painter: &egui::Painter, rect: Rect, level: f32) {
    painter.rect_filled(rect, 3.0, BG_DEEP);
    let seg = 4.0;
    let n = ((rect.width() + 1.0) / (seg + 1.5)).floor().max(1.0) as usize;
    let lit = (level.clamp(0.0, 1.0) * n as f32).round() as usize;
    for i in 0..n {
        let x = rect.left() + i as f32 * (seg + 1.5);
        let r = Rect::from_min_size(pos2(x, rect.top() + 1.0), vec2(seg, rect.height() - 2.0));
        let c = meter_color(i as f32 / n as f32);
        painter.rect_filled(r, 1.0, if i < lit { c } else { c.gamma_multiply(0.10) });
    }
}

/// Oscilloscope of the output, triggered on a rising zero crossing.
pub fn scope(ui: &mut Ui, size: Vec2, samples: &[f32], color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, BG_DEEP);
    p.line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, Color32::from_rgb(28, 32, 42)));
    let n = samples.len();
    if n < 8 {
        return resp;
    }
    let view = n / 2;
    let start = (1..n - view).find(|&i| samples[i - 1] <= 0.0 && samples[i] > 0.0).unwrap_or(0);
    let w = (rect.width() - 8.0).max(1.0) as usize;
    let gain = rect.height() * 0.42;
    let pts: Vec<Pos2> = (0..=w)
        .map(|x| {
            let s = samples[(start + x * view / w).min(n - 1)].clamp(-1.2, 1.2);
            pos2(rect.left() + 4.0 + x as f32, rect.center().y - s * gain)
        })
        .collect();
    p.add(Shape::line(pts.clone(), Stroke::new(5.0, color.gamma_multiply(0.15))));
    p.add(Shape::line(pts, Stroke::new(1.6, color)));
    resp
}

/// ADSR shape with a dot that follows the most recent note.
#[allow(clippy::too_many_arguments)]
pub fn envelope_graph(
    ui: &mut Ui,
    size: Vec2,
    attack_ms: f32,
    decay_ms: f32,
    sustain: f32,
    release_ms: f32,
    gate_ms: f32,
    color: Color32,
    elapsed_ms: Option<f32>,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, BG_DEEP);
    let inner = rect.shrink2(vec2(8.0, 10.0));
    let w = |ms: f32| (1.0 + ms.max(0.0) / 25.0).ln();
    let hold_ms = (gate_ms - attack_ms - decay_ms).max(0.0);
    let (wa, wd, wh, wr) = (w(attack_ms), w(decay_ms), w(hold_ms).max(0.4), w(release_ms));
    let total = (wa + wd + wh + wr).max(0.001);
    let x = |u: f32| inner.left() + inner.width() * u / total;
    let (top, bottom) = (inner.top(), inner.bottom());
    let ys = bottom - (bottom - top) * sustain.clamp(0.0, 1.0);
    let pts = [
        pos2(x(0.0), bottom),
        pos2(x(wa), top),
        pos2(x(wa + wd), ys),
        pos2(x(wa + wd + wh), ys),
        pos2(x(total), bottom),
    ];
    for seg in pts.windows(2) {
        let quad = vec![seg[0], seg[1], pos2(seg[1].x, bottom), pos2(seg[0].x, bottom)];
        p.add(Shape::convex_polygon(quad, color.gamma_multiply(0.14), Stroke::NONE));
    }
    p.add(Shape::line(pts.to_vec(), Stroke::new(2.0, color)));

    if let Some(e) = elapsed_ms {
        let a = attack_ms.max(0.001);
        let d = decay_ms.max(0.001);
        let gate = gate_ms.max(a + d);
        let r = release_ms.max(0.001);
        let dot = if e < a {
            Some(pos2(x(w(e)), bottom - (bottom - top) * (e / a)))
        } else if e < a + d {
            let k = (e - a) / d;
            Some(pos2(x(wa + w(e - a)), top + (ys - top) * k))
        } else if e < gate {
            let k = if gate - a - d > 0.0 { (e - a - d) / (gate - a - d) } else { 1.0 };
            Some(pos2(x(wa + wd + wh * k), ys))
        } else if e < gate + r {
            let k = (e - gate) / r;
            Some(pos2(x(wa + wd + wh + w(e - gate)), ys + (bottom - ys) * k))
        } else {
            None
        };
        if let Some(d) = dot {
            p.circle_filled(d, 7.0, color.gamma_multiply(0.25));
            p.circle_filled(d, 3.5, Color32::WHITE);
        }
    }
    p.text(rect.left_top() + vec2(8.0, 4.0), Align2::LEFT_TOP, "A D S R", FontId::proportional(9.0), TEXT_DIM);
}

/// Rounded toggle that fades to `color` when on.
pub fn pill(ui: &mut Ui, on: bool, text: &str, color: Color32, min_w: f32) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    let size = vec2((galley.size().x + 22.0).max(min_w), 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let ctx = ui.ctx().clone();
    let t = ctx.animate_bool_with_time(resp.id, on, 0.18);
    let hover = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
    let p = ui.painter();
    let off = mix(Color32::from_rgb(30, 33, 42), Color32::from_rgb(46, 50, 63), hover);
    if t > 0.01 {
        p.rect_filled(rect.expand(3.0 * t), 17.0, color.gamma_multiply(0.18 * t));
    }
    p.rect_filled(rect, 14.0, mix(off, color, t));
    let text_color = mix(Color32::from_gray(210), Color32::from_rgb(10, 10, 12), t);
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, text_color);
    resp
}

/// Round play / stop button; `pulse` (0..1) makes it glow on the beat.
pub fn play_button(ui: &mut Ui, playing: bool, pulse: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::click());
    let ctx = ui.ctx().clone();
    let hot = ctx.animate_bool_with_time(resp.id.with("hot"), resp.hovered(), 0.12);
    let on = ctx.animate_bool_with_time(resp.id, playing, 0.2);
    let c = rect.center();
    let r = 23.0;
    let base = mix(Color32::from_rgb(76, 214, 120), ACCENT, on);
    let p = ui.painter();
    p.circle_filled(c, r + 3.0 + 7.0 * pulse, base.gamma_multiply(0.08 + 0.22 * pulse + 0.06 * hot));
    p.circle_filled(c, r, mix(base, Color32::WHITE, 0.12 * hot));
    let dark = Color32::from_rgb(12, 14, 18);
    if playing {
        p.rect_filled(Rect::from_center_size(c, vec2(15.0, 15.0)), 3.0, dark);
    } else {
        let tri = vec![c + vec2(-6.0, -9.0), c + vec2(10.0, 0.0), c + vec2(-6.0, 9.0)];
        p.add(Shape::convex_polygon(tri, dark, Stroke::NONE));
    }
    resp
}

/// Small toggle square (mute / solo) painted in the grid.
pub fn mini_toggle(ui: &mut Ui, rect: Rect, id: egui::Id, on: bool, text: &str, color: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    let ctx = ui.ctx().clone();
    let t = ctx.animate_bool_with_time(id.with("anim"), on, 0.15);
    let hover = if resp.hovered() { 1.0 } else { 0.0 };
    let p = ui.painter();
    let off = mix(Color32::from_rgb(28, 31, 40), Color32::from_rgb(44, 48, 60), hover);
    p.rect_filled(rect, 6.0, mix(off, color, t));
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(11.0),
        mix(Color32::from_gray(160), Color32::BLACK, t),
    );
    resp
}

/// Outline used for a focused element.
pub fn focus_ring(painter: &egui::Painter, rect: Rect, color: Color32) {
    painter.rect_stroke(rect, 6.0, Stroke::new(2.0, color), StrokeKind::Inside);
}
