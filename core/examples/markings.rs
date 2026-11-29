// SPDX-License-Identifier: GPL-3.0-only
//! Editable marking gallery and focused catalog geometry check.
use airport_canvas_core::Engine;
use serde_json::json;
fn main() {
    let mut e = Engine::default();
    e.request(json!({"op":"add","kind":"APRON","name":"Gallery pavement","points":[[-60.,-60.],[1000.,-60.],[1000.,1300.],[-60.,1300.]],"props":{"fill":"#48515a","shoulder":0.}})).unwrap();
    let catalog = e.request(json!({"op":"marking_catalog"})).unwrap();
    for (i, spec) in catalog.as_array().unwrap().iter().enumerate() {
        let x = (i % 7) as f64 * 140.;
        let y = (i / 7) as f64 * 130.;
        let id = spec["id"].as_str().unwrap();
        let points = match spec["mode"].as_str().unwrap() {
            "AREA" => json!([[x, y], [x + 45., y], [x + 45., y + 30.], [x, y + 30.]]),
            "PATH" => json!([[x, y], [x + 30., y], [x + 55., y + 15.]]),
            _ => json!([[x, y], [x + 10., y]]),
        };
        e.request(
            json!({"op":"add","kind":"MARKING","name":id,"points":points,"props":{"mark_type":id}}),
        )
        .unwrap();
        e.request(json!({"op":"add","kind":"SIGN","name":id,"points":[[x+20.,y-35.]],"props":{"text":id,"height":3.}})).unwrap();
    }
    let scene = e.request(json!({"op":"render","mode":"edit"})).unwrap();
    let doc = e.request(json!({"op":"document"})).unwrap();
    let items = scene["items"].as_array().unwrap();
    for (id, a) in doc["assets"].as_object().unwrap() {
        if a["kind"] != "MARKING" {
            continue;
        }
        assert!(
            items.iter().any(|p| p["id"] == *id),
            "No geometry for {}",
            a["name"]
        );
    }
    assert_eq!(catalog.as_array().unwrap().len(), 70);
    let assets = doc["assets"].as_object().unwrap();
    let geometry = |kind: &str| {
        let id = assets
            .iter()
            .find(|(_, a)| a["props"]["mark_type"] == kind)
            .unwrap()
            .0;
        items.iter().filter(|p| p["id"] == *id).collect::<Vec<_>>()
    };
    assert!(geometry("HYDRANT")
        .iter()
        .any(|p| p["rings"].as_array().map_or(false, |r| r.len() == 2)));
    assert!(geometry("JET_BLAST")
        .iter()
        .any(|p| p["type"] == "polygon" && p["points"].as_array().unwrap().len() == 3));
    assert!(geometry("UNGUIDED_STOP")
        .iter()
        .any(|p| p["text"] == "STOP"));
    assert!(geometry("MAX_SPAN").iter().any(|p| p["text"] == "36 m"));
    for kind in ["LEAD_IN_A", "LEAD_IN_B", "LEAD_IN_C", "LEAD_IN_D"] {
        assert!(geometry(kind).iter().any(|p| p["text"] == "101"));
        assert!(geometry(kind).iter().any(|p| p["type"] == "polygon"));
    }
    let saved = e.request(json!({"op":"export_acp"})).unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or("Examples/Marking-Catalog.ACP".into());
    std::fs::write(&path, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
    println!(
        "PASS: {} catalog entries generated and saved to {}",
        catalog.as_array().unwrap().len(),
        path
    );
}
