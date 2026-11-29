// SPDX-License-Identifier: GPL-3.0-only
//! Route connections, exact apron regions and associative editing.
use super::*;
use geo::{Area, BooleanOps, LineString, MultiPolygon, Polygon, TriangulateEarcut};

pub(super) fn project(path: &[P], q: P) -> (f64, P, P) {
    let mut result = (0., path.first().copied().unwrap_or([0., 0.]), [1., 0.]);
    let mut walked = 0.;
    let mut best = f64::INFINITY;
    for w in path.windows(2) {
        let l = dist(w[0], w[1]);
        if l < 0.0001 {
            continue;
        }
        let t = (((q[0] - w[0][0]) * (w[1][0] - w[0][0]) + (q[1] - w[0][1]) * (w[1][1] - w[0][1]))
            / (l * l))
            .clamp(0., 1.);
        let p = mix(w[0], w[1], t);
        let d = dist(p, q);
        if d < best {
            best = d;
            result = (
                walked + t * l,
                p,
                [(w[1][0] - w[0][0]) / l, (w[1][1] - w[0][1]) / l],
            );
        }
        walked += l;
    }
    result
}
pub(super) fn route_length(path: &[P]) -> f64 {
    path.windows(2).map(|w| dist(w[0], w[1])).sum()
}
pub(super) fn cubic(a: P, b: P, c: P, d: P) -> Vec<P> {
    (0..=48)
        .map(|i| {
            let t = i as f64 / 48.;
            let u = 1. - t;
            [
                u * u * u * a[0] + 3. * u * u * t * b[0] + 3. * u * t * t * c[0] + t * t * t * d[0],
                u * u * u * a[1] + 3. * u * u * t * b[1] + 3. * u * t * t * c[1] + t * t * t * d[1],
            ]
        })
        .collect()
}
pub(super) fn movement_path(doc: &Value, m: &Value) -> Vec<P> {
    let a = path_points(&doc["assets"][strv(&m["from"], "asset", "")]);
    let b = path_points(&doc["assets"][strv(&m["to"], "asset", "")]);
    if a.len() < 2 || b.len() < 2 {
        return vec![];
    }
    let (start, u) = station(&a, num(&m["from"], "station", 0.));
    let (end, v) = station(&b, num(&m["to"], "station", 0.));
    if m["geometry"] == "STRAIGHT" {
        return vec![start, end];
    }
    let controls = pts(&m["bezier_controls"]);
    let handle = num(m, "handle", dist(start, end) * 0.45)
        .max(1.)
        .min(dist(start, end).max(1.));
    let c = controls
        .first()
        .copied()
        .unwrap_or_else(|| offset(start, u, handle * num(&m["from"], "direction", 1.)));
    let d = controls
        .get(1)
        .copied()
        .unwrap_or_else(|| offset(end, v, -handle * num(&m["to"], "direction", 1.)));
    cubic(start, c, d, end)
}
pub(super) fn connections(doc: &Value) -> serde_json::Map<String, Value> {
    let mut result = serde_json::Map::new();
    if let Some(movements) = doc["movements"].as_object() {
        for (id, m) in movements {
            let path = movement_path(doc, m);
            if path.len() < 2 {
                continue;
            }
            let mut props = m.clone();
            props["corner_radius"] = json!(0.);
            props["center_visible"] = json!(m["guide_visible"] != false);
            let start = path[0];
            let end = *path.last().unwrap();
            let a = path_points(&doc["assets"][strv(&m["from"], "asset", "")]);
            let b = path_points(&doc["assets"][strv(&m["to"], "asset", "")]);
            let (_, u) = station(&a, num(&m["from"], "station", 0.));
            let (_, v) = station(&b, num(&m["to"], "station", 0.));
            let controls = pts(&m["bezier_controls"]);
            let h = num(m, "handle", dist(start, end) * 0.45).min(dist(start, end).max(1.));
            let c = controls.first().copied().unwrap_or(offset(
                start,
                u,
                h * num(&m["from"], "direction", 1.),
            ));
            let d = controls.get(1).copied().unwrap_or(offset(
                end,
                v,
                -h * num(&m["to"], "direction", 1.),
            ));
            let nodes = if m["geometry"] == "STRAIGHT" {
                json!(null)
            } else {
                json!([{"p":start,"incoming":start,"outgoing":c,"smooth":true},{"p":end,"incoming":d,"outgoing":end,"smooth":true}])
            };
            result.insert(id.clone(),json!({"id":id,"kind":"CONNECTION","name":m["name"],"container_id":m["container_id"],"points":[start,end],"curve_nodes":nodes,"props":props}));
        }
    }
    result
}
pub(super) fn transform_asset(asset: &mut Value, transform: impl Fn(P) -> P) {
    for key in ["points", "design_vertices"] {
        if asset[key].is_array() {
            asset[key] = json!(pts(&asset[key])
                .into_iter()
                .map(&transform)
                .collect::<Vec<_>>());
        }
    }
    if let Some(nodes) = asset["curve_nodes"].as_array_mut() {
        for node in nodes {
            for key in ["p", "incoming", "outgoing"] {
                let q = [
                    node[key][0].as_f64().unwrap_or(0.),
                    node[key][1].as_f64().unwrap_or(0.),
                ];
                node[key] = json!(transform(q));
            }
        }
    }
}
/// Only changed parents update their dependents; loading an ACP never rewrites it.
pub(super) fn sync_bindings(before: &Value, after: &mut Value) {
    if let Some(assets) = after["assets"].as_object_mut() {
        for (id, a) in assets {
            if a["curve_nodes"].is_array()
                && a["curve_nodes"] != before["assets"][id]["curve_nodes"]
            {
                a["props"]["macos_curve_edited"] = json!(true);
            }
        }
    }
    let snapshot = after.clone();
    let Some(assets) = after["assets"].as_object_mut() else {
        return;
    };
    for (id, child) in assets.iter_mut() {
        let props = &child["props"];
        let (parent, key, attached) = if props["entry_attached"] == true {
            (strv(props, "entry_asset", ""), "entry_station", true)
        } else {
            (
                strv(props, "label_asset", ""),
                "attached_station",
                props["attached_mark"] == true,
            )
        };
        if !attached || parent.is_empty() || snapshot["assets"][parent].is_null() {
            continue;
        }
        let old = &before["assets"][parent];
        let new = &snapshot["assets"][parent];
        if before["assets"][id]["points"] != child["points"] {
            let path = path_points(new);
            let mut points = pts(&child["points"]);
            if path.len() > 1 && !points.is_empty() {
                let (s, q, _) = project(&path, points[0]);
                let station_key = key.to_string();
                if station_key == "entry_station" {
                    points[0] = q;
                    child["points"] = json!(points);
                }
                child["props"][station_key] = json!(s);
            }
            continue;
        }
        if old == new || old.is_null() {
            continue;
        }
        let old_path = path_points(old);
        let new_path = path_points(new);
        if old_path.len() < 2 || new_path.len() < 2 {
            continue;
        }
        let s = num(props, key, 0.);
        let old_s = s.min(route_length(&old_path));
        let new_s = s.min(route_length(&new_path));
        let (a, u) = station(&old_path, old_s);
        let (b, v) = station(&new_path, new_s);
        if key == "entry_station" {
            let mut ps = pts(&child["points"]);
            if !ps.is_empty() {
                ps[0] = b;
                child["points"] = json!(ps);
                child.as_object_mut().unwrap().remove("curve_nodes");
            }
        } else {
            transform_asset(child, |q| {
                let x = (q[0] - a[0]) * u[0] + (q[1] - a[1]) * u[1];
                let y = -(q[0] - a[0]) * u[1] + (q[1] - a[1]) * u[0];
                [b[0] + x * v[0] - y * v[1], b[1] + x * v[1] + y * v[0]]
            });
        }
        child["props"][key] = json!(new_s);
        if child["props"]["mark_type"] == "LOCATION" {
            child["props"]["text"] = new["name"].clone();
        }
    }
    let snapshot = after.clone();
    if let Some(movements) = after["movements"].as_object_mut() {
        for (id, m) in movements {
            let original = &before["movements"][id];
            let mut controls = pts(&m["bezier_controls"]);
            for (index, side) in ["from", "to"].iter().enumerate() {
                let parent = strv(&m[*side], "asset", "");
                let path = path_points(&snapshot["assets"][parent]);
                let length = route_length(&path);
                let s = num(&m[*side], "station", 0.).clamp(0., length);
                let old_s = num(&original[*side], "station", 0.);
                let old_path = path_points(&before["assets"][parent]);
                if controls.len() == 2
                    && original["bezier_controls"] == m["bezier_controls"]
                    && old_path.len() > 1
                    && path.len() > 1
                    && before["assets"][parent] != snapshot["assets"][parent]
                {
                    let (a, u) = station(&old_path, old_s);
                    let (b, v) = station(&path, s);
                    let q = controls[index];
                    let x = (q[0] - a[0]) * u[0] + (q[1] - a[1]) * u[1];
                    let y = -(q[0] - a[0]) * u[1] + (q[1] - a[1]) * u[0];
                    controls[index] = [b[0] + x * v[0] - y * v[1], b[1] + x * v[1] + y * v[0]];
                }
                m[*side]["station"] = json!(s);
            }
            if controls.len() == 2 {
                m["bezier_controls"] = json!(controls);
            }
        }
    }
    let snapshot = after.clone();
    if let Some(assets) = after["assets"].as_object_mut() {
        for (_, child) in assets {
            if let Some(mid) = child["props"]["source_movement"].as_str() {
                let movement = &snapshot["movements"][mid];
                if movement.is_null() {
                    continue;
                }
                let from = &snapshot["assets"][strv(&movement["from"], "asset", "")];
                let path = path_points(from);
                if path.len() < 2 {
                    continue;
                }
                let (q, u) = station(&path, num(&movement["from"], "station", 0.));
                let p = offset(
                    q,
                    [-u[1], u[0]],
                    num(&from["props"], "width", 23.) / 2. + 10.,
                );
                child["points"] = json!([p]);
            }
        }
    }
}
fn polygon(asset: &Value) -> Result<Polygon<f64>, String> {
    let mut p = pts(&asset["points"]);
    if p.len() == 2 {
        p = vec![p[0], [p[1][0], p[0][1]], p[1], [p[0][0], p[1][1]]];
    }
    if p.len() < 3 {
        return Err("Select polygonal aprons or buildings".into());
    }
    Ok(Polygon::new(
        LineString::from(p.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>()),
        vec![],
    ))
}
pub(super) fn boolean_regions(doc: &Value) -> std::collections::HashMap<String, MultiPolygon<f64>> {
    let mut result = std::collections::HashMap::new();
    if let Some(groups) = doc["groups"].as_object() {
        for (gid, g) in groups {
            if g["macos_area"].is_null() {
                continue;
            }
            let Some(ids) = g["members"].as_array() else {
                continue;
            };
            let mut region = MultiPolygon(vec![]);
            let mut primary = None;
            for id in ids.iter().filter_map(Value::as_str) {
                let a = &doc["assets"][id];
                if a["props"]["apron_boolean_group20_18"] != gid.as_str() {
                    continue;
                }
                if let Ok(poly) = polygon(a) {
                    if primary.is_none() {
                        primary = Some(id.to_string());
                    }
                    region = region.union(&poly);
                }
            }
            if let Some(id) = primary {
                result.insert(id, region);
            }
        }
    }
    result
}

impl Engine {
    pub(super) fn replace_movement(&mut self, id: &str, asset: &Value) {
        let old = self.doc["movements"][id].clone();
        let path = movement_path(&self.doc, &old);
        let points = pts(&asset["points"]);
        let mut movement = asset["props"].clone();
        movement["id"] = json!(id);
        movement["name"] = asset["name"].clone();
        if points.len() >= 2 && path.len() >= 2 {
            for (k, q) in [("from", points[0]), ("to", *points.last().unwrap())] {
                let axis = path_points(&self.doc["assets"][strv(&old[k], "asset", "")]);
                let (s, _, _) = project(&axis, q);
                movement[k]["station"] = json!(s);
            }
            if asset["curve_nodes"].is_array() {
                let nodes = asset["curve_nodes"].as_array().unwrap();
                movement["bezier_controls"] =
                    json!([nodes[0]["outgoing"], nodes[nodes.len() - 1]["incoming"]]);
                movement["geometry"] = json!("BEZIER");
            }
        }
        self.doc["movements"][id] = movement;
    }
    pub(super) fn geometry_command(&mut self, r: &Value) -> Result<(), String> {
        match strv(r, "op", "") {
            "paste" => {
                let payload = r["assets"]
                    .as_array()
                    .ok_or("Clipboard has no airport objects")?;
                let dx = num(r, "dx", 20.);
                let dy = num(r, "dy", -20.);
                let shift = |p: P| [p[0] + dx, p[1] + dy];
                let mut ids = std::collections::HashMap::new();
                let mut groups = std::collections::HashMap::new();
                self.checkpoint();
                for a in payload {
                    self.serial += 1;
                    let id = format!(
                        "MAC-COPY-{}-{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis(),
                        self.serial
                    );
                    ids.insert(strv(a, "id", "").to_string(), id);
                }
                for a in payload {
                    if let Some(group) = a["props"]["apron_boolean_group20_18"].as_str() {
                        groups
                            .entry(group.to_string())
                            .or_insert_with(|| format!("G-MAC-COPY-{}-{}", group, self.serial));
                    }
                }
                // Copy organizational ancestors so duplicated kits form independent groups.
                for a in payload {
                    let mut parent = a
                        .get("container_id")
                        .unwrap_or(&a["props"]["parent_id"])
                        .clone();
                    let mut seen = std::collections::HashSet::new();
                    while let Some(gid) = parent.as_str() {
                        let g = &self.doc["groups"][gid];
                        if !g.is_object() || !seen.insert(gid.to_string()) {
                            break;
                        }
                        groups
                            .entry(gid.to_string())
                            .or_insert_with(|| format!("G-MAC-COPY-{}-{}", gid, self.serial));
                        parent = g["container_id"].clone();
                    }
                }
                for a in payload {
                    let old = strv(a, "id", "");
                    let id = &ids[old];
                    if a["kind"] == "CONNECTION" {
                        let mut m = a["props"].clone();
                        m["id"] = json!(id);
                        if let Some(parent) = m["container_id"]
                            .as_str()
                            .and_then(|p| groups.get(p).or_else(|| ids.get(p)))
                        {
                            m["container_id"] = json!(parent);
                        }
                        let points = pts(&a["points"]);
                        if points.len() < 2 {
                            continue;
                        }
                        for (side, q) in [("from", points[0]), ("to", *points.last().unwrap())] {
                            let parent = strv(&m[side], "asset", "").to_string();
                            if let Some(new) = ids.get(&parent) {
                                m[side]["asset"] = json!(new);
                            } else {
                                let path = path_points(&self.doc["assets"][&parent]);
                                let (s, _, _) = project(&path, shift(q));
                                m[side]["station"] = json!(s);
                            }
                        }
                        let nodes = a["curve_nodes"].as_array();
                        if let Some(nodes) = nodes {
                            let c = pts(&json!([
                                nodes[0]["outgoing"],
                                nodes[nodes.len() - 1]["incoming"]
                            ]));
                            m["bezier_controls"] =
                                json!(c.into_iter().map(shift).collect::<Vec<_>>());
                        }
                        self.doc["movements"][id] = m;
                        continue;
                    }
                    let mut clone = a.clone();
                    clone["id"] = json!(id);
                    if let Some(parent) = clone
                        .get("container_id")
                        .unwrap_or(&clone["props"]["parent_id"])
                        .as_str()
                        .and_then(|p| groups.get(p).or_else(|| ids.get(p)))
                    {
                        clone["container_id"] = json!(parent);
                    }
                    transform_asset(&mut clone, shift);
                    for (key, flag) in [
                        ("entry_asset", "entry_attached"),
                        ("label_asset", "attached_mark"),
                    ] {
                        if let Some(parent) = clone["props"][key].as_str() {
                            if let Some(mapped) = ids.get(parent) {
                                clone["props"][key] = json!(mapped);
                            } else {
                                clone["props"][flag] = json!(false);
                            }
                        }
                    }
                    if let Some(parent) = clone["props"]["exit_asset"].as_str() {
                        if let Some(mapped) = ids.get(parent) {
                            clone["props"]["exit_asset"] = json!(mapped);
                        } else {
                            clone["props"].as_object_mut().unwrap().remove("exit_asset");
                        }
                    }
                    if let Some(source) = clone["props"]["source_movement"].as_str() {
                        if let Some(mapped) = ids.get(source) {
                            clone["props"]["source_movement"] = json!(mapped);
                        } else {
                            clone["props"]
                                .as_object_mut()
                                .unwrap()
                                .remove("source_movement");
                        }
                    }
                    if let Some(group) = clone["props"]["apron_boolean_group20_18"].as_str() {
                        if let Some(mapped) = groups.get(group) {
                            clone["props"]["apron_boolean_group20_18"] = json!(mapped);
                            clone["container_id"] = json!(mapped);
                        }
                    }
                    self.doc["assets"][id] = clone;
                }
                for (old, new) in &groups {
                    let members: Vec<String> = payload
                        .iter()
                        .filter(|a| a["props"]["apron_boolean_group20_18"] == old.as_str())
                        .filter_map(|a| ids.get(strv(a, "id", "")).cloned())
                        .collect();
                    let mut group = self.doc["groups"][old].clone();
                    group["id"] = json!(new);
                    if !group["macos_area"].is_null() {
                        group["members"] = json!(members);
                    }
                    if let Some(parent) = group["container_id"]
                        .as_str()
                        .and_then(|p| groups.get(p).or_else(|| ids.get(p)))
                    {
                        group["container_id"] = json!(parent);
                    }
                    self.doc["groups"][new] = group;
                }
            }
            "connect" => {
                let from = strv(r, "from", "");
                let to = strv(r, "to", "");
                if from == to {
                    return Err("Choose two different routes".into());
                }
                let a = path_points(&self.doc["assets"][from]);
                let b = path_points(&self.doc["assets"][to]);
                if a.len() < 2 || b.len() < 2 {
                    return Err("Choose two runway or taxiway axes".into());
                }
                let point = |v: &Value| [v[0].as_f64().unwrap_or(0.), v[1].as_f64().unwrap_or(0.)];
                let (sa, p, u) = project(&a, point(&r["from_point"]));
                let (sb, q, v) = project(&b, point(&r["to_point"]));
                if dist(p, q) < 0.5 {
                    return Err("Connection anchors must be at least 0.5 m apart".into());
                }
                let direction = |t: P| {
                    if (q[0] - p[0]) * t[0] + (q[1] - p[1]) * t[1] >= 0. {
                        1
                    } else {
                        -1
                    }
                };
                let name = format!(
                    "{} → {}",
                    strv(&self.doc["assets"][from], "name", "A"),
                    strv(&self.doc["assets"][to], "name", "B")
                );
                self.checkpoint();
                self.serial += 1;
                let id = format!(
                    "M-MAC-{}-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    self.serial
                );
                if !self.doc["movements"].is_object() {
                    self.doc["movements"] = json!({});
                }
                self.doc["movements"][&id] = json!({"id":id,"name":name,"from":{"asset":from,"station":sa,"direction":direction(u)},"to":{"asset":to,"station":sb,"direction":direction(v)},"role":"TAXIWAY_JOIN","enabled":true,"bidirectional":true,"width":num(r,"width",23.),"handle":dist(p,q)*0.45,"join_radius":25.,"shoulder":7.5,"guide_visible":true,"pavement_visible":true,"edges_visible":true,"geometry":"BEZIER","holding_distance":90.,"stopbar":"UNKNOWN","auto_signs":true});
            }
            "boolean" => {
                let ids: Vec<&str> = r["ids"]
                    .as_array()
                    .ok_or("Select two or more regions")?
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                if ids.len() < 2 {
                    return Err("Select two or more regions".into());
                }
                let first = self.doc["assets"][ids[0]].clone();
                let kind = strv(&first, "kind", "");
                if !matches!(kind, "APRON" | "BUILDING" | "TERMINAL" | "EQUIPMENT") {
                    return Err("Select aprons or buildings of the same type".into());
                }
                let mut result = MultiPolygon(vec![polygon(&first)?]);
                for id in ids.iter().skip(1) {
                    let a = &self.doc["assets"][*id];
                    if strv(a, "kind", "") != kind {
                        return Err("Regions must have the same object type".into());
                    }
                    let other = polygon(a)?;
                    result = match strv(r, "operation", "UNION") {
                        "UNION" => result.union(&other),
                        "DIFFERENCE" => result.difference(&other),
                        "INTERSECTION" => result.intersection(&other),
                        _ => return Err("Unknown polygon operation".into()),
                    };
                }
                let area = result.unsigned_area();
                if area < 0.0001 {
                    return Err("The result is empty; original regions are retained".into());
                }
                // Store simple polygons so ACP remains readable by the Windows editor.
                let mut parts = vec![];
                for poly in result.0 {
                    if poly.interiors().is_empty() {
                        parts.push(
                            poly.exterior()
                                .0
                                .iter()
                                .map(|c| [c.x, c.y])
                                .collect::<Vec<_>>(),
                        );
                    } else {
                        for t in poly.earcut_triangles() {
                            parts.push(t.to_array().iter().map(|c| [c.x, c.y]).collect());
                        }
                    }
                }
                self.checkpoint();
                self.serial += 1;
                let group = format!("G-MAC-BOOL-{}-{}", ids[0], self.serial);
                let mut made = vec![];
                for (i, mut points) in parts.into_iter().enumerate() {
                    if points.len() > 3 && points.first() == points.last() {
                        points.pop();
                    }
                    let id = if i == 0 {
                        ids[0].to_string()
                    } else {
                        format!("{}-part-{}-{}", ids[0], self.serial, i)
                    };
                    let mut a = first.clone();
                    a["id"] = json!(id);
                    a["points"] = json!(points);
                    a["container_id"] = json!(group);
                    a["props"]["apron_boolean_group20_18"] = json!(group);
                    for key in ["curve_nodes", "design_vertices"] {
                        a.as_object_mut().unwrap().remove(key);
                    }
                    self.doc["assets"][&id] = a;
                    made.push(id);
                }
                for id in ids.iter().skip(1) {
                    self.doc["assets"].as_object_mut().unwrap().remove(*id);
                }
                if !self.doc["groups"].is_object() {
                    self.doc["groups"] = json!({});
                }
                self.doc["groups"][&group] =
                    json!({"id":group,"name":"Boolean regions","members":made,"macos_area":area});
                for a in self.doc["assets"].as_object_mut().unwrap().values_mut() {
                    if let Some(parent) = a["props"]["parent_id"].as_str() {
                        if ids.iter().skip(1).any(|id| *id == parent) {
                            a["props"]["parent_id"] = json!(ids[0]);
                        }
                    }
                }
            }
            "bind" => {
                let id = strv(r, "id", "");
                let parent = strv(r, "parent", "");
                let path = path_points(&self.doc["assets"][parent]);
                let child = &self.doc["assets"][id];
                let p = pts(&child["points"]);
                if id == parent || p.is_empty() || path.len() < 2 {
                    return Err("Select a child and a route to bind".into());
                }
                let exit = r["exit"] == true;
                if exit
                    && (!strv(child, "kind", "").contains("STAND")
                        || !matches!(
                            strv(&self.doc["assets"][parent], "kind", ""),
                            "TAXIWAY" | "APRON_TAXIWAY" | "STAND_TAXILANE"
                        ))
                {
                    return Err("Select a stand and a taxiway for its exit".into());
                }
                let default_s = project(&path, if exit { *p.last().unwrap() } else { p[0] }).0;
                let s = num(r, "station", default_s).clamp(0., route_length(&path));
                let q = station(&path, s).0;
                let stand = strv(child, "kind", "").contains("STAND");
                self.checkpoint();
                let child = &mut self.doc["assets"][id];
                if exit {
                    child["props"]["exit_asset"] = json!(parent);
                    child["props"]["exit_station"] = json!(s);
                    child["props"]["remote_stand"] = json!(true);
                } else if stand {
                    child["props"]["entry_asset"] = json!(parent);
                    child["props"]["entry_station"] = json!(s);
                    child["props"]["entry_attached"] = json!(true);
                    let mut p = p;
                    p[0] = q;
                    child["points"] = json!(p);
                } else {
                    child["props"]["label_asset"] = json!(parent);
                    child["props"]["attached_station"] = json!(s);
                    child["props"]["attached_mark"] = json!(true);
                }
            }
            "unbind" => {
                let id = strv(r, "id", "");
                if self.doc["assets"][id].is_null() {
                    return Err("Select a bound object".into());
                }
                self.checkpoint();
                if r["exit"] == true {
                    self.doc["assets"][id]["props"]
                        .as_object_mut()
                        .unwrap()
                        .remove("exit_asset");
                    return Ok(());
                }
                self.doc["assets"][id]["props"]["entry_attached"] = json!(false);
                self.doc["assets"][id]["props"]["attached_mark"] = json!(false);
            }
            _ => return Err("Unknown geometry operation".into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn engine(assets: Value) -> Engine {
        let mut e = Engine::default();
        let mut doc = empty();
        doc["assets"] = assets;
        e.request(json!({"op":"load","document":doc})).unwrap();
        e
    }
    fn asset(id: &str, kind: &str, points: Vec<P>) -> Value {
        json!({"id":id,"kind":kind,"name":id,"points":points,"props":{"width":23.0,"corner_radius":0.0}})
    }
    #[test]
    fn boolean_hole_survives_acp_and_undo() {
        let a = asset(
            "outer",
            "APRON",
            vec![[0., 0.], [100., 0.], [100., 100.], [0., 100.]],
        );
        let b = asset(
            "inner",
            "APRON",
            vec![[30., 30.], [70., 30.], [70., 70.], [30., 70.]],
        );
        let mut e = engine(json!({"outer":a,"inner":b}));
        let before = e.doc.clone();
        e.request(json!({"op":"boolean","ids":["outer","inner"],"operation":"DIFFERENCE"}))
            .unwrap();
        let regions = boolean_regions(&e.doc);
        let region = &regions["outer"];
        assert!((region.unsigned_area() - 8400.).abs() < 0.001);
        assert_eq!(region.0.len(), 1);
        assert_eq!(region.0[0].interiors().len(), 1);
        let scene = render(&e.doc, "chart", &Value::Null);
        assert!(scene["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["rings"].as_array().is_some_and(|r| r.len() == 2)));
        let boolean_doc = e.doc.clone();
        let payload = e.doc["assets"]
            .as_object()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        e.request(json!({"op":"paste","assets":payload,"dx":200.,"dy":0.}))
            .unwrap();
        assert_eq!(boolean_regions(&e.doc).len(), 2);
        assert!(
            (boolean_regions(&e.doc)
                .values()
                .map(Area::unsigned_area)
                .sum::<f64>()
                - 16800.)
                .abs()
                < 0.001
        );
        e.request(json!({"op":"undo"})).unwrap();
        assert_eq!(e.doc, boolean_doc);
        let saved = e.doc.to_string();
        let mut copy = Engine::default();
        copy.request(
            json!({"op":"load","document":serde_json::from_str::<Value>(&saved).unwrap()}),
        )
        .unwrap();
        assert!((boolean_regions(&copy.doc)["outer"].unsigned_area() - 8400.).abs() < 0.001);
        e.request(json!({"op":"undo"})).unwrap();
        assert_eq!(e.doc, before);
    }
    #[test]
    fn connections_and_attached_marks_follow_axes() {
        let mut e = engine(
            json!({"a":asset("a","TAXIWAY",vec![[0.,0.],[200.,0.]]),"b":asset("b","TAXIWAY",vec![[0.,100.],[200.,100.]]),"mark":asset("mark","MARKING",vec![[150.,3.],[160.,3.]])}),
        );
        e.request(json!({"op":"bind","id":"mark","parent":"a"}))
            .unwrap();
        e.request(
            json!({"op":"connect","from":"a","to":"b","from_point":[50.,0.],"to_point":[80.,100.]}),
        )
        .unwrap();
        let id = e.doc["movements"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        assert_eq!(
            movement_path(&e.doc, &e.doc["movements"][&id])[0],
            [50., 0.]
        );
        e.request(json!({"op":"update","id":"a","points":[[100.,20.],[100.,220.]]}))
            .unwrap();
        let mark = pts(&e.doc["assets"]["mark"]["points"]);
        assert!(dist(mark[0], [97., 170.]) < 0.001);
        assert!(
            dist(
                movement_path(&e.doc, &e.doc["movements"][&id])[0],
                [100., 70.]
            ) < 0.001
        );
        e.request(json!({"op":"split","id":"a"})).unwrap();
        let parent = strv(&e.doc["assets"]["mark"]["props"], "label_asset", "").to_string();
        assert_ne!(parent, "a");
        assert!(
            (num(&e.doc["assets"]["mark"]["props"], "attached_station", 0.) - 50.).abs() < 0.001
        );
        e.request(json!({"op":"delete","ids":[parent]})).unwrap();
        assert!(e.doc["assets"]["mark"].is_null());
    }
}
