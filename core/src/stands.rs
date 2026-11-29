// SPDX-License-Identifier: GPL-3.0-only
//! Stand geometry adapted from Airport Canvas stand_layout9.py / stand11.py /
//! stand12.py / stand15.py by 刃下狼血, with native metre-based drawing primitives.
use super::*;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_exit_binding_geometry_and_history() {
        let mut e = Engine::default();
        let taxi = e.request(json!({"op":"add","kind":"TAXIWAY","points":[[-150,100],[150,100]],"props":{"corner_radius":0}})).unwrap()["id"].as_str().unwrap().to_owned();
        let stand = e
            .request(json!({"op":"add","kind":"REMOTE_STAND","points":[[0,-60],[0,0]]}))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let before = e.doc.clone();
        e.request(json!({"op":"bind","id":stand,"parent":taxi,"exit":true,"station":200}))
            .unwrap();
        assert_eq!(
            e.doc["assets"][&stand]["points"],
            before["assets"][&stand]["points"]
        );
        let paths = exit_lines(&e.doc["assets"][&stand], &e.doc);
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[1].last(), Some(&[25., 100.]));
        assert_eq!(paths[2].last(), Some(&[75., 100.]));
        e.request(json!({"op":"undo"})).unwrap();
        assert_eq!(e.doc, before);
        e.request(json!({"op":"redo"})).unwrap();
        e.request(json!({"op":"update","id":stand,"props":{"exit_direction":"LEFT"}}))
            .unwrap();
        assert_eq!(
            exit_lines(&e.doc["assets"][&stand], &e.doc)[1].last(),
            Some(&[25., 100.])
        );
        e.request(json!({"op":"update","id":stand,"props":{"exit_vertices69":[[20,5],[60,10]]}}))
            .unwrap();
        e.request(json!({"op":"update","id":taxi,"points":[[-150,120],[150,120]]}))
            .unwrap();
        let paths = exit_lines(&e.doc["assets"][&stand], &e.doc);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].last(), Some(&[50., 120.]));
        e.request(json!({"op":"split","id":taxi})).unwrap();
        assert_ne!(e.doc["assets"][&stand]["props"]["exit_asset"], taxi);
        assert_eq!(
            exit_lines(&e.doc["assets"][&stand], &e.doc)[0].last(),
            Some(&[50., 120.])
        );
        let acp = e.request(json!({"op":"export_acp"})).unwrap();
        e.request(json!({"op":"load","document":acp})).unwrap();
        assert_eq!(
            exit_lines(&e.doc["assets"][&stand], &e.doc)[0].last(),
            Some(&[50., 120.])
        );
    }
}
/// Remote exit geometry follows upstream stand15, in the stand's stop-local frame.
pub(super) fn exit_lines(a: &Value, doc: &Value) -> Vec<Vec<P>> {
    let points = pts(&a["points"]);
    if points.len() < 2 {
        return vec![];
    }
    let props = &a["props"];
    let stop = *points.last().unwrap();
    let start = if props["stand_polyline"] == true {
        points[points.len() - 2]
    } else {
        points[0]
    };
    let length = dist(start, stop).max(0.01);
    let u = [(stop[0] - start[0]) / length, (stop[1] - start[1]) / length];
    let n = [-u[1], u[0]];
    let world = |q: P| {
        [
            stop[0] + u[0] * q[0] + n[0] * q[1],
            stop[1] + u[1] * q[0] + n[1] * q[1],
        ]
    };
    let path = path_points(&doc["assets"][strv(props, "exit_asset", "")]);
    let total = editing::route_length(&path);
    let s = num(props, "exit_station", 0.).clamp(0., total);
    let mut vertices = pts(&props["exit_vertices69"]);
    if !vertices.is_empty() {
        vertices = vertices.into_iter().map(world).collect();
        if path.len() > 1 {
            *vertices.last_mut().unwrap() = station(&path, s).0;
        }
        vertices.insert(0, stop);
        return if editing::route_length(&vertices) > 0.01 {
            vec![rounded(&vertices, num(props, "lead_radius", 20.))]
        } else {
            vec![]
        };
    }
    if path.len() < 2 {
        return vec![];
    }
    let (join, tangent) = station(&path, s);
    let reach = 25_f64.min(dist(stop, join) * 0.55);
    let fork = world(
        props["exit_fork_offset"]
            .as_array()
            .filter(|v| v.len() == 2)
            .map(|v| [v[0].as_f64().unwrap_or(reach), v[1].as_f64().unwrap_or(0.)])
            .unwrap_or([reach, 0.]),
    );
    let d = dist(stop, fork);
    let heading = if d > 0.01 {
        [(fork[0] - stop[0]) / d, (fork[1] - stop[1]) / d]
    } else {
        u
    };
    let left = if tangent[0] * n[0] + tangent[1] * n[1] >= 0. {
        1.
    } else {
        -1.
    };
    let signs = match strv(props, "exit_direction", "BOTH") {
        "LEFT" => vec![left],
        "RIGHT" => vec![-left],
        _ => vec![-1., 1.],
    };
    let mut arms = vec![];
    for sign in signs {
        let end_s = (s + sign * reach).clamp(0., total);
        if (end_s - s).abs() < 0.5 {
            continue;
        }
        let (end, t) = station(&path, end_s);
        let h = dist(fork, end) * 0.35;
        arms.push(editing::cubic(
            fork,
            offset(fork, heading, h),
            offset(end, t, -sign * h),
            end,
        ));
    }
    if arms.is_empty() {
        vec![vec![stop, join]]
    } else {
        arms.insert(0, vec![stop, fork]);
        arms
    }
}
pub(super) fn draw(p: &mut Painter, a: &Value, doc: &Value, night: bool, chart: bool) {
    let points = pts(&a["points"]);
    if points.len() < 2 {
        return;
    }
    let props = &a["props"];
    let origin = points[0];
    let end = *points.last().unwrap();
    let previous = if props["stand_polyline"] == true {
        points[points.len() - 2]
    } else {
        origin
    };
    let length = dist(previous, end).max(0.01);
    let u = [
        (end[0] - previous[0]) / length,
        (end[1] - previous[1]) / length,
    ];
    let v = [-u[1], u[0]];
    let world = |q: P| {
        [
            origin[0] + u[0] * q[0] + v[0] * q[1],
            origin[1] + u[1] * q[0] + v[1] * q[1],
        ]
    };
    let at_end = |x: f64, y: f64| [end[0] + u[0] * x + v[0] * y, end[1] + u[1] * x + v[1] * y];
    let yellow = if chart { "#333333" } else { "#ffdc63" };
    let text = strv(props, "stand_number", strv(a, "name", "101"));
    let h = num(props, "number_height", 4.).max(0.5);
    let kind = strv(props, "lead_type", "A");
    let lead_only = props["lead_only"] == true;
    let requested_radius = num(props, "lead_radius", 35.).max(1.);
    let r = if lead_only {
        requested_radius
    } else {
        requested_radius.min(((length - 18.) * 0.7).max(2.))
    };
    let sides: Vec<f64> = match strv(props, "lead_direction", "BOTH") {
        "LEFT" => vec![1.],
        "RIGHT" => vec![-1.],
        _ => vec![-1., 1.],
    };
    let mut paths: Vec<Vec<P>> = vec![];
    let mut labels: Vec<(P, f64)> = vec![];
    if props["stand_polyline"] == true {
        paths.push(points.clone());
        labels.push((at_end(-length * 0.35, 0.), u[1].atan2(u[0]).to_degrees()));
    } else if kind == "B" {
        for side in &sides {
            let arc: Vec<P> = (0..=64)
                .map(|i| {
                    let t = std::f64::consts::FRAC_PI_2 * i as f64 / 64.;
                    world([r * (1. - t.cos()), side * r * (1. - t.sin())])
                })
                .collect();
            let total = editing::route_length(&arc);
            let middle = total / 2.;
            let mut before = vec![];
            let mut after = vec![];
            for i in 0..=64 {
                let s = total * i as f64 / 64.;
                let (q, t) = station(&arc, s);
                if s < middle - h * 1.1 {
                    before.push(q);
                } else if s > middle + h * 1.1 {
                    after.push(q);
                }
                if i == 32 {
                    labels.push((q, t[1].atan2(t[0]).to_degrees()));
                }
            }
            paths.push(before);
            paths.push(after);
        }
        paths.push(vec![world([r, 0.]), world([length.max(r + 0.05), 0.])]);
    } else if kind == "C" || kind == "ICAO" {
        paths.push(vec![world([0., 0.]), world([1., 0.])]);
        let width = (text.chars().count() as f64 * h * 0.45).max(h) + 2.;
        for side in &sides {
            labels.push((
                world([1. + h * 0.625, side * (width + 1.) / 2.]),
                u[1].atan2(u[0]).to_degrees(),
            ));
        }
        paths.push(vec![world([1. + h * 1.75 + 2., 0.]), world([length, 0.])]);
    } else {
        let alpha = num(props, "lead_label_angle", 75.)
            .clamp(45., 75.)
            .to_radians();
        let beta = std::f64::consts::FRAC_PI_2 - alpha;
        let gamma = std::f64::consts::PI / 3.;
        let body = 5. * h / 4.;
        let head = h / 2.;
        let g = num(props, "lead_g", 1.);
        let gap = num(props, "lead_i", 1.);
        let r = r.max(2. * (2. + (body + head + g + gap) * beta.sin()));
        let y0 = r * (1. - gamma.cos());
        let inner = (y0 - (body + head + g + gap) * beta.sin()) / beta.cos();
        let mut merge = 0.;
        for side in &sides {
            let d = [beta.cos(), side * beta.sin()];
            let e = [inner * (1. - beta.sin()), side * inner * beta.cos()];
            let q = [e[0] + d[0] * (body / 2. + g), e[1] + d[1] * (body / 2. + g)];
            labels.push((world(q), (u[1].atan2(u[0]) + side * beta).to_degrees()));
            if kind == "D" {
                let start = world([0., -side * (y0 + 5.)]);
                let target = world(e);
                let c = offset(start, v, side * r * 0.4);
                let dir = [u[0] * d[0] + v[0] * d[1], u[1] * d[0] + v[1] * d[1]];
                let control = offset(target, dir, -r * 0.4);
                let curve = (0..=32)
                    .map(|i| {
                        let t = i as f64 / 32.;
                        let z = 1. - t;
                        [
                            z * z * z * start[0]
                                + 3. * z * z * t * c[0]
                                + 3. * z * t * t * control[0]
                                + t * t * t * target[0],
                            z * z * z * start[1]
                                + 3. * z * z * t * c[1]
                                + 3. * z * t * t * control[1]
                                + t * t * t * target[1],
                        ]
                    })
                    .collect();
                paths.push(curve);
            } else {
                paths.push(
                    (0..=32)
                        .map(|i| {
                            let t = (std::f64::consts::FRAC_PI_2 - beta) * i as f64 / 32.;
                            world([inner * (1. - t.cos()), side * inner * t.sin()])
                        })
                        .collect(),
                );
            }
            let start = [
                q[0] + d[0] * (body / 2. + head + gap),
                q[1] + d[1] * (body / 2. + head + gap),
            ];
            let arc: Vec<P> = (0..=48)
                .map(|i| {
                    let t = gamma * i as f64 / 48.;
                    world([start[0] + r * t.sin(), side * r * (t.cos() - gamma.cos())])
                })
                .collect();
            merge = start[0] + r * gamma.sin();
            paths.push(arc);
        }
        paths.push(vec![
            world([merge, 0.]),
            world([length.max(merge + 0.05), 0.]),
        ]);
    }
    for path in paths {
        if path.len() > 1 {
            p.line(&path, yellow, num(props, "line_width", 0.3), &[]);
        }
    }
    for (q, angle) in labels {
        if lead_only {
            let t = angle.to_radians();
            markings::draw(
                p,
                &json!({"points":[q,offset(q,[t.cos(),t.sin()],10.)],"props":{"mark_type":"STAND_NUMBER","text":text,"text_height":h}}),
                chart,
            );
        } else {
            p.text(q, text, h, yellow, angle);
        }
    }
    if lead_only {
        return;
    }
    for path in exit_lines(a, doc) {
        p.line(&path, yellow, num(props, "line_width", 0.3), &[]);
    }
    let rows=props["stops"].as_array().cloned().unwrap_or_else(||vec![json!({"id":"default","offset":0.,"lateral":0.,"rotation":0.,"length":num(props,"stop_length",2.),"width":0.15,"shape":"T","aircraft":strv(props,"aircraft_codes","A320")})]);
    for row in rows {
        if row["visible"] == false {
            continue;
        }
        let angle = num(&row, "rotation", 0.).to_radians();
        let t = [
            u[0] * angle.cos() + v[0] * angle.sin(),
            u[1] * angle.cos() + v[1] * angle.sin(),
        ];
        let n = [-t[1], t[0]];
        let q = at_end(num(&row, "offset", 0.), num(&row, "lateral", 0.));
        let half = num(&row, "length", 2.) / 2.;
        let width = num(&row, "width", 0.15);
        p.line(
            &[offset(q, n, -half), offset(q, n, half)],
            yellow,
            width,
            &[],
        );
        if matches!(strv(&row, "shape", "T"), "T" | "CROSS") {
            p.line(
                &[
                    offset(
                        q,
                        t,
                        if row["shape"] == "CROSS" {
                            -half
                        } else {
                            -half * 2.
                        },
                    ),
                    offset(q, t, if row["shape"] == "CROSS" { half } else { 0. }),
                ],
                yellow,
                width,
                &[],
            );
        }
        let label = strv(&row, "aircraft", "");
        if !label.is_empty() {
            p.text(
                offset(q, n, half + 2.5),
                label,
                num(props, "aircraft_text_height", 1.),
                yellow,
                u[1].atan2(u[0]).to_degrees(),
            );
        }
    }
    let aircraft = num(props, "aircraft_length", 40.);
    let span = num(props, "aircraft_span", 36.);
    let clear = num(props, "safety_clearance", 4.5);
    let nose = num(props, "nose_to_nosewheel", 4.);
    let tail = nose - aircraft - clear;
    let wing = nose - num(props, "wing_station", aircraft * 0.45) + clear;
    let front = nose + clear;
    let wide = span / 2. + clear;
    let narrow = num(props, "fuselage_width", 4.) / 2. + clear;
    let neck = front
        - num(props, "safety_neck", 6.)
            .max(0.5)
            .min((front - wing) * 0.8);
    if props["show_safety"] != false && !chart {
        let safety = [
            (tail, -wide),
            (wing, -wide),
            (neck, -narrow),
            (front, -narrow),
            (front, narrow),
            (neck, narrow),
            (wing, wide),
            (tail, wide),
        ]
        .map(|(x, y)| at_end(x, y));
        p.line(&safety, "#e88782", 0.15, &[]);
    }
    if props["has_bridge"] == true && !chart {
        let side = if props["bridge_side"] == "RIGHT" {
            -1.
        } else {
            1.
        };
        let outer = wide + num(props, "bridge_gap", 0.5) + num(props, "bridge_width", 8.);
        let bridge = [
            at_end(wing, side * (wide + 0.5)),
            at_end(neck, side * (narrow + 0.5)),
            at_end(neck, side * outer),
            at_end(wing, side * outer),
        ];
        p.polygon(
            &bridge,
            "none",
            if night { "#c5d1e3" } else { "#ffffff" },
            0.25,
        );
    }
    if props["stand_support"] != false && !chart {
        let side = if props["bridge_side"] == "RIGHT" {
            1.
        } else {
            -1.
        };
        let x = wing - 10.;
        let y = side * (wide + 1.);
        let rect = [
            at_end(x, y),
            at_end(x + 8., y),
            at_end(x + 8., y + side * 5.),
            at_end(x, y + side * 5.),
        ];
        p.polygon(&rect, "none", "#ffffff", 0.15);
        let chock = [
            at_end(x - 3., y),
            at_end(x - 1.5, y),
            at_end(x - 1.5, y + side * 1.5),
            at_end(x - 3., y + side * 1.5),
        ];
        p.polygon(&chock, "none", "#ffffff", 0.15);
    }
}
