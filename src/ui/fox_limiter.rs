//! Vexora Fox Limiter & Compressor: a panel over the built-in limiter (`honeydew_audio::lemon::LIMITER`).
//! A finished picture with knobs, values, switches and the channel's output graph drawn over it.
use eframe::egui::{self, Align2, Color32, FontId, Id, Order, Rect, Sense, Shape, Stroke, TextureHandle, Ui, pos2, vec2};
use honeydew_audio::lemon::{dynamics as d, stored};

const W: f32 = 2576.0;
const H: f32 = 1104.0;
const ORANGE: Color32 = Color32::from_rgb(250, 150, 60);

pub fn card_height(width: f32) -> f32 {
    width * H / W
}

pub fn open_full(ui: &Ui, base: Id) {
    ui.data_mut(|m| m.insert_temp(base.with("fox limiter full"), true));
}

pub struct Input<'a> {
    /// The channel's output peaks (1 is 0 dBFS).
    pub levels: [f32; 2],
    /// The sidechain source's name, and whether this module can take one.
    pub source: Option<&'a str>,
    pub keyed: bool,
    /// The module's Mix (dry to wet), the same one as the card's Mix dialog.
    pub mix: f32,
}

#[derive(Default)]
pub struct Output {
    pub changed: Vec<i32>,
    /// The sidechain box was tapped.
    pub sidechain: bool,
    /// The Mix slider's new value.
    pub mix: Option<f32>,
}

fn texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let id = Id::new("fox limiter picture");
    if let Some(t) = ctx.data(|m| m.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("fox_limiter.png")).ok()?;
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    let texture = ctx.load_texture("fox limiter", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|m| m.insert_temp(id, texture.clone()));
    Some(texture)
}

pub fn show(ui: &mut Ui, r: Rect, base: Id, params: &mut [f32], input: &Input) -> Output {
    let mut out = Output::default();
    let open_id = base.with("fox limiter full");
    if !ui.data(|m| m.get_temp::<bool>(open_id)).unwrap_or(false) {
        view(ui, r, base.with("card"), params, input, &mut out);
        return out;
    }
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    egui::Area::new(open_id).order(Order::Foreground).fixed_pos(screen.min).show(&ctx, |ui| {
        ui.allocate_rect(screen, Sense::click_and_drag());
        ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
        let u = (screen.width() / W).min(screen.height() / H);
        view(ui, Rect::from_center_size(screen.center(), vec2(W, H) * u), base.with("full"), params, input, &mut out);
        let c = pos2(screen.right() - 24.0, screen.top() + 24.0);
        ui.painter().circle_filled(c, 18.0, Color32::from_rgb(55, 57, 62));
        for (a, b) in [(vec2(-6.0, -6.0), vec2(6.0, 6.0)), (vec2(-6.0, 6.0), vec2(6.0, -6.0))] {
            ui.painter().line_segment([c + a, c + b], Stroke::new(3.0, Color32::WHITE));
        }
        if ui.interact(Rect::from_center_size(c, vec2(48.0, 48.0)), base.with("close"), Sense::click()).clicked() {
            ui.data_mut(|m| m.insert_temp(open_id, false));
        }
    });
    // The sidechain menu draws over the card, not over full screen.
    if out.sidechain {
        ui.data_mut(|m| m.insert_temp(open_id, false));
    }
    out
}

/// A value in its own unit, as the limiter's own panel reads it.
fn text(k: usize, v: f32) -> String {
    let x = stored(d::RANGES[k], v);
    let db = |a: f32| if a <= 0.0 { "-inf dB".to_owned() } else { format!("{:.1} dB", 20.0 * f64::from(a).log10()) };
    let ms = |t: f32| if t >= 100.0 { format!("{t:.0} ms") } else { format!("{t:.1} ms") };
    match k {
        d::GAIN | d::COMP_THRES | d::GATE_GAIN | d::GATE_THRES => db(d::level(x, 7.0)),
        d::SAT | d::CEILING => db(d::level(x, 3.0)),
        d::LIM_ATT | d::PEAK_WINDOW | d::COMP_ATT | d::RMS_WINDOW => ms(d::time_ms(x)),
        d::LIM_REL | d::COMP_REL | d::GATE_REL => ms(2.0 * d::time_ms(x)),
        d::COMP_RATIO => {
            let c = 51f64.powf(f64::from(x.unsigned_abs()) / 1000.0) - 1.0;
            if x > 0 { format!("{:.1}:1", 0.38 * c + 1.0) } else { format!("1:{:.1}", 0.06 * c + 1.0) }
        }
        d::COMP_KNEE => format!("{}%", (f64::from(x) / 10.0).round()),
        _ => x.to_string(),
    }
}

fn view(ui: &mut Ui, r: Rect, base: Id, params: &mut [f32], input: &Input, out: &mut Output) {
    let Some(texture) = texture(ui.ctx()) else { return };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), r, uv, Color32::WHITE);
    let u = r.width() / W;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_center_size(at(x, y), vec2(w, h) * u);
    let dark = Color32::from_rgb(38, 41, 47);
    let write = |ui: &Ui, x: f32, y: f32, size: f32, color: Color32, s: String| {
        ui.painter().text(at(x, y), Align2::CENTER_CENTER, s, FontId::proportional(size * u), color);
    };
    let mode_id = Id::new("fox limiter mode");
    let mut comp = ui.data(|m| m.get_temp::<bool>(mode_id)).unwrap_or(true);
    for (x, value, id) in [(713.0, false, "limit"), (823.0, true, "comp")] {
        if ui.interact(area(x, 1042.0, 108.0, 60.0), base.with(id), Sense::click()).clicked() {
            comp = value;
            ui.data_mut(|m| m.insert_temp(mode_id, comp));
        }
    }
    ui.painter().rect_filled(area(770.0, 1042.0, 214.0, 46.0), 8.0 * u, Color32::from_rgb(30, 32, 36));
    write(ui, 713.0, 1042.0, 36.0, if comp { Color32::GRAY } else { ORANGE }, "LIMIT".into());
    write(ui, 823.0, 1042.0, 36.0, if comp { ORANGE } else { Color32::GRAY }, "COMP".into());

    // (param, value kind, x, used in this mode).
    let pick = |c: (usize, usize), l: (usize, usize)| if comp { c } else { l };
    let thres = pick((9, d::COMP_THRES), (3, d::CEILING));
    let att = pick((12, d::COMP_ATT), (4, d::LIM_ATT));
    let rel = pick((13, d::COMP_REL), (6, d::LIM_REL));
    let sustain = pick((15, d::RMS_WINDOW), (8, d::PEAK_WINDOW));
    let knobs = [
        ((1, d::GAIN), 186.0, true), ((2, d::SAT), 422.0, true), (thres, 729.0, true),
        ((11, d::COMP_KNEE), 931.0, comp), ((10, d::COMP_RATIO), 1132.0, comp), (att, 1367.0, true),
        (rel, 1569.0, true), (sustain, 1771.0, true), ((18, d::GATE_REL), 2031.0, true),
        ((16, d::GATE_GAIN), 2233.0, true), ((17, d::GATE_THRES), 2435.0, true),
    ];
    for (i, ((param, kind), x, used)) in knobs.into_iter().enumerate() {
        let response = ui.interact(area(x, 867.0, 180.0, 180.0), base.with(i), Sense::drag());
        let Some(v) = params.get_mut(param) else { continue };
        if used && response.dragged() {
            let delta = response.drag_delta();
            *v = (*v + (delta.x - delta.y) / 160.0).clamp(0.0, 1.0);
            out.changed.push(param as i32);
        }
        let v = *v;
        let point = |turn: f32, radius: f32| {
            let a = (135.0 + 270.0 * turn).to_radians();
            at(x, 867.0) + vec2(a.cos(), a.sin()) * radius * u
        };
        let arc = |to: f32| (0..=32).map(|s| point(to * s as f32 / 32.0, 68.0)).collect::<Vec<_>>();
        let color = if used { ORANGE } else { Color32::from_gray(90) };
        ui.painter().add(Shape::line(arc(1.0), Stroke::new(11.0 * u, Color32::from_rgb(90, 55, 35))));
        ui.painter().add(Shape::line(arc(v), Stroke::new(11.0 * u, color)));
        ui.painter().circle_filled(at(x, 867.0), 50.0 * u, Color32::from_gray(85));
        ui.painter().line_segment([point(v, 12.0), point(v, 47.0)], Stroke::new(9.0 * u, color));
        ui.painter().rect_filled(area(x, 949.0, 180.0, 40.0), 0.0, dark);
        write(ui, x, 949.0, 34.0, Color32::from_gray(170), if used { text(kind, v) } else { "-".into() });
    }

    // Curve: the compressor's, or the limiter's release curve.
    let (param, kind) = pick((14, d::COMP_CURVE), (7, d::LIM_REL_CURVE));
    for (y, step, id) in [(1030.0, 1.0 / 512.0, "up"), (1056.0, -1.0 / 512.0, "down")] {
        if ui.interact(area(1407.0, y, 60.0, 30.0), base.with(id), Sense::click()).clicked() {
            if let Some(v) = params.get_mut(param) {
                let was = stored(d::RANGES[kind], *v);
                for _ in 0..512 {
                    *v = (*v + step).clamp(0.0, 1.0);
                    if stored(d::RANGES[kind], *v) != was {
                        break;
                    }
                }
                out.changed.push(param as i32);
            }
        }
    }
    let curve = params.get(param).map_or(0, |&v| stored(d::RANGES[kind], v));
    ui.painter().rect_filled(area(1348.0, 1042.0, 70.0, 42.0), 0.0, Color32::from_rgb(20, 21, 24));
    write(ui, 1348.0, 1042.0, 36.0, ORANGE, curve.to_string());

    // Sidechain: the card's own source menu.
    ui.painter().rect_filled(area(1570.0, 1042.0, 112.0, 46.0), 4.0 * u, Color32::from_rgb(20, 21, 24));
    let name = match (input.keyed, input.source) {
        (false, _) => "-".to_owned(),
        (true, None) => "Off".to_owned(),
        (true, Some(s)) => s.chars().take(6).collect(),
    };
    write(ui, 1570.0, 1042.0, 30.0, ORANGE, name);
    if input.keyed && ui.interact(area(1570.0, 1042.0, 130.0, 70.0), base.with("sidechain"), Sense::click()).clicked() {
        out.sidechain = true;
    }

    graph(ui, r, input.levels);
    mix_slider(ui, r, base.with("mix"), input.mix, out);
}

/// The slider left of the graph, over the picture's: drag up for more of the limiter, down for more of the dry sound.
fn mix_slider(ui: &mut Ui, r: Rect, id: Id, mix: f32, out: &mut Output) {
    const TOP: f32 = 420.0;
    const BOTTOM: f32 = 590.0;
    let u = r.width() / W;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    let mut mix = mix.clamp(0.0, 1.0);
    let response = ui.interact(rect(16.0, 362.0, 110.0, 650.0), id, Sense::drag());
    if response.dragged() && response.drag_delta().y != 0.0 {
        mix = (mix - response.drag_delta().y / ((BOTTOM - TOP) * u)).clamp(0.0, 1.0);
        out.mix = Some(mix);
    }
    let y = BOTTOM - mix * (BOTTOM - TOP);
    let panel = Color32::from_rgb(36, 39, 44);
    ui.painter().rect_filled(rect(25.0, 373.0, 100.0, 641.0), 6.0 * u, panel);
    let label = |y: f32, s: String| {
        ui.painter().text(at(62.0, y), Align2::CENTER_CENTER, s, FontId::proportional(25.0 * u), Color32::from_gray(190));
    };
    label(385.0, "MIX".into());
    label(629.0, format!("{:.0}%", mix * 100.0));
    ui.painter().rect_filled(rect(57.0, 402.0, 67.0, 610.0), 5.0 * u, Color32::from_rgb(14, 15, 18));
    ui.painter().rect_filled(rect(59.0, y, 65.0, 608.0), 3.0 * u, ORANGE);
    ui.painter().rect_filled(rect(31.0, y - 17.0, 93.0, y + 17.0), 6.0 * u, Color32::from_rgb(72, 76, 84));
    ui.painter().line_segment([at(34.0, y), at(90.0, y)], Stroke::new(5.0 * u, ORANGE));
}

/// The channel's output over the last few seconds; it holds still while there is no sound.
fn graph(ui: &mut Ui, r: Rect, levels: [f32; 2]) {
    const N: usize = 240;
    let u = r.width() / W;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * u;
    let id = Id::new("fox limiter graph");
    let now = ui.input(|i| i.time);
    let (mut history, last) = ui.data(|m| m.get_temp::<(Vec<f32>, f64)>(id)).unwrap_or((vec![0.0; N], 0.0));
    let level = levels[0].max(levels[1]);
    let sounding = level > 0.001 || history.iter().rev().take(20).any(|&v| v > 0.001);
    if sounding && now - last >= 0.03 {
        history.remove(0);
        history.push(level);
        ui.data_mut(|m| m.insert_temp(id, (history.clone(), now)));
    }
    if sounding {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    ui.painter().rect_filled(Rect::from_min_max(at(130.0, 132.0), at(2550.0, 642.0)), 10.0 * u, Color32::from_rgb(18, 19, 23));
    for y in [190.0, 262.0, 324.0, 386.0, 448.0, 572.0] {
        ui.painter().line_segment([at(136.0, y), at(2544.0, y)], Stroke::new(1.5 * u, Color32::from_gray(55)));
    }
    let step = 2400.0 / (N - 1) as f32;
    let mut curve = Vec::with_capacity(N);
    for (i, &v) in history.iter().enumerate() {
        let x = 140.0 + i as f32 * step;
        let half = v.min(1.2) * 100.0;
        ui.painter().line_segment([at(x, 520.0 - half), at(x, 520.0 + half)], Stroke::new(7.0 * u, ORANGE.gamma_multiply(0.8)));
        let db = (20.0 * v.max(1e-6).log10()).clamp(-48.0, 0.0);
        curve.push(at(x, 190.0 - db / 48.0 * 220.0));
    }
    ui.painter().line_segment([at(136.0, 190.0), at(2544.0, 190.0)], Stroke::new(3.0 * u, ORANGE));
    ui.painter().add(Shape::line(curve, Stroke::new(6.0 * u, Color32::from_rgb(255, 240, 220))));
}
