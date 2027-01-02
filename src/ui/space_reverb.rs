//! Vexora Space Reverb: a panel over the built-in reverb (`honeydew_audio::lemon::REVERB`). The background is a
//! finished picture; knobs, faders, values and switches are drawn over it. The card header's button opens full screen.
use honeydew_audio::lemon::{reverb as rv, stored};
use eframe::egui::{self, Align2, Color32, FontId, Id, Order, Rect, Sense, Shape, Stroke, TextureHandle, Ui, pos2, vec2};

const W: f32 = 2576.0;
const H: f32 = 784.0;

/// (param, x, y) in the picture.
const KNOBS: [(usize, f32, f32); 12] = [
    (3, 1206.0, 123.0), (2, 920.0, 372.0), (1, 920.0, 621.0), (4, 1206.0, 372.0), (15, 1423.0, 372.0),
    (5, 1206.0, 621.0), (14, 1423.0, 621.0), (8, 1703.0, 123.0), (6, 1921.0, 123.0), (9, 1703.0, 372.0),
    (7, 1921.0, 372.0), (10, 2320.0, 621.0),
];
/// Dry, early reflections, wet: (param, x).
const FADERS: [(usize, f32); 3] = [(11, 2165.0), (12, 2319.0), (13, 2472.0)];
const TEMPO: usize = 16;
const MID_SIDE: usize = 17;

/// The card's height for its width.
pub fn card_height(width: f32) -> f32 {
    width * H / W
}

/// A knob's value in its own unit, as the reverb's own panel reads it.
fn text(param: usize, v: f32, tempo: bool) -> String {
    let k = match param {
        1 => rv::LOW_CUT,
        2 => rv::HIGH_CUT,
        3 => rv::PREDELAY,
        6 => rv::DECAY,
        7 => rv::DAMPING,
        8 => rv::BASS,
        9 => rv::CROSSOVER,
        10 => rv::SEPARATION,
        _ => return format!("{:.0}%", v * 100.0),
    };
    let x = stored(rv::RANGES[k], v);
    match param {
        1 if x <= rv::LOW_CUT_OFF => "Off".into(),
        2 | 7 if x >= rv::LOWPASS_OFF => "Off".into(),
        2 | 7 => format!("{:.1} kHz", f64::from(x) / 10.0),
        1 | 9 => format!("{x} Hz"),
        3 if tempo => format!("{}:{:02}", x.div_euclid(48), x.rem_euclid(48)),
        3 => format!("{} ms", i64::from(x) * 1000 / 384),
        6 => format!("{:.1} s", f64::from(x) / 10.0),
        8 => format!("{x}%"),
        _ if x == 0 => "Asli".into(),
        _ => format!("{:.0}% {}", f64::from(x.abs()) * 100.0 / 64.0, if x < 0 { "lebar" } else { "mono" }),
    }
}

fn texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let id = Id::new("space reverb picture");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("space_reverb.png")).ok()?;
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    let texture = ctx.load_texture("space reverb", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

/// Opens full screen for the card drawn with `base`.
pub fn open_full(ui: &Ui, base: Id) {
    ui.data_mut(|d| d.insert_temp(base.with("space reverb full"), true));
}

/// Draws the card in `r` and, when open, full screen. Returns the params that changed.
pub fn show(ui: &mut Ui, r: Rect, base: Id, params: &mut [f32]) -> Vec<i32> {
    let mut changed = Vec::new();
    let open_id = base.with("space reverb full");
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if !open {
        view(ui, r, base.with("card"), params, &mut changed);
        return changed;
    }
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    egui::Area::new(open_id).order(Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
        // Takes every press, so nothing under the panel is touched.
        ui.allocate_rect(screen, Sense::click_and_drag());
        ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
        let u = (screen.width() / W).min(screen.height() / H);
        let r = Rect::from_center_size(screen.center(), vec2(W, H) * u);
        view(ui, r, base.with("full"), params, &mut changed);
        // Close, in the screen's top right corner.
        let c = pos2(screen.right() - 34.0, screen.top() + 34.0);
        ui.painter().circle_filled(c, 20.0, Color32::from_rgb(55, 57, 62));
        for (a, b) in [(vec2(-7.0, -7.0), vec2(7.0, 7.0)), (vec2(-7.0, 7.0), vec2(7.0, -7.0))] {
            ui.painter().line_segment([c + a, c + b], Stroke::new(3.0, Color32::WHITE));
        }
        if ui.interact(Rect::from_center_size(c, vec2(52.0, 52.0)), base.with("close"), Sense::click()).clicked() {
            ui.data_mut(|d| d.insert_temp(open_id, false));
        }
    });
    changed
}

/// The panel.
fn view(ui: &mut Ui, r: Rect, base: Id, params: &mut [f32], changed: &mut Vec<i32>) {
    let Some(texture) = texture(ui.ctx()) else { return };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), r, uv, Color32::WHITE);
    let u = r.width() / W;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_center_size(at(x, y), vec2(w, h) * u);
    let orange = Color32::from_rgb(255, 140, 50);
    let dark = Color32::from_rgb(24, 24, 26);
    let value = |ui: &Ui, x: f32, y: f32, text: String| {
        ui.painter().rect_filled(area(x, y, 130.0, 42.0), 4.0 * u, Color32::from_rgb(14, 10, 9));
        ui.painter().text(at(x, y), Align2::CENTER_CENTER, text, FontId::proportional(30.0 * u), orange);
    };
    // Drag up or right raises a value.
    let drag = |ui: &mut Ui, id: Id, rect: Rect, travel: f32, param: usize, params: &mut [f32], changed: &mut Vec<i32>| {
        let response = ui.interact(rect, id, Sense::drag());
        if let Some(v) = params.get_mut(param) {
            if response.dragged() {
                let d = response.drag_delta();
                *v = (*v + (d.x - d.y) / travel).clamp(0.0, 1.0);
                changed.push(param as i32);
            }
        }
    };

    for (param, x, y) in KNOBS {
        drag(ui, base.with(param), area(x, y, 180.0, 180.0), 160.0, param, params, changed);
        let v = params.get(param).copied().unwrap_or(0.0);
        let point = |turn: f32, radius: f32| {
            let a = (135.0 + 270.0 * turn).to_radians();
            at(x, y) + vec2(a.cos(), a.sin()) * radius * u
        };
        let arc = |to: f32| (0..=32).map(|s| point(to * s as f32 / 32.0, 82.0)).collect::<Vec<_>>();
        ui.painter().add(Shape::line(arc(1.0), Stroke::new(11.0 * u, Color32::from_gray(70))));
        ui.painter().add(Shape::line(arc(v), Stroke::new(11.0 * u, orange)));
        ui.painter().circle_filled(at(x, y), 60.0 * u, Color32::from_rgb(40, 40, 43));
        ui.painter().circle_stroke(at(x, y), 44.0 * u, Stroke::new(3.0 * u, Color32::from_gray(75)));
        ui.painter().line_segment([point(v, 18.0), point(v, 56.0)], Stroke::new(10.0 * u, orange));
        let y = if y < 200.0 { 234.0 } else if y < 500.0 { 485.0 } else { 733.0 };
        let tempo = params.get(TEMPO).is_some_and(|&t| t >= 0.5);
        value(ui, x, y, text(param, v, tempo));
    }

    for (param, x) in FADERS {
        let (top, bottom) = (95.0, 365.0);
        drag(ui, base.with(param), area(x, 230.0, 140.0, 340.0), (bottom - top) * u, param, params, changed);
        let v = params.get(param).copied().unwrap_or(0.0);
        let y = bottom - v * (bottom - top);
        ui.painter().rect_filled(area(x, 227.0, 84.0, 350.0), 0.0, dark);
        ui.painter().rect_filled(area(x, 230.0, 18.0, 340.0), 9.0 * u, Color32::BLACK);
        ui.painter().line_segment([at(x, y), at(x, 390.0)], Stroke::new(9.0 * u, orange));
        ui.painter().rect_filled(area(x, y, 62.0, 100.0), 10.0 * u, Color32::from_gray(90));
        ui.painter().rect_filled(area(x, y, 52.0, 9.0), 2.0 * u, orange);
        value(ui, x, 485.0, format!("{:.0}%", v * 100.0));
    }

    let on = |p: &[f32], i: usize| p.get(i).is_some_and(|&v| v >= 0.5);
    for (param, rect, id) in [(TEMPO, area(1431.0, 123.0, 140.0, 105.0), "sync"), (MID_SIDE, area(910.0, 165.0, 230.0, 150.0), "side")] {
        if ui.interact(rect, base.with(id), Sense::click()).clicked() {
            let now = if on(params, param) { 0.0 } else { 1.0 };
            if let Some(v) = params.get_mut(param) {
                *v = now;
                changed.push(param as i32);
            }
        }
    }
    if !on(params, TEMPO) {
        ui.painter().rect_filled(area(1431.0, 123.0, 140.0, 105.0), 16.0 * u, Color32::from_black_alpha(170));
    }
    ui.painter().rect_filled(area(857.0, 165.0, 62.0, 132.0), 31.0 * u, Color32::BLACK);
    let y = if on(params, MID_SIDE) { 200.0 } else { 130.0 };
    ui.painter().circle_filled(at(857.0, y), 26.0 * u, Color32::from_gray(180));

    // The 3D room, over the picture's: it turns, Size widens it, Decay makes it taller, Diffusion adds bars.
    let param = |i: usize| params.get(i).copied().unwrap_or(0.5);
    let (size, decay, diff, speed) = (param(4), param(6), param(5), param(14));
    let screen = area(390.0, 421.0, 668.0, 598.0);
    ui.painter().rect_filled(screen, 14.0 * u, Color32::from_rgb(9, 5, 3));
    let floor = Stroke::new(2.0 * u, orange.gamma_multiply(0.2));
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        ui.painter().line_segment([at(190.0 + 400.0 * t, 450.0), at(56.0 + 668.0 * t, 718.0)], floor);
        let y = 450.0 + 268.0 * t * t;
        let half = 200.0 + 134.0 * t * t;
        ui.painter().line_segment([at(390.0 - half, y), at(390.0 + half, y)], floor);
    }
    let time = ui.input(|i| i.time);
    let turn = (time * (0.15 + 0.6 * f64::from(speed))).rem_euclid(std::f64::consts::TAU) as f32;
    let radius = 130.0 + 140.0 * size;
    let half = 70.0 + 110.0 * decay;
    let point = |a: f32, top: bool| {
        let (rx, y) = if top { (radius, 400.0 - half) } else { (radius * 0.8, 400.0 + half) };
        at(390.0 + a.cos() * rx, y + a.sin() * rx * 0.32)
    };
    let ring = |top: bool| (0..=48).map(|i| point(i as f32 / 48.0 * std::f32::consts::TAU, top)).collect::<Vec<_>>();
    let line = |front: bool| Stroke::new(if front { 8.0 } else { 5.0 } * u, if front { orange } else { orange.gamma_multiply(0.45) });
    let bars = 12 + (diff * 16.0) as usize;
    ui.painter().add(Shape::line(ring(false), line(false)));
    // The far bars first, then the near ones over them.
    for front in [false, true] {
        for i in 0..bars {
            let a = turn + i as f32 / bars as f32 * std::f32::consts::TAU;
            if (a.sin() > 0.0) == front {
                ui.painter().line_segment([point(a, true), point(a, false)], line(front));
            }
        }
    }
    ui.painter().add(Shape::line(ring(true), line(true)));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));

}
