//! Vexora: Fox Parametric EQ, a panel of its own over the built-in seven-band EQ plugin. The plugin's params come in
//! FL's order: 7 levels, 7 frequencies, 7 widths, 7 types, 7 orders, the main level (after the module's Enable).
use eframe::egui::{self, Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::song::ModuleInstance;

const CLAP_ID: &str = "org.openstudio.open-parametric-eq-2";
const N: usize = 7;
const LEVEL: usize = 1;
const FREQ: usize = 8;
const WIDTH: usize = 15;
const TYPE: usize = 22;
const MAIN: usize = 36;

const INK: [Color32; N] = [
    Color32::from_rgb(170, 110, 240),
    Color32::from_rgb(240, 110, 210),
    Color32::from_rgb(250, 115, 95),
    Color32::from_rgb(250, 180, 60),
    Color32::from_rgb(75, 215, 125),
    Color32::from_rgb(60, 215, 235),
    Color32::from_rgb(90, 160, 245),
];
const ORANGE: Color32 = Color32::from_rgb(250, 168, 40);

/// Whether the module is the EQ this panel knows. The frequencies' defaults confirm the params' order.
pub fn is(module: &ModuleInstance) -> bool {
    let Some(plugin) = module.file.plugin.as_deref() else {
        return false;
    };
    crate::plugins::builtin::of(plugin).is_some_and(|b| b.clap_id() == CLAP_ID)
        && module.params.len() > MAIN
        && (0..N).all(|k| {
            let want = (k as f32 + 1.5) / 9.0;
            plugin.params.get(FREQ - 1 + k).is_some_and(|p| (p.default - want).abs() < 0.01)
        })
}

/// Whether the plugin gives a band's type as its number (0..7) rather than 0..1.
pub fn whole_types(module: &ModuleInstance) -> bool {
    module.file.plugin.as_deref().and_then(|p| p.params.get(TYPE - 1)).is_some_and(|p| p.default > 1.5)
}

pub fn card_height(width: f32) -> f32 {
    width * 0.6
}

fn hz(v: f32) -> f32 {
    20.0 * 1000f32.powf(v)
}

fn db(v: f32) -> f32 {
    -18.0 + 36.0 * v
}

/// One band's gain in dB at `f`: the usual biquads at 48 kHz, for the picture only.
fn response(kind: i32, gain: f32, centre: f32, width: f32, f: f32) -> f32 {
    use std::f32::consts::TAU;
    if kind == 0 {
        return 0.0;
    }
    let shelf = kind == 5 || kind == 7;
    let q = (if shelf { 0.575 } else { 0.36 } / width.max(0.03)).clamp(0.1, 20.0);
    let w0 = TAU * centre.min(22_000.0) / 48_000.0;
    let (s, c) = w0.sin_cos();
    let al = s / (2.0 * q);
    let a = 10f32.powf(gain / 40.0);
    let r = 2.0 * a.sqrt() * al;
    let (b, den) = match kind {
        1 => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        2 => ([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al]),
        3 => ([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        4 => ([1.0, -2.0 * c, 1.0], [1.0 + al, -2.0 * c, 1.0 - al]),
        5 => (
            [
                a * ((a + 1.0) - (a - 1.0) * c + r),
                2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                a * ((a + 1.0) - (a - 1.0) * c - r),
            ],
            [(a + 1.0) + (a - 1.0) * c + r, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - r],
        ),
        7 => (
            [
                a * ((a + 1.0) + (a - 1.0) * c + r),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                a * ((a + 1.0) + (a - 1.0) * c - r),
            ],
            [(a + 1.0) - (a - 1.0) * c + r, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - r],
        ),
        _ => ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a]),
    };
    let w = TAU * f / 48_000.0;
    let power = |k: [f32; 3]| {
        let re = k[0] + k[1] * w.cos() + k[2] * (2.0 * w).cos();
        let im = k[1] * w.sin() + k[2] * (2.0 * w).sin();
        re * re + im * im
    };
    10.0 * (power(b) / power(den).max(1e-12)).max(1e-9).log10()
}

/// Draws the panel in `rect`; `id` is the module's. Returns the params the user moved.
pub fn show(ui: &mut Ui, rect: Rect, id: Id, params: &mut [f32], whole: bool) -> Vec<i32> {
    let mut changed = Vec::new();
    if params.len() <= MAIN {
        return changed;
    }
    let id = id.with("fox eq");
    let s = rect.width() / 1000.0;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(rect.min + vec2(x, y) * s, vec2(w, h) * s);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let text = |x: f32, y: f32, align: Align2, t: &str, size: f32, ink: Color32| {
        p.text(rect.min + vec2(x, y) * s, align, t, FontId::proportional(size * s), ink);
    };
    let kind = |params: &[f32], k: usize| {
        let v = params[TYPE + k];
        (if whole { v } else { v * 7.0 }).round() as i32
    };
    let mut selected = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(N - 1);

    p.rect_filled(rect, 0.0, Color32::from_rgb(24, 26, 32));
    text(20.0, 34.0, Align2::LEFT_CENTER, "VEXORA STUDIO", 30.0, ORANGE);
    text(262.0, 34.0, Align2::LEFT_CENTER, "|  FOX PARAMETRIC EQ", 28.0, Color32::from_gray(235));
    text(980.0, 34.0, Align2::RIGHT_CENTER, "7-BAND", 20.0, Color32::from_gray(140));

    // The graph: 20 Hz to 20 kHz, ±18 dB.
    let graph = at(50.0, 70.0, 660.0, 400.0);
    p.rect_filled(graph, 0.0, Color32::from_rgb(12, 13, 17));
    let grid = Stroke::new(1.0, Color32::from_gray(48));
    let x_of = |v: f32| graph.left() + v * graph.width();
    let y_of = |g: f32| graph.center().y - g.clamp(-18.0, 18.0) / 36.0 * graph.height();
    for g in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        p.line_segment([pos2(graph.left(), y_of(g)), pos2(graph.right(), y_of(g))], grid);
    }
    for g in [-18, -12, -6, 0, 6, 12, 18] {
        let y = (y_of(g as f32) - rect.top()) / s;
        text(42.0, y, Align2::RIGHT_CENTER, &format!("{g:+}"), 16.0, Color32::from_gray(140));
    }
    for (f, label) in [(20.0f32, "20"), (50.0, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k"), (20000.0, "20k")] {
        let v = (f / 20.0f32).ln() / 1000f32.ln();
        p.line_segment([pos2(x_of(v), graph.top()), pos2(x_of(v), graph.bottom())], grid);
        text((x_of(v) - rect.left()) / s, 486.0, Align2::CENTER_CENTER, label, 16.0, Color32::from_gray(140));
    }

    // The points: across is the frequency, up is the level.
    for k in 0..N {
        let gains = matches!(kind(params, k), 5 | 6 | 7);
        let centre = pos2(x_of(params[FREQ + k]), y_of(if gains { db(params[LEVEL + k]) } else { 0.0 }));
        let touch = Rect::from_center_size(centre, vec2(44.0, 44.0) * s);
        let r = ui.interact(touch, id.with(("point", k)), Sense::click_and_drag());
        if r.is_pointer_button_down_on() {
            selected = k;
        }
        if r.dragged() {
            let d = r.drag_delta();
            let f = (params[FREQ + k] + d.x / graph.width()).clamp(0.0, 1.0);
            if f != params[FREQ + k] {
                params[FREQ + k] = f;
                changed.push((FREQ + k) as i32);
            }
            if gains {
                let g = (params[LEVEL + k] - d.y / graph.height()).clamp(0.0, 1.0);
                if g != params[LEVEL + k] {
                    params[LEVEL + k] = g;
                    changed.push((LEVEL + k) as i32);
                }
            }
        }
    }

    let main = db(params[MAIN]);
    let curve: Vec<_> = (0..=160)
        .map(|i| {
            let v = i as f32 / 160.0;
            let total: f32 = (0..N)
                .map(|k| response(kind(params, k), db(params[LEVEL + k]), hz(params[FREQ + k]), params[WIDTH + k], hz(v)))
                .sum();
            pos2(x_of(v), y_of(total + main))
        })
        .collect();
    let inside = p.with_clip_rect(graph.intersect(p.clip_rect()));
    inside.add(Shape::line(curve.clone(), Stroke::new(10.0 * s, ORANGE.gamma_multiply(0.18))));
    inside.add(Shape::line(curve, Stroke::new(3.5 * s, ORANGE)));
    for k in 0..N {
        let gains = matches!(kind(params, k), 5 | 6 | 7);
        let c = pos2(x_of(params[FREQ + k]), y_of(if gains { db(params[LEVEL + k]) } else { 0.0 }));
        let ink = if kind(params, k) == 0 { Color32::from_gray(90) } else { INK[k] };
        p.circle_filled(c, 17.0 * s, Color32::from_rgb(20, 22, 30));
        p.circle_stroke(c, 17.0 * s, Stroke::new(3.0 * s, ink));
        if k == selected {
            p.circle_stroke(c, 23.0 * s, Stroke::new(1.5 * s, ink));
        }
        p.text(c, Align2::CENTER_CENTER, (k + 1).to_string(), FontId::proportional(19.0 * s), ink);
    }

    // One fader per band; a double tap sets it back to 0 dB.
    for k in 0..N {
        let x = 730.0 + k as f32 * 37.0;
        let area = at(x, 70.0, 36.0, 400.0);
        let track = at(x + 15.0, 100.0, 6.0, 355.0);
        let r = ui.interact(area, id.with(("fader", k)), Sense::click_and_drag());
        let mut value = params[LEVEL + k];
        if r.is_pointer_button_down_on() || r.clicked() {
            selected = k;
        }
        if r.dragged() {
            value = (value - r.drag_delta().y / track.height()).clamp(0.0, 1.0);
        }
        if r.double_clicked() {
            value = 0.5;
        }
        if value != params[LEVEL + k] {
            params[LEVEL + k] = value;
            changed.push((LEVEL + k) as i32);
        }
        let y = track.bottom() - value * track.height();
        p.rect_filled(track, 0.0, Color32::from_rgb(8, 9, 12));
        p.rect_filled(Rect::from_min_max(pos2(track.left(), y), track.max), 0.0, INK[k]);
        let knob = Rect::from_center_size(pos2(track.center().x, y), vec2(28.0, 36.0) * s);
        p.rect_filled(knob, 0.0, Color32::from_gray(70));
        p.rect_stroke(knob, 0.0, Stroke::new(1.0, Color32::from_gray(130)), StrokeKind::Inside);
        p.line_segment([pos2(knob.left(), y), pos2(knob.right(), y)], Stroke::new(3.0 * s, INK[k]));
        text(x + 18.0, 82.0, Align2::CENTER_CENTER, &(k + 1).to_string(), 19.0, INK[k]);
    }

    // The selected band: its values, and sliders for frequency, width and the main level.
    let k = selected;
    let f = hz(params[FREQ + k]);
    let freq = if f >= 1000.0 { format!("{:.2} kHz", f / 1000.0) } else { format!("{f:.0} Hz") };
    text(20.0, 525.0, Align2::LEFT_CENTER, &format!("BAND {}", k + 1), 22.0, INK[k]);
    text(130.0, 525.0, Align2::LEFT_CENTER, &format!("{freq}   {:+.1} dB", db(params[LEVEL + k])), 20.0, Color32::from_gray(225));
    for (x, label, index, ink) in [(20.0, "FREQ", FREQ + k, INK[k]), (350.0, "LEBAR", WIDTH + k, INK[k]), (680.0, "MAIN", MAIN, ORANGE)] {
        let area = at(x, 545.0, 300.0, 50.0);
        let track = at(x + 75.0, 567.0, 215.0, 6.0);
        let r = ui.interact(area, id.with(("slider", label)), Sense::click_and_drag());
        let mut value = params[index];
        if r.dragged() {
            value = (value + r.drag_delta().x / track.width()).clamp(0.0, 1.0);
        }
        if index == MAIN && r.double_clicked() {
            value = 0.5;
        }
        if value != params[index] {
            params[index] = value;
            changed.push(index as i32);
        }
        text(x, 570.0, Align2::LEFT_CENTER, label, 19.0, Color32::from_gray(170));
        p.rect_filled(track, 0.0, Color32::from_rgb(8, 9, 12));
        let end = track.left() + value * track.width();
        p.rect_filled(Rect::from_min_max(track.min, pos2(end, track.bottom())), 0.0, ink);
        p.rect_filled(Rect::from_center_size(pos2(end, track.center().y), vec2(14.0, 30.0) * s), 0.0, Color32::from_gray(200));
    }
    ui.data_mut(|d| d.insert_temp(id, selected));
    changed
}
