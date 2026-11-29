// SPDX-License-Identifier: GPL-3.0-only
//! ACP document engine and metre-based drawing geometry for Airport Canvas macOS.
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
mod apron_kit;
mod bounds;
mod editing;
mod markings;
mod project;
mod stands;
mod surfaces;

type P = [f64; 2];
fn num(v: &Value, k: &str, default: f64) -> f64 {
    v[k].as_f64().unwrap_or(default)
}
fn strv<'a>(v: &'a Value, k: &str, default: &'a str) -> &'a str {
    v[k].as_str().unwrap_or(default)
}
fn pts(v: &Value) -> Vec<P> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                .collect()
        })
        .unwrap_or_default()
}
fn dist(a: P, b: P) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
fn mix(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn offset(p: P, n: P, d: f64) -> P {
    [p[0] + n[0] * d, p[1] + n[1] * d]
}
fn empty() -> Value {
    json!({"format":"runway-generator-scene","version":1,"meta":{"name":"Untitled Airport","units":"m","crs":"LOCAL_DESIGN","magnetic_declination":0,"design_date":"1970-01-01"},"scenario":{"name":"Day","date":"1970-01-01","night":false,"rvr":1000,"aircraft_wingspan":36,"aircraft_length":40,"wheelbase":null,"cockpit_to_nosewheel":null,"closed_assets":[],"active_stands":[],"permitted_movements":[],"show_simulation":false},"assets":{},"movements":{},"overrides":[],"junctions":{},"groups":{},"generated_overrides":{},"bitmap_layers":{}})
}

pub struct Engine {
    doc: Value,
    undo: Vec<Value>,
    redo: Vec<Value>,
    serial: u64,
}
impl Default for Engine {
    fn default() -> Self {
        Self {
            doc: empty(),
            undo: vec![],
            redo: vec![],
            serial: 0,
        }
    }
}
impl Engine {
    fn checkpoint(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn request(&mut self, r: Value) -> Result<Value, String> {
        let op = strv(&r, "op", "");
        let before = matches!(
            op,
            "add"
                | "update"
                | "replace_asset"
                | "apply_assets"
                | "paste"
                | "delete"
                | "split"
                | "bind"
                | "unbind"
                | "boolean"
                | "connect"
                | "generate_signs"
        )
        .then(|| self.doc.clone());
        let id = strv(&r, "id", "");
        if matches!(op, "update" | "replace_asset") && self.doc["movements"][id].is_object() {
            self.checkpoint();
            if op == "update" {
                if let Some(p) = r["props"].as_object() {
                    for (k, v) in p {
                        self.doc["movements"][id][k] = v.clone();
                    }
                }
                if r["props"]["handle"].is_number() {
                    self.doc["movements"][id]
                        .as_object_mut()
                        .unwrap()
                        .remove("bezier_controls");
                }
                if let Some(name) = r.get("name") {
                    self.doc["movements"][id]["name"] = name.clone();
                }
            } else {
                self.replace_movement(id, &r["asset"]);
            }
            if let Some(before) = before {
                editing::sync_bindings(&before, &mut self.doc);
            }
            return Ok(json!({"ok":true}));
        }
        match strv(&r, "op", "") {
            "apron_kit" | "group" | "ungroup" => return self.group_command(&r),
            "marking_catalog" => return Ok(markings::catalog().clone()),
            "apply_assets" => {
                self.checkpoint();
                if let Some(assets) = r["assets"].as_array() {
                    for a in assets {
                        let id = strv(a, "id", "");
                        if self.doc["movements"][id].is_object() {
                            self.replace_movement(id, a);
                        } else if self.doc["assets"][id].is_object() {
                            self.doc["assets"][id] = a.clone();
                        }
                    }
                }
            }
            "move_exit_handle" => {
                let id = strv(&r, "id", "");
                let point = [
                    r["point"][0].as_f64().unwrap_or(0.),
                    r["point"][1].as_f64().unwrap_or(0.),
                ];
                let tolerance = num(&r, "snap_tolerance", 0.);
                self.checkpoint();
                if let Err(err) = stands::move_exit_handle(&mut self.doc, id, &r["handle"], point, tolerance) {
                    self.undo.pop();
                    return Err(err);
                }
            }
            "insert_exit_vertex" => {
                let id = strv(&r, "id", "");
                let point = [
                    r["point"][0].as_f64().unwrap_or(0.),
                    r["point"][1].as_f64().unwrap_or(0.),
                ];
                self.checkpoint();
                if let Err(err) = stands::insert_exit_vertex(&mut self.doc, id, point) {
                    self.undo.pop();
                    return Err(err);
                }
            }
            "remove_exit_vertex" => {
                let id = strv(&r, "id", "");
                let point = [
                    r["point"][0].as_f64().unwrap_or(0.),
                    r["point"][1].as_f64().unwrap_or(0.),
                ];
                self.checkpoint();
                if let Err(err) = stands::remove_exit_vertex(&mut self.doc, id, point) {
                    self.undo.pop();
                    return Err(err);
                }
            }
            "snap_axis" => {
                let q = [
                    r["point"][0].as_f64().unwrap_or(0.),
                    r["point"][1].as_f64().unwrap_or(0.),
                ];
                let taxi_only = r["taxi_only"] == true;
                let mut best = num(&r, "tolerance", 15.);
                let mut result = Value::Null;
                for (id, a) in self.doc["assets"].as_object().unwrap() {
                    let kind = strv(a, "kind", "");
                    let allowed = if taxi_only {
                        matches!(kind, "TAXIWAY" | "APRON_TAXIWAY" | "STAND_TAXILANE")
                    } else {
                        matches!(
                            kind,
                            "RUNWAY" | "TAXIWAY" | "APRON_TAXIWAY" | "STAND_TAXILANE" | "ROAD"
                        )
                    };
                    if r["exclude"]
                        .as_array()
                        .map(|e| e.iter().any(|v| v == id))
                        .unwrap_or(false)
                        || !allowed
                    {
                        continue;
                    }
                    let path = path_points(a);
                    let (s, p, _) = editing::project(&path, q);
                    let d = dist(q, p);
                    if d <= best {
                        best = d;
                        result = json!({"id":id,"point":p,"station":s,"distance":d});
                    }
                }
                return Ok(result);
            }
            "connect" | "boolean" | "bind" | "unbind" | "paste" => self.geometry_command(&r)?,
            "new" => {
                self.checkpoint();
                self.doc = empty();
                if r["date"].is_string() {
                    self.doc["meta"]["design_date"] = r["date"].clone();
                    self.doc["scenario"]["date"] = r["date"].clone();
                }
            }
            "load" => {
                let d = r["document"].clone();
                if !d["assets"].is_object() {
                    return Err("ACP assets must be an object".into());
                }
                self.doc = project::restore(d);
                self.undo.clear();
                self.redo.clear();
            }
            "document" => return Ok(self.doc.clone()),
            "export_acp" => return Ok(project::export(&self.doc)),
            "undo" => {
                if let Some(d) = self.undo.pop() {
                    self.redo.push(self.doc.clone());
                    self.doc = d;
                }
            }
            "redo" => {
                if let Some(d) = self.redo.pop() {
                    self.undo.push(self.doc.clone());
                    self.doc = d;
                }
            }
            "add" => {
                let p = pts(&r["points"]);
                if p.is_empty() {
                    return Err("Place points on the canvas first".into());
                }
                self.checkpoint();
                self.serial += 1;
                let id = format!(
                    "MAC-{}-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    self.serial
                );
                let kind = strv(&r, "kind", "TAXIWAY");
                let width = match kind {
                    "RUNWAY" => 45.,
                    "TAXIWAY" => 23.,
                    "ROAD" => 7.,
                    _ => 2.,
                };
                let mut props = json!({"width":width,"shoulder":if kind=="ROAD"{0.}else{7.5},"flow":"BOTH","corner_radius":25.0,"center_visible":true,"edges_visible":true,"auto_markings":true,"label_a":"18","label_b":"36","closed":false,"light_spacing":30.0,"lights_enabled":true,"mark_type":"HOLD_A","text":"A →","height":8.0});
                if kind == "MARKING" {
                    props = markings::spec(strv(&r["props"], "mark_type", "HOLD_A"))
                        .map(|s| s["defaults"].clone())
                        .unwrap_or(json!({}));
                    props["mark_type"] = json!(strv(&r["props"], "mark_type", "HOLD_A"));
                }
                if let Some(obj) = r["props"].as_object() {
                    for (k, v) in obj {
                        props[k] = v.clone();
                    }
                }
                let name = r["name"].as_str().unwrap_or(kind);
                self.doc["assets"][&id] =
                    json!({"id":id,"kind":kind,"name":name,"points":p,"props":props});
                return Ok(json!({"id":id}));
            }
            "update" => {
                let id = strv(&r, "id", "");
                if self.doc["assets"][id].is_null() {
                    return Err("Object no longer exists".into());
                }
                self.checkpoint();
                if let Some(p) = r["props"].as_object() {
                    for (k, v) in p {
                        self.doc["assets"][id]["props"][k] = v.clone();
                    }
                }
                for k in ["name", "points", "curve_nodes", "design_vertices"] {
                    if let Some(v) = r.get(k) {
                        self.doc["assets"][id][k] = v.clone();
                    }
                }
                if r["name"].is_string() {
                    let kind = strv(&self.doc["assets"][id], "kind", "");
                    let key = if kind.contains("STAND") {
                        Some("stand_number")
                    } else if kind == "TAXIWAY" {
                        Some("designation")
                    } else {
                        None
                    };
                    if let Some(key) = key {
                        self.doc["assets"][id]["props"][key] = r["name"].clone();
                    }
                }
                if r.get("points").is_some() && r.get("curve_nodes").is_none() {
                    self.doc["assets"][id]
                        .as_object_mut()
                        .unwrap()
                        .remove("curve_nodes");
                    self.doc["assets"][id]
                        .as_object_mut()
                        .unwrap()
                        .remove("design_vertices");
                }
            }
            "replace_asset" => {
                let id = strv(&r, "id", "");
                if !r["asset"].is_object() {
                    return Err("Expected an object".into());
                }
                self.checkpoint();
                self.doc["assets"][id] = r["asset"].clone();
                self.doc["assets"][id]["id"] = json!(id);
            }
            "delete" => {
                self.checkpoint();
                if let Some(ids) = r["ids"].as_array() {
                    for id in ids {
                        if let Some(id) = id.as_str() {
                            self.doc["assets"].as_object_mut().unwrap().remove(id);
                            if let Some(m) = self.doc["movements"].as_object_mut() {
                                m.remove(id);
                                m.retain(|_, v| v["from"]["asset"] != id && v["to"]["asset"] != id);
                            }
                        }
                    }
                }
                let snapshot = self.doc.clone();
                self.doc["assets"].as_object_mut().unwrap().retain(|_, a| {
                    let p = &a["props"];
                    if p["attached_mark"] == true
                        && snapshot["assets"][strv(p, "label_asset", "")].is_null()
                    {
                        return false;
                    }
                    if let Some(mid) = p["source_movement"].as_str() {
                        if snapshot["movements"][mid].is_null() {
                            return false;
                        }
                    }
                    if p["entry_attached"] == true
                        && snapshot["assets"][strv(p, "entry_asset", "")].is_null()
                    {
                        a["props"]["entry_attached"] = json!(false);
                    }
                    if a["props"]["exit_asset"].is_string()
                        && snapshot["assets"][strv(&a["props"], "exit_asset", "")].is_null()
                    {
                        a["props"].as_object_mut().unwrap().remove("exit_asset");
                    }
                    true
                });
                apron_kit::detach_missing_parents(&mut self.doc);
            }
            "meta" => {
                self.checkpoint();
                if let Some(o) = r["value"].as_object() {
                    for (k, v) in o {
                        self.doc["meta"][k] = v.clone();
                    }
                }
            }
            "bitmap" => {
                self.checkpoint();
                self.doc["bitmap_layers"] = project::bitmap_records(&self.doc);
                let id = strv(&r["value"], "id", "bitmap");
                self.doc["bitmap_layers"][id] = r["value"].clone();
            }
            "set_bitmaps" => {
                self.checkpoint();
                self.doc["bitmap_layers"] = r["value"].clone();
            }
            "remove_bitmaps" => {
                self.checkpoint();
                self.doc["bitmap_layers"] = json!({});
            }
            "generate_signs" => {
                self.checkpoint();
                let mut generated = vec![];
                if let Some(movements) = self.doc["movements"].as_object() {
                    for (id, m) in movements {
                        let from = &self.doc["assets"][strv(&m["from"], "asset", "")];
                        let to = &self.doc["assets"][strv(&m["to"], "asset", "")];
                        let path = path_points(from);
                        if path.len() < 2 || to.is_null() {
                            continue;
                        }
                        let (position, tangent) = station(&path, num(&m["from"], "station", 0.));
                        let normal = [-tangent[1], tangent[0]];
                        let q = offset(
                            position,
                            normal,
                            num(&from["props"], "width", 23.) / 2. + 10.,
                        );
                        let sign_id = format!("MAC-SIGN-{}", id);
                        let text =
                            format!("{} | {} →", strv(from, "name", "A"), strv(to, "name", "B"));
                        generated.push((sign_id.clone(),json!({"id":sign_id,"kind":"SIGN","name":text,"points":[q],"props":{"text":text,"height":6.0,"source_movement":id,"parent_id":strv(from,"id","")}})));
                    }
                }
                for (id, a) in generated {
                    self.doc["assets"][id] = a;
                }
            }
            "split" => {
                let id = strv(&r, "id", "");
                let a = self.doc["assets"][id].clone();
                let points = path_points(&a);
                if points.len() < 2 {
                    return Err("Select a route with at least two points".into());
                }
                let total: f64 = points.windows(2).map(|w| dist(w[0], w[1])).sum();
                let half = total / 2.;
                let mut length = 0.;
                let mut left = vec![points[0]];
                let mut right = vec![];
                for w in points.windows(2) {
                    let d = dist(w[0], w[1]);
                    if right.is_empty() && length + d >= half {
                        let middle = mix(w[0], w[1], (half - length) / d.max(0.001));
                        left.push(middle);
                        right.push(middle);
                        right.push(w[1]);
                    } else if right.is_empty() {
                        left.push(w[1]);
                    } else {
                        right.push(w[1]);
                    }
                    length += d;
                }
                self.checkpoint();
                self.serial += 1;
                let new_id = format!(
                    "{}-split-{}-{}",
                    id,
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                    self.serial
                );
                let mut other = a.clone();
                self.doc["assets"][id]["points"] = json!(left);
                other["points"] = json!(right);
                other["id"] = json!(new_id);
                other["name"] = json!(format!("{} B", strv(&a, "name", "Route")));
                for key in ["curve_nodes", "design_vertices"] {
                    self.doc["assets"][id].as_object_mut().unwrap().remove(key);
                    other.as_object_mut().unwrap().remove(key);
                }
                self.doc["assets"][&new_id] = other;
                if let Some(movements) = self.doc["movements"].as_object_mut() {
                    for m in movements.values_mut() {
                        for k in ["from", "to"] {
                            if m[k]["asset"] == id && num(&m[k], "station", 0.) > half {
                                let distance = num(&m[k], "station", 0.) - half;
                                m[k]["asset"] = json!(new_id);
                                m[k]["station"] = json!(distance);
                            }
                        }
                    }
                }
                for a in self.doc["assets"].as_object_mut().unwrap().values_mut() {
                    for (parent, key) in [
                        ("label_asset", "attached_station"),
                        ("entry_asset", "entry_station"),
                        ("exit_asset", "exit_station"),
                    ] {
                        if a["props"][parent] == id && num(&a["props"], key, 0.) > half {
                            let s = num(&a["props"], key, 0.) - half;
                            a["props"][parent] = json!(new_id);
                            a["props"][key] = json!(s);
                        }
                    }
                }
            }
            "render" => return Ok(render(&self.doc, strv(&r, "mode", "edit"), &r["hidden"])),
            "svg" => {
                let mut scene = render(&self.doc, strv(&r, "mode", "edit"), &r["hidden"]);
                if r["transparent"] == true {
                    scene["background"] = json!("none");
                }
                return Ok(json!({"svg": svg(&scene)}));
            }
            "review" => {
                let mut issues = vec![];
                for (id, a) in self.doc["assets"].as_object().unwrap() {
                    let p = pts(&a["points"]);
                    if p.len() < 2 {
                        continue;
                    }
                    if strv(a, "kind", "") == "RUNWAY"
                        && dist(p[0], *p.last().unwrap()) < num(&a["props"], "width", 45.) * 10.
                    {
                        issues.push(json!({"id":id,"message":"Runway length is less than ten times its width"}));
                    }
                    if num(&a["props"], "width", 1.) <= 0. {
                        issues.push(json!({"id":id,"message":"Width must be greater than zero"}));
                    }
                }
                return Ok(json!(issues));
            }
            _ => return Err("Unknown engine operation".into()),
        }
        if let Some(before) = before {
            editing::sync_bindings(&before, &mut self.doc);
        }
        Ok(json!({"ok":true,"canUndo":!self.undo.is_empty(),"canRedo":!self.redo.is_empty()}))
    }
}

fn path_points(a: &Value) -> Vec<P> {
    let nodes = match a["curve_nodes"].as_array() {
        Some(n) if n.len() > 1 => n,
        _ => return rounded(&pts(&a["points"]), num(&a["props"], "corner_radius", 0.)),
    };
    let mut p = vec![];
    for pair in nodes.windows(2) {
        let point =
            |v: &Value| -> [f64; 2] { [v[0].as_f64().unwrap_or(0.), v[1].as_f64().unwrap_or(0.)] };
        let a = point(&pair[0]["p"]);
        let b = point(&pair[0]["outgoing"]);
        let c = point(&pair[1]["incoming"]);
        let d = point(&pair[1]["p"]);
        for i in 0..=16 {
            let t = i as f64 / 16.;
            let u = 1. - t;
            p.push([
                u * u * u * a[0] + 3. * u * u * t * b[0] + 3. * u * t * t * c[0] + t * t * t * d[0],
                u * u * u * a[1] + 3. * u * u * t * b[1] + 3. * u * t * t * c[1] + t * t * t * d[1],
            ]);
        }
    }
    p
}
fn point_to_segment_distance(p: P, q: P, x: P) -> f64 {
    let dx = q[0] - p[0];
    let dy = q[1] - p[1];
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-12 {
        return dist(p, x);
    }
    let t = (((x[0] - p[0]) * dx + (x[1] - p[1]) * dy) / len2).clamp(0., 1.);
    dist([p[0] + t * dx, p[1] + t * dy], x)
}
fn eval_cubic_adaptive(p: P, a: P, b: P, q: P, tolerance: f64, depth: usize, out: &mut Vec<P>) {
    let chord = dist(p, q);
    let flat = point_to_segment_distance(p, q, a).max(point_to_segment_distance(p, q, b))
        <= tolerance
        && dist(p, a) + dist(a, b) + dist(b, q) - chord <= tolerance;
    if depth >= 14 || flat {
        if let Some(&last) = out.last() {
            if dist(last, q) > 1e-8 {
                out.push(q);
            }
        }
        return;
    }
    let mid = |u: P, v: P| [(u[0] + v[0]) * 0.5, (u[1] + v[1]) * 0.5];
    let pa = mid(p, a);
    let ab = mid(a, b);
    let bq = mid(b, q);
    let x = mid(pa, ab);
    let y = mid(ab, bq);
    let z = mid(x, y);
    eval_cubic_adaptive(p, pa, x, z, tolerance, depth + 1, out);
    eval_cubic_adaptive(z, y, bq, q, tolerance, depth + 1, out);
}
/// Circular corner fillets converted to cubic arcs and adaptively sampled,
/// matching upstream curve_model.rounded_nodes + evaluate.
fn rounded(points: &[P], radius: f64) -> Vec<P> {
    if points.len() < 3 || !radius.is_finite() || radius <= 0. {
        return points.to_vec();
    }
    if points.windows(2).any(|w| dist(w[0], w[1]) < 0.05) {
        return points.to_vec();
    }
    struct CurveNode {
        p: P,
        incoming: P,
        outgoing: P,
    }
    let plain = |p: P| CurveNode {
        p,
        incoming: p,
        outgoing: p,
    };
    let mut nodes = vec![plain(points[0])];
    for i in 1..points.len() - 1 {
        let prev = points[i - 1];
        let p = points[i];
        let next = points[i + 1];
        let l1 = dist(prev, p);
        let l2 = dist(p, next);
        let u = [(p[0] - prev[0]) / l1, (p[1] - prev[1]) / l1];
        let v = [(next[0] - p[0]) / l2, (next[1] - p[1]) / l2];
        let angle = (u[0] * v[0] + u[1] * v[1]).clamp(-1., 1.).acos();
        if angle > 175_f64.to_radians() {
            return points.to_vec();
        }
        if angle < 1e-5 {
            nodes.push(plain(p));
            continue;
        }
        let tan_half = (angle * 0.5).tan();
        let d = (radius * tan_half).min(l1 * 0.49).min(l2 * 0.49);
        let effective = d / tan_half;
        let h = (4. / 3.) * effective * (angle * 0.25).tan();
        let a = [p[0] - u[0] * d, p[1] - u[1] * d];
        let b = [p[0] + v[0] * d, p[1] + v[1] * d];
        nodes.push(CurveNode {
            p: a,
            incoming: a,
            outgoing: [a[0] + u[0] * h, a[1] + u[1] * h],
        });
        nodes.push(CurveNode {
            p: b,
            incoming: [b[0] - v[0] * h, b[1] - v[1] * h],
            outgoing: b,
        });
    }
    nodes.push(plain(*points.last().unwrap()));
    let mut result = vec![nodes[0].p];
    for pair in nodes.windows(2) {
        eval_cubic_adaptive(
            pair[0].p,
            pair[0].outgoing,
            pair[1].incoming,
            pair[1].p,
            0.03,
            0,
            &mut result,
        );
    }
    if result.len() < 2 || result.len() > 5000 {
        return points.to_vec();
    }
    result
}
fn station(points: &[P], mut distance: f64) -> (P, P) {
    for w in points.windows(2) {
        let length = dist(w[0], w[1]);
        if length < 0.001 {
            continue;
        }
        if distance <= length {
            return (
                mix(w[0], w[1], (distance / length).clamp(0., 1.)),
                [(w[1][0] - w[0][0]) / length, (w[1][1] - w[0][1]) / length],
            );
        }
        distance -= length;
    }
    let last = *points.last().unwrap_or(&[0., 0.]);
    (last, [1., 0.])
}
struct Painter {
    items: Vec<Value>,
    id: String,
}
impl Painter {
    fn region(&mut self, region: &geo::MultiPolygon<f64>, fill: &str, stroke: &str, width: f64) {
        for poly in &region.0 {
            let rings: Vec<Vec<P>> = std::iter::once(poly.exterior())
                .chain(poly.interiors().iter())
                .map(|r| r.0.iter().map(|c| [c.x, c.y]).collect())
                .collect();
            self.items.push(json!({"type":"polygon","id":self.id,"points":rings[0],"rings":rings,"fill":fill,"stroke":stroke,"width":width}));
        }
    }
    fn line(&mut self, p: &[P], color: &str, width: f64, dash: &[f64]) {
        self.items.push(
            json!({"type":"path","id":self.id,"points":p,"stroke":color,"width":width,"dash":dash}),
        );
    }
    fn polygon(&mut self, p: &[P], fill: &str, stroke: &str, width: f64) {
        self.items.push(json!({"type":"polygon","id":self.id,"points":p,"fill":fill,"stroke":stroke,"width":width}));
    }
    fn circle(&mut self, p: P, r: f64, color: &str) {
        self.items
            .push(json!({"type":"circle","id":self.id,"point":p,"radius":r,"fill":color}));
    }
    fn text(&mut self, p: P, text: &str, size: f64, color: &str, angle: f64) {
        self.items.push(json!({"type":"text","id":self.id,"point":p,"text":text,"size":size,"fill":color,"angle":angle}));
    }
}
fn rank(k: &str) -> u8 {
    match k {
        "APRON" | "DEICE10" => 0,
        "ROAD" => 1,
        "RUNWAY" | "STOPWAY" => 2,
        "TAXIWAY" => 3,
        "BUILDING" | "TERMINAL" | "HANGAR19" | "EQUIPMENT" => 4,
        "STAND" | "REMOTE_STAND" | "AUX_STAND19" => 5,
        _ => 6,
    }
}
fn lighting(p: &mut Painter, points: &[P], width: f64, runway: bool, props: &Value, time: f64) {
    if props["lights_enabled"] == false {
        return;
    }
    let spacing = num(props, "light_spacing", if runway { 30. } else { 15. }).max(2.);
    for seg in points.windows(2) {
        let a = seg[0];
        let b = seg[1];
        let l = dist(a, b);
        if l < 0.01 {
            continue;
        }
        let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
        let count = (l / spacing).ceil() as usize;
        for i in 0..=count.min(3000) {
            let q = mix(a, b, i as f64 / count.max(1) as f64);
            for side in [-1., 1.] {
                p.circle(
                    offset(q, n, side * (width / 2. + 1.5)),
                    1.3,
                    if runway { "#fff1c1" } else { "#398cff" },
                );
            }
            p.circle(q, 0.95, if runway { "#f9fafb" } else { "#39e49b" });
        }
    }
    if runway && points.len() > 1 {
        for end in 0..2 {
            let a = points[if end == 0 { 0 } else { points.len() - 1 }];
            let b = points[if end == 0 { 1 } else { points.len() - 2 }];
            let l = dist(a, b);
            let t = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let n = [-t[1], t[0]];
            for i in -5..=5 {
                p.circle(
                    offset(a, n, i as f64 * width / 10.),
                    1.5,
                    if end == 0 { "#47ed9c" } else { "#ff4a58" },
                );
            }
            if props["approach_lights"] != false {
                for i in 1..=20 {
                    let q = offset(a, t, -30. * i as f64);
                    p.circle(
                        q,
                        1.6,
                        if i > 14 && (i as f64 / 4. + time).sin() > 0.5 {
                            "#ffdd71"
                        } else {
                            "#f1f5f9"
                        },
                    );
                    if i == 10 {
                        for j in -5..=5 {
                            p.circle(offset(q, n, j as f64 * 3.), 1.4, "#f1f5f9");
                        }
                    }
                }
            }
            if props["papi"] != false {
                for i in 0..4 {
                    p.circle(
                        offset(offset(a, t, 300.), n, width / 2. + 16. + i as f64 * 9.),
                        2.8,
                        if i < 2 { "#ff4050" } else { "#ffffff" },
                    );
                }
            }
        }
    }
}
pub fn render(doc: &Value, mode: &str, hidden: &Value) -> Value {
    let regions = editing::boolean_regions(doc);
    let connections = editing::connections(doc);
    let mut objects = doc["assets"].as_object().cloned().unwrap_or_default();
    for (id, a) in &connections {
        if a["props"]["enabled"] == false
            || (a["props"]["guide_visible"] == false && a["props"]["pavement_visible"] == false)
        {
            continue;
        }
        let mut route = a.clone();
        route["kind"] = json!("TAXIWAY");
        objects.insert(id.clone(), route);
    }
    let mut p = Painter {
        items: vec![],
        id: String::new(),
    };
    let mut assets: Vec<(&String, &Value)> = objects.iter().collect();
    assets.sort_by_key(|(_, a)| rank(strv(a, "kind", "")));
    let night = mode == "lighting";
    let chart = mode == "chart";
    let segments = mode == "taxiways";
    let mut lamps = vec![];
    surfaces::draw(&mut p, doc, &objects, &regions, mode, hidden);
    for (id, a) in assets {
        let k = strv(a, "kind", "");
        if hidden
            .as_array()
            .map(|h| h.iter().any(|v| v == k))
            .unwrap_or(false)
        {
            continue;
        }
        if a["props"]["hidden"] == true {
            continue;
        }
        if chart && doc["meta"]["chart_f8"]["visible"][k] == false {
            continue;
        }
        let points = if matches!(k, "RUNWAY" | "TAXIWAY" | "ROAD") {
            path_points(a)
        } else {
            pts(&a["points"])
        };
        if points.is_empty() {
            continue;
        }
        let props = &a["props"];
        let w = num(props, "width", 23.).max(0.1);
        p.id = id.clone();
        let name = strv(a, "name", "");
        let middle = points[points.len() / 2];
        let first = points[0];
        let last = *points.last().unwrap();
        let yellow = if chart { "#333333" } else { "#ffdc63" };
        let white = if night { "#8795a8" } else { "#f7f7f2" };
        match k {
            "RUNWAY" | "STOPWAY" | "TAXIWAY" | "ROAD" => {
                let runway = k == "RUNWAY";
                let road = k == "ROAD";
                if props["center_visible"] != false {
                    let colors = [
                        "#55baff", "#ff9c62", "#a491ff", "#55d6b0", "#ed89b4", "#dfc266",
                    ];
                    let hash = id.bytes().map(|v| v as usize).sum::<usize>();
                    p.line(
                        &points,
                        if segments {
                            colors[hash % colors.len()]
                        } else if runway || road {
                            white
                        } else {
                            yellow
                        },
                        if segments {
                            3.
                        } else if runway {
                            0.9
                        } else {
                            0.4
                        },
                        if runway {
                            &[30., 20.]
                        } else if road {
                            &[3., 3.]
                        } else {
                            &[]
                        },
                    );
                }
                if runway && points.len() > 1 {
                    let l = dist(first, last).max(0.001);
                    let t = [(last[0] - first[0]) / l, (last[1] - first[1]) / l];
                    let n = [-t[1], t[0]];
                    let heading = (last[0] - first[0])
                        .atan2(last[1] - first[1])
                        .to_degrees()
                        .rem_euclid(360.);
                    let number = ((heading - num(&doc["meta"], "magnetic_declination", 0.)) / 10.)
                        .round() as i32;
                    let auto = props["auto_number"] != false;
                    for end in 0..2 {
                        let a = if end == 0 { first } else { last };
                        let dir = if end == 0 { 1. } else { -1. };
                        let label = if auto {
                            format!(
                                "{:02}",
                                if end == 0 {
                                    (number - 1).rem_euclid(36) + 1
                                } else {
                                    (number + 17).rem_euclid(36) + 1
                                }
                            )
                        } else {
                            strv(
                                props,
                                if end == 0 { "label_a" } else { "label_b" },
                                if end == 0 { "18" } else { "36" },
                            )
                            .to_string()
                        };
                        p.text(
                            offset(a, t, dir * 140.),
                            &label,
                            w * 0.4,
                            white,
                            if end == 0 {
                                heading - 90.
                            } else {
                                heading + 90.
                            },
                        );
                        if props["auto_markings"] != false {
                            for i in [-4., -3., -2., 2., 3., 4.] {
                                let q = offset(offset(a, t, dir * 25.), n, i * w / 12.);
                                p.line(&[q, offset(q, t, dir * 30.)], white, w / 20., &[]);
                            }
                            for s in [-1., 1.] {
                                let q = offset(offset(a, t, dir * 300.), n, s * w * 0.25);
                                p.line(&[q, offset(q, t, dir * 45.)], white, w * 0.15, &[]);
                            }
                        }
                        let stop = num(props, if end == 0 { "stopway_a" } else { "stopway_b" }, 0.);
                        if stop > 0. {
                            p.line(&[a, offset(a, t, -dir * stop)], "#8a806b", w, &[]);
                            for d in (10..stop as usize).step_by(20) {
                                let q = offset(a, t, -dir * d as f64);
                                p.line(
                                    &[
                                        offset(q, n, -w * 0.3),
                                        offset(q, t, -dir * 8.),
                                        offset(q, n, w * 0.3),
                                    ],
                                    yellow,
                                    1.,
                                    &[],
                                );
                            }
                        }
                    }
                    if chart {
                        p.text(
                            offset(mix(first, last, 0.5), n, w + 18.),
                            &format!("{:.0} × {:.0} m", l, w),
                            20.,
                            "#222222",
                            heading - 90.,
                        );
                    }
                }
                if !night && !chart && !runway {
                    p.text(
                        middle,
                        name,
                        if road { 6. } else { 12. },
                        if segments { "#ffffff" } else { "#28323c" },
                        0.,
                    );
                }
                if night && !road {
                    lamps.push((id.clone(), points.clone(), w, runway, props.clone()));
                }
                if props["closed"] == true {
                    for q in [first, middle, last] {
                        let s = w * 0.32;
                        p.line(
                            &[[q[0] - s, q[1] - s], [q[0] + s, q[1] + s]],
                            "#ffdc63",
                            2.,
                            &[],
                        );
                        p.line(
                            &[[q[0] - s, q[1] + s], [q[0] + s, q[1] - s]],
                            "#ffdc63",
                            2.,
                            &[],
                        );
                    }
                }
            }
            "APRON" | "DEICE10" | "BUILDING" | "TERMINAL" | "HANGAR19" | "EQUIPMENT" => {
                if let Some(group) = a["props"]["apron_boolean_group20_18"].as_str() {
                    if doc["groups"][group]["macos_area"].is_number() && !regions.contains_key(id) {
                        continue;
                    }
                }
                let building = matches!(k, "BUILDING" | "TERMINAL" | "HANGAR19" | "EQUIPMENT");
                let poly = if points.len() == 2 {
                    vec![first, [last[0], first[1]], last, [first[0], last[1]]]
                } else {
                    points.clone()
                };
                let fill = strv(
                    props,
                    "fill",
                    if building {
                        if night {
                            "#293d56"
                        } else {
                            "#b7c5d0"
                        }
                    } else {
                        if night {
                            "#1c2939"
                        } else if chart {
                            "#eeeeea"
                        } else {
                            "#b9b7ab"
                        }
                    },
                );
                if k == "APRON" || k == "DEICE10" {
                } else if let Some(region) = regions.get(id) {
                    p.region(region, fill, if chart { "#555555" } else { "#8b9298" }, 0.6);
                } else {
                    p.polygon(&poly, fill, if chart { "#555555" } else { "#8b9298" }, 0.6);
                }
                if building {
                    let center = [
                        points.iter().map(|p| p[0]).sum::<f64>() / points.len() as f64,
                        points.iter().map(|p| p[1]).sum::<f64>() / points.len() as f64,
                    ];
                    p.text(
                        center,
                        name,
                        15.,
                        if night { "#adc7e2" } else { "#43566a" },
                        0.,
                    );
                }
            }
            "STAND" | "REMOTE_STAND" | "AUX_STAND19" => stands::draw(&mut p, a, doc, night, chart),
            "SIGN" | "BOARD" => {
                let size = num(props, "height", 8.);
                let text = strv(props, "text", name);
                let width = text.chars().count() as f64 * size * 0.7 + size;
                p.polygon(
                    &[
                        [first[0] - width / 2., first[1] - size],
                        [first[0] + width / 2., first[1] - size],
                        [first[0] + width / 2., first[1] + size],
                        [first[0] - width / 2., first[1] + size],
                    ],
                    "#f8d34e",
                    "#252525",
                    0.6,
                );
                p.text(first, text, size, "#171717", num(props, "rotation", 0.));
            }
            "MARKING" => markings::draw(&mut p, a, chart),
            "LIGHT" | "PAPI" => {
                let color = strv(props, "color", "#48dfa0");
                if k == "PAPI" {
                    for i in 0..4 {
                        p.circle(
                            [first[0] + i as f64 * 9., first[1]],
                            2.5,
                            if i < 2 { "#ff4050" } else { "#ffffff" },
                        );
                    }
                } else {
                    for q in &points {
                        p.circle(*q, num(props, "radius", 2.), color);
                    }
                }
            }
            "ARP" => {
                p.circle(first, 10., "#ffffff");
                p.line(
                    &[[first[0] - 15., first[1]], [first[0] + 15., first[1]]],
                    "#222222",
                    1.,
                    &[],
                );
                p.line(
                    &[[first[0], first[1] - 15.], [first[0], first[1] + 15.]],
                    "#222222",
                    1.,
                    &[],
                );
                p.text([first[0] + 28., first[1]], "ARP", 12., "#222222", 0.);
            }
            "HOTSPOT" => {
                if points.len() > 2 {
                    p.polygon(&points, "none", "#e4615c", 2.);
                } else {
                    let r = if points.len() > 1 {
                        dist(first, last)
                    } else {
                        35.
                    };
                    let circle: Vec<P> = (0..=48)
                        .map(|i| {
                            let t = i as f64 / 48. * std::f64::consts::TAU;
                            [first[0] + r * t.cos(), first[1] + r * t.sin()]
                        })
                        .collect();
                    p.line(&circle, "#e4615c", 2., &[]);
                }
                p.text(first, name, 14., "#c44a48", 0.);
            }
            "WINDSOCK" => {
                p.line(&[first, [first[0], first[1] + 18.]], "#333333", 1., &[]);
                p.polygon(
                    &[
                        [first[0], first[1] + 18.],
                        [first[0] + 22., first[1] + 13.],
                        [first[0] + 22., first[1] + 19.],
                    ],
                    "#ed8754",
                    "#333333",
                    0.5,
                );
            }
            _ => {
                if points.len() > 2 {
                    p.polygon(
                        &points,
                        if night { "#30425a" } else { "#aab3bc" },
                        "#6d7986",
                        0.5,
                    );
                } else {
                    p.line(&points, "#9baabd", 2., &[]);
                }
            }
        }
    }
    for (id, points, w, runway, props) in lamps {
        p.id = id;
        lighting(&mut p, &points, w, runway, &props, 0.);
    }
    if chart {
        if let Some(symbols) = doc["meta"]["chart_f8"]["symbols"].as_object() {
            for (id, s) in symbols {
                p.id = id.clone();
                let point = [
                    s["point"][0].as_f64().unwrap_or(0.),
                    s["point"][1].as_f64().unwrap_or(0.),
                ];
                let vertices = pts(&s["vertices"]);
                if vertices.len() > 2 {
                    p.polygon(&vertices, "none", "#ba5454", 2.);
                }
                p.text(point, strv(s, "label", "HS"), 14., "#b34c4c", 0.);
            }
        }
    }
    let mut exit_handles = serde_json::Map::new();
    if let Some(assets) = doc["assets"].as_object() {
        for (id, a) in assets {
            if hidden
                .as_array()
                .map(|h| h.iter().any(|v| v == id))
                .unwrap_or(false)
                || a["props"]["hidden"] == true
            {
                continue;
            }
            let handles = stands::exit_handles(a, doc);
            if !handles.is_empty() {
                exit_handles.insert(id.clone(), json!(handles));
            }
        }
    }
    let bitmaps = project::bitmaps(doc);
    let bounds = bounds::painted(&p.items, &bitmaps);
    let export_bounds = bounds::export(bounds);
    json!({"items":p.items,"connections":connections,"exit_handles":exit_handles,"bitmaps":bitmaps,"bounds":bounds,"export_bounds":export_bounds,"background":if night{"#101927"}else if chart{"#ffffff"}else{"#e9ece9"}})
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn svg(scene: &Value) -> String {
    let b = &scene["export_bounds"];
    let x = b[0].as_f64().unwrap_or(-500.);
    let y = b[1].as_f64().unwrap_or(-500.);
    let w = b[2].as_f64().unwrap_or(500.) - x;
    let h = b[3].as_f64().unwrap_or(500.) - y;
    let mut s=format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/><g transform=\"translate(0 {}) scale(1 -1)\">",x,y,w,h,x,y,w,h,strv(scene,"background","#ffffff"),2.*y+h);
    if let Some(bitmaps) = scene["bitmaps"].as_array() {
        for layer in bitmaps {
            if layer["hidden"] == true {
                continue;
            }
            if let Some(data) = layer["data"].as_str() {
                let mime = if data.starts_with("/9j/") {
                    "image/jpeg"
                } else if data.starts_with("iVBOR") {
                    "image/png"
                } else {
                    "image/tiff"
                };
                let cx = num(layer, "x", 0.) + num(layer, "width", 1000.) / 2.;
                let cy = num(layer, "y", 0.) + num(layer, "height", 1000.) / 2.;
                s.push_str(&format!(
                    "<g transform=\"rotate({} {} {})\">",
                    num(layer, "rotation", 0.),
                    cx,
                    cy
                ));
                s.push_str(&format!("<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" transform=\"translate(0 {}) scale(1 -1)\" opacity=\"{}\" href=\"data:{};base64,{}\"/>",num(layer,"x",0.),num(layer,"y",0.),num(layer,"width",1000.),num(layer,"height",1000.),num(layer,"y",0.)*2.+num(layer,"height",1000.),num(layer,"opacity",0.5),mime,esc(data)));
                s.push_str("</g>");
            }
        }
    }
    for i in scene["items"].as_array().unwrap() {
        let fill = esc(strv(i, "fill", "none"));
        let stroke = esc(strv(i, "stroke", "none"));
        if let Some(rings) = i["rings"].as_array() {
            let d = rings
                .iter()
                .map(|ring| {
                    let p = pts(ring);
                    format!(
                        "M {} Z",
                        p.iter()
                            .map(|p| format!("{},{}", p[0], p[1]))
                            .collect::<Vec<_>>()
                            .join(" L ")
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            s.push_str(&format!("<path d=\"{}\" fill=\"{}\" fill-rule=\"evenodd\" stroke=\"{}\" stroke-width=\"{}\"/>",d,fill,stroke,num(i,"width",1.)));
            continue;
        }
        match strv(i,"type",""){
 "path"|"polygon"=>{let points=pts(&i["points"]).iter().map(|p|format!("{},{}",p[0],p[1])).collect::<Vec<_>>().join(" ");let dash=i["dash"].as_array().map(|a|a.iter().map(|v|v.to_string()).collect::<Vec<_>>().join(",")).unwrap_or_default();s.push_str(&format!("<{} points=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-dasharray=\"{}\"/>",if i["type"]=="polygon"{"polygon"}else{"polyline"},points,fill,stroke,num(i,"width",1.),dash));},
 "circle"=>s.push_str(&format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>",i["point"][0],i["point"][1],num(i,"radius",1.),fill)),
 "text"=>s.push_str(&format!("<text transform=\"translate({} {}) rotate({}) scale(1 -1)\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"Helvetica,Arial,sans-serif\" font-size=\"{}\" fill=\"{}\"{}>{}</text>",i["point"][0],i["point"][1],num(i,"angle",0.),num(i,"size",10.),fill,i["text_width"].as_f64().map(|w|format!(" textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\"",w)).unwrap_or_default(),esc(strv(i,"text","")))),_=>{}
 }
    }
    s.push_str("</g></svg>");
    s
}

#[no_mangle]
pub extern "C" fn ac_new() -> *mut Engine {
    Box::into_raw(Box::new(Engine::default()))
}
#[no_mangle]
pub unsafe extern "C" fn ac_free(e: *mut Engine) {
    if !e.is_null() {
        drop(Box::from_raw(e));
    }
}
#[no_mangle]
pub unsafe extern "C" fn ac_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}
#[no_mangle]
pub unsafe extern "C" fn ac_request(e: *mut Engine, r: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if e.is_null() || r.is_null() {
            return json!({"error":"Missing engine or request"});
        }
        match serde_json::from_slice(CStr::from_ptr(r).to_bytes()) {
            Ok(v) => match (*e).request(v) {
                Ok(v) => v,
                Err(err) => json!({"error":err}),
            },
            Err(err) => json!({"error":err.to_string()}),
        }
    }))
    .unwrap_or_else(|_| json!({"error":"Engine could not process this operation"}));
    CString::new(result.to_string()).unwrap().into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acp_roundtrip_edit_undo() {
        let mut e = Engine::default();
        let d: Value = serde_json::from_str(include_str!("../../Examples/ZSQD.ACP")).unwrap();
        e.request(json!({"op":"load","document":d})).unwrap();
        assert_eq!(e.doc, d);
        let id = e.doc["assets"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        e.request(json!({"op":"update","id":id,"props":{"width":99}}))
            .unwrap();
        e.request(json!({"op":"undo"})).unwrap();
        assert_eq!(e.doc, d);
        for mode in ["edit", "signs", "taxiways", "lighting", "chart"] {
            let scene = render(&d, mode, &Value::Null);
            assert!(scene["items"].as_array().unwrap().len() > 100);
            assert!(svg(&scene).starts_with("<svg"));
        }
    }
}
