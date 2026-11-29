// SPDX-License-Identifier: GPL-3.0-only
//! Apron presets adapted from upstream apron_markings.py by 刃下狼血.
use super::*;

pub(super) fn hatch(points: &[P], pitch: f64, angle: f64, phase: f64) -> Vec<[P; 2]> {
    let t = angle.to_radians();
    let u = [t.cos(), t.sin()];
    let v = [-u[1], u[0]];
    let local: Vec<P> = points
        .iter()
        .map(|q| [q[0] * u[0] + q[1] * u[1], q[0] * v[0] + q[1] * v[1]])
        .collect();
    let lo = local.iter().map(|q| q[1]).fold(f64::INFINITY, f64::min);
    let hi = local.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
    let pitch = pitch.max(0.1);
    let mut y = (lo / pitch).floor() * pitch + phase.rem_euclid(pitch);
    let mut out = vec![];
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
            out.push([
                [pair[0] * u[0] + y * v[0], pair[0] * u[1] + y * v[1]],
                [pair[1] * u[0] + y * v[0], pair[1] * u[1] + y * v[1]],
            ]);
        }
        y += pitch;
    }
    out
}

// Cut the full stroke envelope around the home circle, including half the ink width.
fn outside_circle(segment: [P; 2], center: P, radius: f64) -> Vec<[P; 2]> {
    let length = dist(segment[0], segment[1]);
    if length < 1e-9 {
        return vec![];
    }
    let u = [
        (segment[1][0] - segment[0][0]) / length,
        (segment[1][1] - segment[0][1]) / length,
    ];
    let d = [center[0] - segment[0][0], center[1] - segment[0][1]];
    let along = d[0] * u[0] + d[1] * u[1];
    let normal = d[0] * u[1] - d[1] * u[0];
    if normal.abs() >= radius {
        return vec![segment];
    }
    let reach = (radius * radius - normal * normal).sqrt();
    let a = (along - reach).clamp(0., length);
    let b = (along + reach).clamp(0., length);
    let mut out = vec![];
    if a > 1e-9 {
        out.push([segment[0], offset(segment[0], u, a)]);
    }
    if b < length - 1e-9 {
        out.push([offset(segment[0], u, b), segment[1]]);
    }
    out
}

pub(super) fn draw(m: &mut Mark<'_>, p: &Value, shape: &str, points: &[P]) {
    let lw = num(p, "line_width", 0.125).max(0.001);
    let width = num(p, "width", 4.).max(0.01);
    let height = num(p, "text_height", 0.75).max(0.01);
    if shape == "apron_vehicle" {
        let length = num(p, "bay_length", 10.).max(lw);
        let x = length / 2. - lw / 2.;
        let y = (width - lw).max(0.01) / 2.;
        m.rect(-x, -y, x, y, "none", WHITE, lw);
        if p["direction_arrow"] != false {
            let tip = length / 2. - 0.4;
            let arm = 1.5_f64.min((width - 0.3).max(0.01) / 3_f64.sqrt());
            m.line(
                &[
                    [tip - arm / 2., -arm * 3_f64.sqrt() / 2.],
                    [tip, 0.],
                    [tip - arm / 2., arm * 3_f64.sqrt() / 2.],
                ],
                WHITE,
                lw,
                &[],
            );
        }
        let text = strv(p, "text", "车辆");
        m.text(text, -length * 0.15, 0., WHITE, height);
        m.painter.items.last_mut().unwrap()["text_width"] = json!((width - 0.5)
            .max(0.01)
            .min((text.chars().count() as f64 * height * 0.65).max(height)));
        return;
    }
    if points.len() < 3 {
        return;
    }
    let center = [
        points.iter().map(|q| q[0]).sum::<f64>() / points.len() as f64,
        points.iter().map(|q| q[1]).sum::<f64>() / points.len() as f64,
    ];
    let mut outline = points.to_vec();
    outline.push(points[0]);
    m.painter.line(
        &outline,
        if shape == "apron_bridge" { RED } else { WHITE },
        lw,
        if shape == "apron_temp" {
            &[1., 1.]
        } else {
            &[]
        },
    );
    if shape == "apron_bridge" {
        let home = pts(&json!([p["home_center"]])).first().copied().unwrap_or([
            center[0] + m.u[0] * num(p, "home_dx", 0.) + m.v[0] * num(p, "home_dy", 0.),
            center[1] + m.u[1] * num(p, "home_dx", 0.) + m.v[1] * num(p, "home_dy", 0.),
        ]);
        let diameter = num(p, "home_diameter", 3.).max(lw);
        let show = p["show_home"] == true;
        for segment in hatch(points, num(p, "spacing", 2.) + lw, 45., 0.) {
            for part in if show {
                outside_circle(segment, home, diameter / 2. + lw / 2.)
            } else {
                vec![segment]
            } {
                m.painter.line(&part, RED, lw, &[]);
            }
        }
        if show {
            if p["home_white19"] == true {
                let circle: Vec<P> = (0..96)
                    .map(|i| {
                        let t = i as f64 * std::f64::consts::TAU / 96.;
                        [
                            home[0] + diameter / 2. * t.cos(),
                            home[1] + diameter / 2. * t.sin(),
                        ]
                    })
                    .collect();
                m.painter.polygon(&circle, WHITE, "none", 0.);
            }
            let circle: Vec<P> = (0..96)
                .map(|i| {
                    let t = i as f64 * std::f64::consts::TAU / 96.;
                    [
                        home[0] + (diameter - lw) / 2. * t.cos(),
                        home[1] + (diameter - lw) / 2. * t.sin(),
                    ]
                })
                .collect();
            m.painter.polygon(&circle, "none", RED, lw);
        }
        return;
    }
    if shape == "apron_transfer" {
        for segment in hatch(points, num(p, "row_spacing", 2.), m.angle, 0.) {
            let mid = [
                (segment[0][0] + segment[1][0]) / 2.,
                (segment[0][1] + segment[1][1]) / 2.,
            ];
            let edge_dist = (0..points.len())
                .map(|i| {
                    dist(
                        editing::project(&[points[i], points[(i + 1) % points.len()]], mid).1,
                        mid,
                    )
                })
                .fold(f64::INFINITY, f64::min);
            if edge_dist > 0.2 {
                m.painter.line(&segment, WHITE, lw, &[1., 1.]);
            }
        }
    }
    let value = strv(p, "text", "");
    let value = if value.is_empty() {
        if shape == "apron_transfer" {
            "车辆中转区"
        } else {
            "临时作业等待区"
        }
    } else {
        value
    };
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        let length = dist(a, b);
        if length < 2. {
            continue;
        }
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        let mut n = [-u[1], u[0]];
        let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
        if (center[0] - mid[0]) * n[0] + (center[1] - mid[1]) * n[1] < 0. {
            n = [-n[0], -n[1]];
        }
        m.painter.text(
            offset(mid, n, 0.5 + height / 2.),
            value,
            height,
            WHITE,
            u[1].atan2(u[0]).to_degrees(),
        );
        m.painter.items.last_mut().unwrap()["text_width"] =
            json!((length - 1.).min(value.chars().count() as f64 * height * 0.9));
    }
}
