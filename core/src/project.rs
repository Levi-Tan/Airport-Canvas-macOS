// SPDX-License-Identifier: GPL-3.0-only
//! ACP wire format compatibility. Mac-only annotations live in metadata so
//! Windows can open the project without encountering unknown asset kinds.
use super::*;
pub(super) fn restore(mut doc: Value) -> Value {
    if let Some(objects) = doc["meta"]
        .as_object_mut()
        .and_then(|m| m.remove("macos_objects"))
    {
        if let Some(objects) = objects.as_object() {
            for (id, a) in objects {
                doc["assets"][id] = a.clone();
            }
        }
    }
    if let Some(assets) = doc["assets"].as_object_mut() {
        for a in assets.values_mut() {
            if let Some(kind) = a["props"]["macos_kind"].as_str() {
                let kind = kind.to_string();
                a["kind"] = json!(kind);
                a["props"].as_object_mut().unwrap().remove("macos_kind");
            }
        }
    }
    doc
}
pub(super) fn export(doc: &Value) -> Value {
    let mut result = doc.clone();
    let defaults = empty();
    for section in ["meta", "scenario"] {
        if !result[section].is_object() {
            result[section] = json!({});
        }
        for (k, v) in defaults[section].as_object().unwrap() {
            result[section]
                .as_object_mut()
                .unwrap()
                .entry(k.clone())
                .or_insert(v.clone());
        }
    }
    let mut extensions = serde_json::Map::new();
    let assets = result["assets"].as_object_mut().unwrap();
    assets.retain(|id, a| {
        let original = strv(a, "kind", "").to_string();
        let base = match original.as_str() {
            "TERMINAL" | "BUILDING" | "HANGAR19" => "EQUIPMENT",
            "REMOTE_STAND" | "AUX_STAND19" => "STAND",
            "DEICE10" => "APRON",
            s => s,
        };
        if !matches!(
            base,
            "RUNWAY"
                | "TAXIWAY"
                | "APRON_TAXIWAY"
                | "STAND_TAXILANE"
                | "STAND"
                | "ROAD"
                | "APRON"
                | "PROTECTION"
                | "EQUIPMENT"
                | "CLOSED_AREA"
                | "MARKING"
        ) {
            extensions.insert(id.clone(), a.clone());
            return false;
        }
        if base != original {
            a["kind"] = json!(base);
            a["props"]["macos_kind"] = json!(original);
            if base == "EQUIPMENT" {
                a["props"]["building_role19"] = json!(if original == "TERMINAL" {
                    "TERMINAL"
                } else {
                    "OTHER"
                });
            }
        }
        if base != "RUNWAY" && a["props"]["macos_curve_edited"] == true {
            a["points"] = json!(path_points(a));
        }
        if let Some(props) = a["props"].as_object_mut() {
            for (k, v) in [
                ("width", json!(23.)),
                ("shoulder", json!(0.)),
                ("flow", json!("BOTH")),
                ("closed", json!(false)),
            ] {
                props.entry(k).or_insert(v);
            }
            if base == "RUNWAY" {
                props.entry("level_a").or_insert(json!("1"));
                props.entry("level_b").or_insert(json!("1"));
            }
            if base == "STAND" {
                props.entry("guidance").or_insert(json!("GUIDED"));
                props.entry("stop_reference").or_insert(json!("NOSEWHEEL"));
            }
            if let Some(typ) = props.get("mark_type").and_then(Value::as_str) {
                let canonical = match typ {
                    "HOLDING" => "HOLD_A",
                    "CENTER" => "TWY_CENTER",
                    "ENHANCED_CENTER" => "TWY_ENHANCED",
                    "NO ENTRY" => "NO_ENTRY",
                    s => s,
                }
                .to_string();
                props.insert("mark_type".into(), json!(canonical));
            }
            if base == "MARKING" {
                if let Some(h) = props
                    .get("height")
                    .cloned()
                    .filter(|_| !props.contains_key("text_height"))
                {
                    props.insert("text_height".into(), h);
                }
            }
        }
        true
    });
    if !extensions.is_empty() {
        result["meta"]["macos_objects"] = json!(extensions);
    }
    result["bitmap_layers"] = bitmap_records(doc);
    result
}
pub(super) fn bitmap_records(doc: &Value) -> Value {
    if doc["bitmap_layers"].is_object() {
        return doc["bitmap_layers"].clone();
    }
    let mut result = serde_json::Map::new();
    if let Some(rows) = doc["bitmap_layers"].as_array() {
        for (i, row) in rows.iter().enumerate() {
            let id = strv(row, "id", "bitmap").to_string() + &format!("-{}", i);
            let width = num(row, "width", 1000.);
            let height = num(row, "height", 1000.);
            result.insert(id,json!({"name":strv(row,"name","Background"),"png":strv(row,"data",""),"width":(width*1000.).round() as i64,"height":(height*1000.).round() as i64,"scale":0.001,"x":num(row,"x",0.)+width/2.,"y":num(row,"y",0.)+height/2.,"rotation":num(row,"rotation",0.),"opacity":num(row,"opacity",0.5),"locked":false}));
        }
    }
    json!(result)
}
pub(super) fn bitmaps(doc: &Value) -> Value {
    if doc["bitmap_layers"].is_array() {
        return doc["bitmap_layers"].clone();
    }
    let mut rows = vec![];
    if let Some(records) = doc["bitmap_layers"].as_object() {
        for (id, row) in records {
            let w = num(row, "width", 1000.) * num(row, "scale", 1.);
            let h = num(row, "height", 1000.) * num(row, "scale", 1.);
            rows.push(json!({"id":id,"name":row["name"],"data":row["png"],"width":w,"height":h,"x":num(row,"x",0.)-w/2.,"y":num(row,"y",0.)-h/2.,"rotation":num(row,"rotation",0.),"opacity":num(row,"opacity",1.),"hidden":row["hidden"]}));
        }
    }
    json!(rows)
}
