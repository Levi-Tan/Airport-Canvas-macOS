// SPDX-License-Identifier: GPL-3.0-only
//! Pavement painting and interrupted edge markings at route/apron junctions.
use super::*;
use geo::algorithm::buffer::{BufferStyle, LineCap};
use geo::{
    BooleanOps, BoundingRect, Buffer, Intersects, LineString, MultiLineString, MultiPolygon,
    Polygon,
};
struct Surface {
    id: String,
    kind: String,
    shape: MultiPolygon<f64>,
    edge: MultiPolygon<f64>,
    props: Value,
    path: Vec<P>,
}
fn line(points: &[P]) -> LineString<f64> {
    LineString::from(points.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>())
}
pub(super) fn draw(
    p: &mut Painter,
    doc: &Value,
    objects: &serde_json::Map<String, Value>,
    regions: &std::collections::HashMap<String, MultiPolygon<f64>>,
    mode: &str,
    hidden: &Value,
) {
    if mode == "taxiways" {
        return;
    }
    let night = mode == "lighting";
    let chart = mode == "chart";
    let mut surfaces = vec![];
    for (id, a) in objects {
        let kind = strv(a, "kind", "");
        let props = &a["props"];
        if !matches!(
            kind,
            "RUNWAY"
                | "TAXIWAY"
                | "APRON_TAXIWAY"
                | "STAND_TAXILANE"
                | "ROAD"
                | "STOPWAY"
                | "APRON"
                | "DEICE10"
        ) || props["hidden"] == true
            || props["pavement_visible"] == false
            || hidden
                .as_array()
                .is_some_and(|h| h.iter().any(|v| v == kind))
            || (chart && doc["meta"]["chart_f8"]["visible"][kind] == false)
        {
            continue;
        }
        let path = path_points(a);
        if path.len() < 2 {
            continue;
        }
        let width = num(props, "width", 23.).max(0.1);
        let apron = kind == "APRON" || kind == "DEICE10";
        let shape = if apron {
            if let Some(group) = props["apron_boolean_group20_18"].as_str() {
                if doc["groups"][group]["macos_area"].is_number() && !regions.contains_key(id) {
                    continue;
                }
            }
            if let Some(region) = regions.get(id) {
                region.clone()
            } else {
                let points = if path.len() == 2 {
                    vec![
                        path[0],
                        [path[1][0], path[0][1]],
                        path[1],
                        [path[0][0], path[1][1]],
                    ]
                } else {
                    pts(&a["points"])
                };
                MultiPolygon(vec![Polygon::new(line(&points), vec![])])
            }
        } else {
            line(&path).buffer_with_style(BufferStyle::new(width / 2.).line_cap(LineCap::Butt))
        };
        let edge = if apron {
            shape.clone()
        } else {
            line(&path).buffer_with_style(
                BufferStyle::new((width / 2. - 0.6).max(0.1)).line_cap(LineCap::Butt),
            )
        };
        surfaces.push(Surface {
            id: id.clone(),
            kind: kind.into(),
            shape,
            edge,
            props: props.clone(),
            path,
        });
    }
    surfaces.sort_by_key(|s| rank(&s.kind));
    // All shoulders precede all pavement so overlapping shoulders cannot cover a neighbour.
    for s in &surfaces {
        if s.kind == "APRON" || s.kind == "DEICE10" {
            continue;
        }
        let shoulder = num(&s.props, "shoulder", 0.);
        if shoulder > 0. {
            p.id = s.id.clone();
            let geometry = line(&s.path).buffer_with_style(
                BufferStyle::new(num(&s.props, "width", 23.) / 2. + shoulder)
                    .line_cap(LineCap::Butt),
            );
            p.region(
                &geometry,
                if chart {
                    "#bababa"
                } else if night {
                    "#18212c"
                } else {
                    "#a9a692"
                },
                "none",
                0.,
            );
        }
    }
    for s in &surfaces {
        p.id = s.id.clone();
        let fill = strv(
            &s.props,
            "fill",
            strv(
                &s.props,
                "pavement_color",
                match s.kind.as_str() {
                    "RUNWAY" => {
                        if night {
                            "#303a48"
                        } else if chart {
                            "#444a52"
                        } else {
                            "#454b55"
                        }
                    }
                    "APRON" | "DEICE10" => {
                        if night {
                            "#1c2939"
                        } else if chart {
                            "#eeeeea"
                        } else {
                            "#b9b7ab"
                        }
                    }
                    _ => {
                        if night {
                            "#222c3b"
                        } else if chart {
                            "#f1f0ec"
                        } else {
                            "#777e86"
                        }
                    }
                },
            ),
        );
        p.region(&s.shape, fill, "none", 0.);
    }
    for s in &surfaces {
        if s.props["edges_visible"] == false {
            continue;
        }
        let mut covering = MultiPolygon(vec![]);
        let bounds = s.shape.bounding_rect();
        for other in &surfaces {
            if other.id == s.id {
                continue;
            }
            if let (Some(a), Some(b)) = (bounds, other.shape.bounding_rect()) {
                if !a.intersects(&b) {
                    continue;
                }
            }
            covering = covering.union(&other.shape);
        }
        let edges = MultiLineString(
            s.edge
                .0
                .iter()
                .flat_map(|poly| {
                    std::iter::once(poly.exterior().clone()).chain(poly.interiors().iter().cloned())
                })
                .collect(),
        );
        let visible = if covering.0.is_empty() {
            edges
        } else {
            covering.clip(&edges, true)
        };
        p.id = s.id.clone();
        let color = if s.kind == "RUNWAY" || s.kind == "ROAD" {
            if night {
                "#8795a8"
            } else {
                "#f7f7f2"
            }
        } else if s.kind == "APRON" || s.kind == "DEICE10" {
            "#8b9298"
        } else if chart {
            "#333333"
        } else {
            "#ffdc63"
        };
        for segment in visible.0 {
            let points = segment.0.iter().map(|c| [c.x, c.y]).collect::<Vec<_>>();
            p.line(&points, color, 0.3, &[]);
        }
    }
}
