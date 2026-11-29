// SPDX-License-Identifier: GPL-3.0-only
//! Parameterized marking templates adapted from upstream marking_catalog.py.
use super::*;
const WHITE: &str = "#ffffff";
const YELLOW: &str = "#ffdb64";
const RED: &str = "#cf383e";
const BLACK: &str = "#151a20";
pub(super) fn catalog() -> &'static Value {
    static CATALOG: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(include_str!("marking_catalog.json")).unwrap())
}
pub(super) fn spec(id: &str) -> Option<&'static Value> {
    catalog().as_array()?.iter().find(|s| s["id"] == id)
}
struct Mark<'a> {
    painter: &'a mut Painter,
    origin: P,
    u: P,
    v: P,
    angle: f64,
}
impl Mark<'_> {
    fn xy(&self, q: P) -> P {
        [
            self.origin[0] + self.u[0] * q[0] + self.v[0] * q[1],
            self.origin[1] + self.u[1] * q[0] + self.v[1] * q[1],
        ]
    }
    fn line(&mut self, q: &[P], c: &str, w: f64, dash: &[f64]) {
        self.painter.line(
            &q.iter().map(|q| self.xy(*q)).collect::<Vec<_>>(),
            c,
            w,
            dash,
        );
    }
    fn poly(&mut self, q: &[P], fill: &str, c: &str, w: f64) {
        self.painter.polygon(
            &q.iter().map(|q| self.xy(*q)).collect::<Vec<_>>(),
            fill,
            c,
            w,
        );
    }
    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, fill: &str, c: &str, w: f64) {
        self.poly(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], fill, c, w);
    }
    fn text(&mut self, value: &str, x: f64, y: f64, c: &str, h: f64) {
        self.painter
            .text(self.xy([x, y]), value, h, c, self.angle - 90.);
        let item = self.painter.items.last_mut().unwrap();
        item["text_width"] = json!(value.chars().count().max(1) as f64 * h * 0.4);
        item["text_height"] = json!(h);
    }
    fn circle(&mut self, r: f64, c: &str, w: f64, fill: &str) {
        self.poly(
            &(0..96)
                .map(|i| {
                    let t = i as f64 * std::f64::consts::TAU / 96.;
                    [r * t.cos(), r * t.sin()]
                })
                .collect::<Vec<_>>(),
            fill,
            c,
            w,
        );
    }
}
fn offset_path(points: &[P], d: f64) -> Vec<P> {
    points
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let a = points[i.saturating_sub(1)];
            let b = points[(i + 1).min(points.len() - 1)];
            let l = dist(a, b).max(0.001);
            offset(*q, [-(b[1] - a[1]) / l, (b[0] - a[0]) / l], d)
        })
        .collect()
}
fn subpath(points: &[P], start: f64, end: f64) -> Vec<P> {
    let mut out = vec![station(points, start).0];
    let mut s = 0.;
    for w in points.windows(2) {
        s += dist(w[0], w[1]);
        if s > start && s < end {
            out.push(w[1]);
        }
    }
    out.push(station(points, end).0);
    out
}
pub(super) fn draw(painter: &mut Painter, a: &Value, chart: bool) {
    let raw = &a["props"];
    let id = strv(raw, "mark_type", strv(raw, "marking_type", "HOLD_A"));
    let points = path_points(a);
    if points.is_empty() {
        return;
    }
    if raw["lead_crossing_hidden"] == true {
        return;
    }
    let Some(spec) = spec(id) else {
        painter.text(
            points[0],
            strv(raw, "text", id),
            num(raw, "text_height", num(raw, "height", 4.)),
            if chart { "#333333" } else { YELLOW },
            num(raw, "rotation", 0.),
        );
        return;
    };
    let mut props = spec["defaults"].clone();
    for (k, v) in raw.as_object().into_iter().flatten() {
        props[k] = v.clone();
    }
    let p = &props;
    let shape = strv(spec, "shape", "");
    let width = num(p, "width", 18.).max(0.01);
    let lw = num(p, "line_width", 0.15).max(0.001);
    let h = num(
        raw,
        "text_height",
        num(raw, "height", num(p, "text_height", 4.)),
    )
    .max(0.01);
    let end = *points.last().unwrap();
    let length = dist(points[0], end);
    let angle = if length > 0.001 {
        (end[1] - points[0][1])
            .atan2(end[0] - points[0][0])
            .to_degrees()
    } else {
        0.
    } + num(p, "rotation", 0.);
    let t = angle.to_radians();
    let mut m = Mark {
        painter,
        origin: points[0],
        u: [t.cos(), t.sin()],
        v: [-t.sin(), t.cos()],
        angle,
    };
    let color = strv(
        p,
        "color",
        if id.starts_with("RWY") || id == "THRESHOLD_BAR" {
            WHITE
        } else {
            YELLOW
        },
    );
    let text = strv(p, "text", "");
    if shape.starts_with("lead_") {
        let mut lead = props.clone();
        lead["lead_only"] = json!(true);
        lead["lead_type"] = json!(shape.trim_start_matches("lead_").to_uppercase());
        lead["lead_radius"] = json!(width);
        lead["stand_number"] = json!(if text.is_empty() { "101" } else { text });
        lead["number_height"] = json!(h);
        let end = m.xy([100_f64.max(width * 4.), 0.]);
        stands::draw(
            m.painter,
            &json!({"points":[points[0],end],"props":lead}),
            false,
            chart,
        );
        return;
    }
    let total = editing::route_length(&points);
    if id == "ICAO_AUX_LEAD" {
        m.painter.line(
            &points,
            color,
            lw,
            &[num(p, "dash", 2.).max(0.01), num(p, "gap", 2.).max(0.01)],
        );
        if total >= 2. {
            let tip = 12_f64.min(total * 0.65);
            let (q, u) = station(&points, tip);
            let reach = 2_f64.min(tip * 0.5);
            let v = [-u[1], u[0]];
            m.painter.line(
                &[
                    offset(offset(q, u, -reach), v, -reach * 0.5),
                    q,
                    offset(offset(q, u, -reach), v, reach * 0.5),
                ],
                color,
                lw,
                &[],
            );
        }
        return;
    }
    if id == "LEAD_IN" && p["icao_arrow"] == true && total >= 2. {
        let tip = 12_f64.min(total * 0.65);
        let neck = tip - 2.5_f64.min(tip * 0.35);
        let stem = (lw / 2.).max(0.28);
        let shoulder = stem + 0.85_f64.min(tip * 0.15);
        let profile = [
            (0., -stem),
            (neck, -stem),
            (neck, -shoulder),
            (tip, 0.),
            (neck, shoulder),
            (neck, stem),
            (0., stem),
        ];
        let poly: Vec<P> = profile
            .iter()
            .map(|(s, d)| {
                let (q, t) = station(&points, *s);
                offset(q, [-t[1], t[0]], *d)
            })
            .collect();
        m.painter.polygon(&poly, YELLOW, BLACK, 0.13);
        if total > tip + 0.8 {
            m.painter
                .line(&subpath(&points, tip + 0.8, total), YELLOW, lw, &[]);
        }
        return;
    }
    match shape {
        "heli_safety" => m.painter.line(&points, "#2580cf", lw, &[]),
        "road_arrow" => {
            let l = num(p, "arrow_length", 4.).max(0.1);
            let half = width / 2.;
            let stem = width * 0.12;
            m.poly(
                &[
                    [-l / 2., -stem],
                    [l * 0.15, -stem],
                    [l * 0.15, -half],
                    [l / 2., 0.],
                    [l * 0.15, half],
                    [l * 0.15, stem],
                    [-l / 2., stem],
                ],
                WHITE,
                "none",
                0.,
            );
        }
        "line" | "dash" | "safety" | "road_edge" | "pushback" => {
            let c = match shape {
                "safety" => RED,
                "road_edge" | "pushback" => WHITE,
                _ => color,
            };
            let dash = if shape == "dash" || shape == "pushback" || num(p, "dash", 0.) > 0. {
                vec![num(p, "dash", 1.).max(0.01), num(p, "gap", 1.).max(0.01)]
            } else {
                vec![]
            };
            m.painter.line(&points, c, lw, &dash);
        }
        "rwy_center" => {
            let extent = editing::route_length(&points);
            let mut best = None;
            for n in 2..=(extent / 30.) as usize {
                let n = n as f64;
                let lo = 50_f64.max(extent / n);
                let hi = 75_f64
                    .min((extent - 30.) / (n - 1.))
                    .min(2. * extent / (2. * n - 1.));
                if hi + 1e-9 >= lo {
                    let seg = extent - (n - 1.) * hi;
                    let gap = n * hi - extent;
                    let score = (seg - gap).abs();
                    if best.map_or(true, |(s, _, _, _)| score < s) {
                        best = Some((score, n as usize, seg, gap));
                    }
                }
            }
            let (_, count, seg, gap) =
                best.unwrap_or((0., if extent >= 30. { 1 } else { 0 }, extent, 0.));
            for i in 0..count {
                m.painter.line(
                    &subpath(
                        &points,
                        i as f64 * (seg + gap),
                        i as f64 * (seg + gap) + seg,
                    ),
                    WHITE,
                    lw,
                    &[],
                );
            }
        }
        "double" | "wingtip" | "stagger" | "enhanced" => {
            if shape == "enhanced" {
                m.painter.line(&points, YELLOW, lw, &[]);
            }
            let d = if shape == "enhanced" {
                0.3
            } else if shape == "stagger" {
                lw / 2.
            } else {
                (num(p, "spacing", 0.15) + lw) / 2.
            };
            for side in [-1., 1.] {
                let path = offset_path(&points, side * d);
                let c = if shape == "wingtip" || shape == "stagger" {
                    WHITE
                } else {
                    YELLOW
                };
                if shape == "stagger" {
                    let dash = num(p, "dash", 0.75).max(0.01);
                    let gap = num(p, "gap", 0.75).max(0.01);
                    let mut s = if side < 0. { 0. } else { dash };
                    let total = editing::route_length(&path);
                    while s < total {
                        m.painter
                            .line(&subpath(&path, s, (s + dash).min(total)), c, lw, &[]);
                        s += dash + gap;
                    }
                } else {
                    m.painter.line(
                        &path,
                        c,
                        if shape == "enhanced" { 0.15 } else { lw },
                        if shape == "enhanced" { &[3., 1.] } else { &[] },
                    );
                }
            }
        }
        "rwy_number" => {
            let upper = text.to_uppercase();
            let (number, suffix) = if upper.len() == 3 && upper.is_ascii() {
                upper.split_at(2)
            } else {
                (upper.as_str(), "")
            };
            m.text(number, 0., 0., WHITE, h);
            if !suffix.is_empty() {
                m.text(suffix, -h * 15. / 9., 0., WHITE, h);
            }
        }
        "threshold" => {
            let n = match width as i32 {
                18 => 4,
                23 => 6,
                30 => 8,
                45 => 12,
                60 => 16,
                _ => (2. * (width / 7.2).round()).clamp(2., 16.) as usize,
            };
            let sw = 1.8_f64.min(width.min(54.) / (2 * n) as f64);
            for side in [-1., 1.] {
                for j in 0..n / 2 {
                    let y = side * (1.5 * sw + j as f64 * 2. * sw);
                    m.rect(0., y - sw / 2., 45., y + sw / 2., WHITE, "none", 0.);
                }
            }
        }
        "arrow" | "arrow_heads" => {
            if shape == "arrow" {
                m.line(&[[30., 0.], [10., 0.]], WHITE, 0.3, &[]);
                m.line(
                    &[[18., -width / 2.], [30., 0.], [18., width / 2.]],
                    WHITE,
                    1.,
                    &[],
                );
            } else {
                let count = match width as i32 {
                    18 | 23 => 3,
                    30 => 4,
                    60 => 7,
                    _ => 5,
                };
                for i in 0..count {
                    let y = (i as f64 - (count - 1) as f64 / 2.) * width / count as f64;
                    m.line(&[[-12., y - 2.], [0., y], [-12., y + 2.]], WHITE, 1., &[]);
                }
            }
        }
        "aim" => {
            let lda = num(p, "lda", 2400.);
            let (l, w, gap) = if lda < 800. {
                (30., 4., 6.)
            } else if lda < 1200. {
                (30., 6., 9.)
            } else {
                (45., 6., 18.)
            };
            for side in [-1., 1.] {
                m.rect(
                    0.,
                    side * num(p, "aim_gap", gap) / 2.,
                    num(p, "aim_length", l),
                    side * (num(p, "aim_gap", gap) / 2. + num(p, "aim_width", w)),
                    WHITE,
                    "none",
                    0.,
                );
            }
        }
        "tdz" => {
            let coded = p["coded"] == true;
            let bars = if coded {
                num(p, "bars", 3.).clamp(1., 3.) as usize
            } else {
                1
            };
            let w = if coded { 1.8 } else { 3. };
            for side in [-1., 1.] {
                for j in 0..bars {
                    let y = side * (width / 2. + j as f64 * (w + 1.5));
                    m.rect(0., y, 22.5, y + side * w, WHITE, "none", 0.);
                }
            }
        }
        "circle" | "bridge_home" | "vor" | "helipad" => {
            m.circle(
                ((width - lw) / 2.).max(0.001),
                if shape == "bridge_home" {
                    RED
                } else if shape == "helipad" {
                    YELLOW
                } else {
                    WHITE
                },
                lw,
                "none",
            );
            if shape == "helipad" {
                m.text("H", 0., 0., YELLOW, h.min(width * 0.35));
            }
            if shape == "vor" && p["directional"] == true {
                let tip = width / 2. + 6.;
                m.line(&[[-width / 2., 0.], [tip, 0.]], WHITE, 0.15, &[]);
                m.poly(
                    &[[tip, 0.], [tip - 2., -0.25], [tip - 2., 0.25]],
                    WHITE,
                    "none",
                    0.,
                );
            }
        }
        "chevrons" => {
            let length = num(p, "surface_length", 90.).max(0.);
            m.rect(
                0.,
                -width / 2.,
                length,
                width / 2.,
                strv(p, "surface_color", "#655e50"),
                "none",
                0.,
            );
            if length >= 60. {
                let mut x = width / 2.;
                while x <= length - 6. {
                    m.line(
                        &[
                            [x - width / 2., -width / 2.],
                            [x, 0.],
                            [x - width / 2., width / 2.],
                        ],
                        YELLOW,
                        lw.max(0.9),
                        &[],
                    );
                    x += 30.;
                }
            }
        }
        "hold_a" | "hold_b" | "intermediate_point" => {
            if p["background"] == true {
                m.rect(
                    -1.15,
                    -width / 2. - 0.1,
                    1.15,
                    width / 2. + 0.1,
                    BLACK,
                    "none",
                    0.,
                );
            }
            if shape == "hold_a" {
                for x in [-0.9, -0.3, 0.3, 0.9] {
                    m.line(
                        &[[x, -width / 2.], [x, width / 2.]],
                        YELLOW,
                        0.3,
                        if x > 0. { &[0.9, 0.9] } else { &[] },
                    );
                }
            } else if shape == "hold_b" {
                for x in [-0.9, 0.9] {
                    m.line(&[[x, -width / 2.], [x, width / 2.]], YELLOW, 0.3, &[]);
                }
                let mut y = -width / 2.;
                while y < width / 2. {
                    for d in [0., 0.6] {
                        if y + d < width / 2. {
                            m.rect(
                                -0.9,
                                y + d,
                                0.9,
                                (y + d + 0.3).min(width / 2.),
                                YELLOW,
                                "none",
                                0.,
                            );
                        }
                    }
                    y += 3.9;
                }
                if width > 60. {
                    let count = (width / 45.).ceil() as usize;
                    for i in 0..=count {
                        m.text(
                            strv(p, "category", "CAT II"),
                            -2.05,
                            -width / 2. + width * i as f64 / count as f64,
                            YELLOW,
                            1.8,
                        );
                    }
                }
            } else {
                m.line(
                    &[[0., -width / 2.], [0., width / 2.]],
                    YELLOW,
                    lw,
                    &[0.9, 0.9],
                );
            }
        }
        "max_span" => {
            // Older ACP files encode the limit only in their label text.
            let legacy = text
                .split(|c: char| !c.is_ascii_digit() && c != '.')
                .find_map(|s| s.parse::<f64>().ok());
            let configured = num(p, "maxspan", 36.);
            let span = if configured == 36. {
                legacy.unwrap_or(configured)
            } else {
                configured
            };
            let value = format!("{} m", span);
            let body = 9.5 * h / 4.;
            let tw = (7. * h * 0.4).max(value.chars().count() as f64 * h * 0.4) + 1.;
            m.rect(
                -body / 2.,
                -tw / 2.,
                body / 2.,
                tw / 2.,
                if p["background"] == false {
                    "none"
                } else {
                    BLACK
                },
                YELLOW,
                0.1,
            );
            m.text("MAX SPAN", body / 4., 0., YELLOW, h);
            m.painter.items.last_mut().unwrap()["text_width"] = json!(7. * h * 0.4);
            m.text(&value, -body / 4., 0., YELLOW, h);
        }
        "red_label" | "black_label" | "yellow_label" => {
            let (fg, bg) = match shape {
                "red_label" => (WHITE, RED),
                "black_label" => (YELLOW, BLACK),
                _ => (BLACK, YELLOW),
            };
            let value = text.replace('\n', " / ");
            let rows: Vec<_> = value.split(" / ").collect();
            let margin = num(p, "margin", 0.5);
            let tw = rows.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f64
                * h
                * num(p, "character_ratio", 0.4);
            let body = rows.len() as f64 * h + (rows.len() - 1) as f64 * 0.5;
            let panel = (tw + 2. * margin).max(num(p, "mandatory_panel_width", 0.));
            if p["background"] != false {
                m.rect(
                    -body / 2. - margin,
                    -panel / 2.,
                    body / 2. + margin,
                    panel / 2.,
                    bg,
                    fg,
                    0.05,
                );
            }
            for (i, row) in rows.iter().enumerate() {
                m.text(row, body / 2. - h / 2. - i as f64 * (h + 0.5), 0., fg, h);
            }
        }
        "stand_number" => {
            let body = num(p, "body_length", 5. * h / 4.);
            let head = num(p, "head_length", 2. * h / 4.);
            let half = h.max(text.chars().count() as f64 * h * 0.4) / 2. + 0.5;
            let mut poly = vec![
                [-body / 2., -half],
                [body / 2., -half],
                [body / 2., half],
                [-body / 2., half],
            ];
            if p["rectangular_number"] != true {
                poly.insert(2, [body / 2. + head, 0.]);
            }
            m.poly(&poly, YELLOW, BLACK, 0.1);
            m.text(text, 0., 0., BLACK, h);
        }
        "unguided_stop" => {
            let lw = lw.clamp(0.15, 0.3);
            m.line(&[[0., -1.], [0., 1.]], YELLOW, lw, &[]);
            m.line(&[[-2., 0.], [2., 0.]], YELLOW, lw, &[]);
            let length = num(p, "stop_board_length14", 6.).max(0.1);
            let top = num(p, "stop_board_offset", 11.);
            m.line(&[[0., top - length], [0., top]], YELLOW, lw, &[]);
            m.rect(0.1, top - 2.5, 2.6, top, BLACK, "none", 0.);
            m.text("STOP", 1.35, top - 1.25, YELLOW, 2.);
            m.painter.items.last_mut().unwrap()["text_width"] = json!(2.5);
        }
        "turn_start" | "stop" | "push_wait" => {
            let c = if shape == "push_wait" { WHITE } else { YELLOW };
            m.line(&[[0., -width / 2.], [0., width / 2.]], c, lw.max(0.15), &[]);
            if shape == "push_wait" {
                m.line(&[[-1., 0.], [0., 0.]], c, lw, &[]);
            }
            if shape == "stop" && p["stop_shape"] != "BAR" {
                m.line(
                    &[
                        [-2., 0.],
                        [if p["stop_shape"] == "CROSS" { 2. } else { 0. }, 0.],
                    ],
                    c,
                    lw.max(0.15),
                    &[],
                );
            }
            if shape == "turn_start" {
                m.line(
                    &[[0., width / 2. - 2.], [0., width / 2.], [-2., width / 2.]],
                    c,
                    lw,
                    &[],
                );
            }
        }
        "shoulder_bars" => {
            let total = editing::route_length(&points);
            let mut s = 0.;
            while s <= total {
                let (q, t) = station(&points, s);
                m.painter
                    .line(&[q, offset(q, [-t[1], t[0]], width)], YELLOW, lw, &[]);
                s += num(p, "spacing", 15.).max(0.1);
            }
        }
        "red_hatch" | "white_hatch" | "white_area" | "temp_wait" | "pallets" => {
            let c = if shape == "red_hatch" { RED } else { WHITE };
            let mut outline = points.clone();
            outline.push(points[0]);
            if p["omit_outline"] != true {
                m.painter.line(
                    &outline,
                    c,
                    lw,
                    if shape == "temp_wait" {
                        &[1., 0.5]
                    } else if id == "SAFETY_OVERLAP" {
                        &[0.5, 1.]
                    } else {
                        &[]
                    },
                );
            }
            if matches!(shape, "red_hatch" | "white_hatch" | "pallets") && points.len() > 2 {
                let angle = num(
                    p,
                    "hatch_angle",
                    if shape == "pallets" { angle } else { 45. },
                )
                .to_radians();
                let u = [angle.cos(), angle.sin()];
                let v = [-u[1], u[0]];
                let local: Vec<P> = points
                    .iter()
                    .map(|q| [q[0] * u[0] + q[1] * u[1], q[0] * v[0] + q[1] * v[1]])
                    .collect();
                let lo = local.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
                let hi = local.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
                let pitch =
                    (num(p, "spacing", 2.) + if shape == "pallets" { 0. } else { lw }).max(0.1);
                let mut y =
                    (lo / pitch).floor() * pitch + num(p, "hatch_phase", 0.).rem_euclid(pitch);
                while y <= hi {
                    let mut hits = vec![];
                    for i in 0..local.len() {
                        let a = local[i];
                        let b = local[(i + 1) % local.len()];
                        if (a[1] <= y && y < b[1]) || (b[1] <= y && y < a[1]) {
                            hits.push(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
                        }
                    }
                    hits.sort_by(f64::total_cmp);
                    for pair in hits.chunks_exact(2) {
                        m.painter.line(
                            &[
                                [pair[0] * u[0] + y * v[0], pair[0] * u[1] + y * v[1]],
                                [pair[1] * u[0] + y * v[0], pair[1] * u[1] + y * v[1]],
                            ],
                            c,
                            lw,
                            &[],
                        );
                    }
                    y += pitch;
                }
            }
            if !text.is_empty() {
                let center = [
                    points.iter().map(|q| q[0]).sum::<f64>() / points.len() as f64,
                    points.iter().map(|q| q[1]).sum::<f64>() / points.len() as f64,
                ];
                m.painter.text(center, text, h, c, 0.);
            }
        }
        "chocks" => {
            m.rect(
                -width / 2. + 0.075,
                -width / 2. + 0.075,
                width / 2. - 0.075,
                width / 2. - 0.075,
                "none",
                WHITE,
                0.15,
            );
            m.text(text, 0., 0., WHITE, h);
        }
        "pit" | "hydrant" => {
            if shape == "hydrant" {
                let r = (width + 0.4) / 2.;
                let square = vec![m.xy([-r, -r]), m.xy([r, -r]), m.xy([r, r]), m.xy([-r, r])];
                let hole: Vec<P> = (0..96)
                    .map(|i| {
                        let t = i as f64 * std::f64::consts::TAU / 96.;
                        m.xy([width / 2. * t.cos(), width / 2. * t.sin()])
                    })
                    .collect();
                m.painter.polygon(&square, RED, "none", 0.);
                m.painter.items.last_mut().unwrap()["rings"] = json!([square, hole]);
            } else {
                m.circle((width + 0.4 - lw) / 2., RED, lw, "none");
            }
            m.text(text, (width + 0.4) / 2. + 0.2 + h / 2., 0., WHITE, h);
        }
        "blast" => {
            let half = width / 3_f64.sqrt();
            let triangle = [[width / 2., 0.], [-width / 2., -half], [-width / 2., half]];
            m.poly(&triangle, RED, "none", 0.);
            let center = -width / 6.;
            let ratio = (1. - 0.02 / (width / 3.)).max(0.1);
            m.poly(
                &triangle.map(|q| [center + (q[0] - center) * ratio, q[1] * ratio]),
                "none",
                WHITE,
                0.004,
            );
            let chars: Vec<char> = text.chars().collect();
            let cut = (chars.len() + 1) / 2;
            for (i, row) in [&chars[..cut], &chars[cut..]].iter().enumerate() {
                m.text(
                    &row.iter().collect::<String>(),
                    width * (0.08 - 0.18 * i as f64),
                    0.,
                    WHITE,
                    h.min(width * 0.15),
                );
                m.painter.items.last_mut().unwrap()["text_width"] = json!(width * 0.45);
            }
            m.poly(
                &[
                    [-width * 0.35, -width * 0.24],
                    [-width * 0.35, width * 0.04],
                    [-width * 0.28, width * 0.12],
                    [-width * 0.20, width * 0.04],
                    [-width * 0.20, -width * 0.24],
                ],
                WHITE,
                "none",
                0.,
            );
            for spread in [-0.10, 0., 0.10] {
                m.line(
                    &[
                        [-width * 0.275, width * 0.12],
                        [-width * (0.275 + spread), width * 0.28],
                    ],
                    WHITE,
                    0.008,
                    &[],
                );
            }
        }
        "zebra" => {
            let depth = num(p, "crossing_depth14", 4.);
            let stripe = num(p, "stripe_width14", 0.4).max(0.01);
            let step = (stripe + num(p, "spacing", 0.6)).max(0.1);
            let shear = num(p, "crossing_skew13", 0.).to_radians().tan();
            let mut y = -width / 2.;
            while y < width / 2. - 1e-7 {
                let y1 = (y + stripe).min(width / 2.);
                m.poly(
                    &[
                        [-depth / 2. + y * shear, y],
                        [depth / 2. + y * shear, y],
                        [depth / 2. + y1 * shear, y1],
                        [-depth / 2. + y1 * shear, y1],
                    ],
                    WHITE,
                    "none",
                    0.,
                );
                y += step;
            }
        }
        "road_stop" => {
            m.line(&[[0., -width / 2.], [0., width / 2.]], WHITE, lw, &[]);
            if p["red_background"] != false {
                m.rect(-4.75, -1., -1.25, 1., RED, "none", 0.);
            }
            m.text(text, -3., 0., WHITE, h);
        }
        "speed" => {
            m.circle((width - lw) / 2., RED, lw, WHITE);
            m.text(text, 0., 0., BLACK, h);
        }
        "closed_rwy" => {
            let length = 36. * width / 14.5;
            let bar = 1.8 * width / 14.5;
            let mut thickness = bar;
            for _ in 0..12 {
                thickness = bar * (1. + ((width - thickness) / length).powi(2)).sqrt();
            }
            for s in [-1., 1.] {
                m.poly(
                    &[
                        [-length / 2., s * (-width / 2.)],
                        [-length / 2., s * (-width / 2. + thickness)],
                        [length / 2., s * width / 2.],
                        [length / 2., s * (width / 2. - thickness)],
                    ],
                    WHITE,
                    "none",
                    0.,
                );
            }
        }
        "closed_twy" => {
            for s in [-1., 1.] {
                let half = width / (2. * 2_f64.sqrt());
                let a = [-half, -s * half];
                let b = [half, s * half];
                let bar = width / 6.;
                let n = [-s / 2_f64.sqrt(), 1. / 2_f64.sqrt()];
                m.poly(
                    &[
                        offset(a, n, bar / 2.),
                        offset(b, n, bar / 2.),
                        offset(b, n, -bar / 2.),
                        offset(a, n, -bar / 2.),
                    ],
                    YELLOW,
                    "none",
                    0.,
                );
            }
        }
        _ => {
            m.text(text, 0., 0., color, h);
        }
    }
}
