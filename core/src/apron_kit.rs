// SPDX-License-Identifier: GPL-3.0-only
//! Candidate apron kit and ACP organizational groups, ported from apron_markings.py.
use super::*;
use geo::{Area, BooleanOps, LineString, MultiPolygon, Polygon};

fn parent(a: &Value) -> Value {
    a.get("container_id")
        .cloned()
        .unwrap_or_else(|| a["props"]["parent_id"].clone())
}

pub(super) fn detach_missing_parents(doc: &mut Value) {
    let snapshot = doc.clone();
    for table in ["assets", "movements", "groups"] {
        if let Some(objects) = doc[table].as_object_mut() {
            for a in objects.values_mut() {
                if let Some(id) = parent(a).as_str() {
                    if snapshot["assets"][id].is_null() && snapshot["groups"][id].is_null() {
                        a["container_id"] = Value::Null;
                        if let Some(props) = a["props"].as_object_mut() {
                            props.remove("parent_id");
                        }
                    }
                }
            }
        }
    }
}

impl Engine {
    pub(super) fn group_command(&mut self, r: &Value) -> Result<Value, String> {
        let op = strv(r, "op", "");
        let id = strv(r, "id", "");
        if op == "ungroup" {
            let g = self.doc["groups"][id].clone();
            if !g.is_object() || !g["macos_area"].is_null() {
                return Err("Select an organizational group".into());
            }
            self.checkpoint();
            for table in ["assets", "movements", "groups"] {
                if let Some(objects) = self.doc[table].as_object_mut() {
                    for a in objects.values_mut() {
                        if parent(a) == id {
                            a["container_id"] = parent(&g);
                        }
                    }
                }
            }
            self.doc["groups"].as_object_mut().unwrap().remove(id);
            return Ok(json!({"ok":true}));
        }
        let mut created = vec![];
        let mut skipped = vec![];
        let mut candidates = vec![];
        let mut ids: Vec<String> = r["ids"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let mut container = Value::Null;
        if op == "apron_kit" {
            let apron = &self.doc["assets"][id];
            if apron["kind"] != "APRON" {
                return Err("Select an apron first".into());
            }
            let mut p = pts(&apron["points"]);
            if p.len() == 2 {
                p = vec![p[0], [p[1][0], p[0][1]], p[1], [p[0][0], p[1][1]]];
            }
            if p.len() < 3 || dist(p[0], p[1]) < 0.001 {
                return Err("Apron needs a valid first edge".into());
            }
            let regions = editing::boolean_regions(&self.doc);
            let region = regions.get(id).cloned().unwrap_or_else(|| {
                MultiPolygon(vec![Polygon::new(
                    LineString::from(p.iter().map(|q| (q[0], q[1])).collect::<Vec<_>>()),
                    vec![],
                )])
            });
            let length = dist(p[0], p[1]);
            let u = [(p[1][0] - p[0][0]) / length, (p[1][1] - p[0][1]) / length];
            let mut v = [-u[1], u[0]];
            let center = [
                p.iter().map(|q| q[0]).sum::<f64>() / p.len() as f64,
                p.iter().map(|q| q[1]).sum::<f64>() / p.len() as f64,
            ];
            if (center[0] - p[0][0]) * v[0] + (center[1] - p[0][1]) * v[1] < 0. {
                v = [-v[0], -v[1]];
            }
            let anchor = pts(&json!([r["anchor"]]))
                .first()
                .copied()
                .unwrap_or(offset(offset(p[0], u, 12.), v, 12.));
            for (i, key) in [
                "VEHICLE_BELT",
                "VEHICLE_TRACTOR",
                "VEHICLE_BUS",
                "VEHICLE_PLATFORM",
                "VEHICLE_SERVICE",
                "CHOCKS",
                "WORK_WAIT",
                "TEMP_WAIT",
                "BRIDGE_COMPOSITE",
                "EQUIPMENT_ZONE",
                "PALLETS",
                "TRANSFER",
                "HYDRANT",
                "PIT",
            ]
            .iter()
            .enumerate()
            {
                let point = |x: f64, y: f64| {
                    offset(
                        offset(anchor, u, (i % 4) as f64 * 26. + x),
                        v,
                        (i / 4) as f64 * 24. + y,
                    )
                };
                let footprint = Polygon::new(
                    LineString::from(vec![
                        point(-9., -6.),
                        point(9., -6.),
                        point(9., 6.),
                        point(-9., 6.),
                    ]),
                    vec![],
                );
                // Test the complete area: corner-only checks miss concavities and holes.
                if MultiPolygon(vec![footprint])
                    .difference(&region)
                    .unsigned_area()
                    > 1e-7
                {
                    skipped.push(*key);
                    continue;
                }
                let spec = markings::spec(key).ok_or("Unknown apron template")?;
                let points = if spec["mode"] == "AREA" {
                    vec![
                        point(-8., -5.),
                        point(8., -5.),
                        point(8., 5.),
                        point(-8., 5.),
                    ]
                } else {
                    vec![point(0., 0.), point(10., 0.)]
                };
                let mut props = spec["defaults"].clone();
                props["mark_type"] = json!(key);
                if matches!(*key, "HYDRANT" | "PIT") {
                    let prefix = if *key == "HYDRANT" { "H" } else { "J" };
                    let mut index = 1;
                    while self.doc["assets"]
                        .as_object()
                        .unwrap()
                        .values()
                        .any(|a| a["props"]["text"] == format!("{prefix}{index}"))
                    {
                        index += 1;
                    }
                    props["text"] = json!(format!("{prefix}{index}"));
                }
                candidates.push(
                    json!({"kind":"MARKING","name":spec["name"],"points":points,"props":props}),
                );
            }
            container = json!(id);
        } else {
            ids.sort();
            ids.dedup();
            if ids.is_empty()
                || ids.iter().any(|id| {
                    !self.doc["assets"][id].is_object() && !self.doc["movements"][id].is_object()
                })
            {
                return Err("Select objects to group".into());
            }
            let object = |id: &str| {
                if self.doc["assets"][id].is_object() {
                    &self.doc["assets"][id]
                } else {
                    &self.doc["movements"][id]
                }
            };
            let first = parent(object(&ids[0]));
            if ids.iter().all(|id| parent(object(id)) == first) {
                container = first;
            }
            // Avoid making an apron a descendant of its own child group.
            if !container.is_null()
                && ids
                    .iter()
                    .any(|id| self.doc["assets"][id]["kind"] == "APRON")
            {
                container = Value::Null;
            }
        }
        self.checkpoint();
        self.serial += 1;
        let gid = format!(
            "G-MAC-{}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            self.serial
        );
        if !self.doc["groups"].is_object() {
            self.doc["groups"] = json!({});
        }
        self.doc["groups"][&gid] = json!({"id":gid,"name":if op=="apron_kit" {"机坪配套标记（候选布局）"} else {strv(r,"name","Group")},"container_id":container});
        for (i, mut a) in candidates.into_iter().enumerate() {
            let mid = format!("{gid}-{}", i + 1);
            a["id"] = json!(mid);
            a["container_id"] = json!(gid);
            self.doc["assets"][&mid] = a;
            created.push(mid);
        }
        for id in &ids {
            let table = if self.doc["assets"][id].is_object() {
                "assets"
            } else {
                "movements"
            };
            self.doc[table][id]["container_id"] = json!(gid);
        }
        Ok(json!({"group":gid,"created":created,"skipped":skipped}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kit_transaction_containment_and_hierarchy() {
        let mut e = Engine::default();
        let id = e
            .request(json!({"op":"add","kind":"APRON","points":[[0,0],[120,0],[120,110],[0,110]]}))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let before = e.doc.clone();
        let kit = e.request(json!({"op":"apron_kit","id":id})).unwrap();
        assert_eq!(kit["created"].as_array().unwrap().len(), 14);
        let gid = kit["group"].as_str().unwrap();
        assert_eq!(e.doc["groups"][gid]["container_id"], id);
        let saved = e.request(json!({"op":"export_acp"})).unwrap();
        let mut restored = Engine::default();
        restored
            .request(json!({"op":"load","document":saved}))
            .unwrap();
        assert_eq!(restored.doc["groups"][gid], e.doc["groups"][gid]);
        e.request(json!({"op":"undo"})).unwrap();
        assert_eq!(e.doc, before);
        e.request(json!({"op":"redo"})).unwrap();
        e.request(json!({"op":"ungroup","id":gid})).unwrap();
        for mid in kit["created"].as_array().unwrap() {
            assert_eq!(e.doc["assets"][mid.as_str().unwrap()]["container_id"], id);
        }
        e.request(json!({"op":"delete","ids":[id]})).unwrap();
        for mid in kit["created"].as_array().unwrap() {
            assert!(e.doc["assets"][mid.as_str().unwrap()]["container_id"].is_null());
        }
        // A hole wholly inside a candidate footprint must reject it, even though all corners fit.
        e.doc = before;
        let hole = e
            .request(json!({"op":"add","kind":"APRON","points":[[10,10],[14,10],[14,14],[10,14]]}))
            .unwrap()["id"]
            .clone();
        e.request(json!({"op":"boolean","operation":"DIFFERENCE","ids":[id,hole]}))
            .unwrap();
        let kit = e
            .request(json!({"op":"apron_kit","id":id,"anchor":[12,12]}))
            .unwrap();
        assert!(kit["skipped"]
            .as_array()
            .unwrap()
            .contains(&json!("VEHICLE_BELT")));
        assert_eq!(
            kit["created"].as_array().unwrap().len() + kit["skipped"].as_array().unwrap().len(),
            14
        );
    }
}
