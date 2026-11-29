// SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// Bounds of painted geometry, including rotated labels and reference images.
pub(super) fn painted(items: &[Value], bitmaps: &Value) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut include = |p: P, padding: f64| {
        b[0] = b[0].min(p[0] - padding);
        b[1] = b[1].min(p[1] - padding);
        b[2] = b[2].max(p[0] + padding);
        b[3] = b[3].max(p[1] + padding);
    };
    for item in items {
        let padding = if strv(item, "stroke", "none") == "none" {
            0.
        } else {
            num(item, "width", 1.) / 2.
        };
        match strv(item, "type", "") {
            "text" => {
                let size = num(item, "size", 10.);
                // A conservative font-independent envelope; explicit stretched text uses its actual dimensions.
                let width = num(
                    item,
                    "text_width",
                    strv(item, "text", "").chars().count() as f64 * size,
                );
                let height = num(item, "text_height", size * 1.5);
                let center = pts(&json!([item["point"]]))
                    .first()
                    .copied()
                    .unwrap_or([0., 0.]);
                for p in corners(center, width, height, num(item, "angle", 0.)) {
                    include(p, 0.);
                }
            }
            "circle" => {
                let center = pts(&json!([item["point"]]))
                    .first()
                    .copied()
                    .unwrap_or([0., 0.]);
                include(center, num(item, "radius", 1.));
            }
            _ => {
                for p in pts(&item["points"]) {
                    include(p, padding);
                }
                if let Some(rings) = item["rings"].as_array() {
                    for ring in rings {
                        for p in pts(ring) {
                            include(p, padding);
                        }
                    }
                }
            }
        }
    }
    if let Some(layers) = bitmaps.as_array() {
        for layer in layers
            .iter()
            .filter(|v| v["hidden"] != true && v["data"].is_string())
        {
            let w = num(layer, "width", 1000.);
            let h = num(layer, "height", 1000.);
            for p in corners(
                [num(layer, "x", 0.) + w / 2., num(layer, "y", 0.) + h / 2.],
                w,
                h,
                num(layer, "rotation", 0.),
            ) {
                include(p, 0.);
            }
        }
    }
    if b[0].is_finite() {
        b
    } else {
        [-500., -500., 500., 500.]
    }
}

fn corners(center: P, width: f64, height: f64, angle: f64) -> [P; 4] {
    let (s, c) = angle.to_radians().sin_cos();
    [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| {
        [
            center[0] + x * width * c - y * height * s,
            center[1] + x * width * s + y * height * c,
        ]
    })
}

pub(super) fn export(b: [f64; 4]) -> [f64; 4] {
    let margin = ((b[2] - b[0]).max(b[3] - b[1]) * 0.02).clamp(1., 100.);
    [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn includes_ink_rotated_text_and_bitmap() {
        let items = vec![
            json!({"type":"path","points":[[-20,0],[80,0]],"stroke":"#fff","width":4}),
            json!({"type":"text","point":[0,0],"text":"STOP","size":10,"text_width":40,"text_height":10,"angle":90}),
        ];
        let b = painted(&items, &json!([]));
        assert_eq!(b[0], -22.);
        assert_eq!(b[2], 82.);
        assert!((b[1] + 20.).abs() < 1e-9 && (b[3] - 20.).abs() < 1e-9);
        let image = json!([{"data":"test","x":100,"y":100,"width":80,"height":20,"rotation":90},
            {"data":"test","x":-1000,"y":0,"width":10,"height":10,"hidden":true}]);
        let b = painted(&items, &image);
        assert!((b[2] - 150.).abs() < 1e-9 && (b[3] - 150.).abs() < 1e-9);
        assert_eq!(export([0., 0., 20., 10.]), [-1., -1., 21., 11.]);
    }
}
