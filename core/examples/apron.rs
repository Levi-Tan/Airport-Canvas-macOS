// SPDX-License-Identifier: GPL-3.0-only
//! Small editable apron detail sheet and a focused hatch-clearance check.
use airport_canvas_core::Engine;
use serde_json::json;
fn main() {
    let mut e = Engine::default();
    e.request(json!({"op":"add","kind":"APRON","name":"Apron detail pavement","points":[[-10.,-12.],[85.,-12.],[85.,62.],[-10.,62.]],"props":{"fill":"#48515a","shoulder":0.}})).unwrap();
    for (i, kind) in [
        "VEHICLE_BELT",
        "VEHICLE_TRACTOR",
        "VEHICLE_BUS",
        "VEHICLE_PLATFORM",
        "VEHICLE_SERVICE",
    ]
    .iter()
    .enumerate()
    {
        let y = i as f64 * 11.;
        e.request(json!({"op":"add","kind":"MARKING","name":kind,"points":[[5.,y],[15.,y]],"props":{"mark_type":kind}})).unwrap();
        e.request(json!({"op":"add","kind":"SIGN","name":kind,"points":[[22.,y]],"props":{"text":kind,"height":0.7}})).unwrap();
    }
    let mut bridge_id = String::new();
    for (i, kind) in ["BRIDGE_COMPOSITE", "TRANSFER", "TEMP_WAIT"]
        .iter()
        .enumerate()
    {
        let y = i as f64 * 20.;
        let a=e.request(json!({"op":"add","kind":"MARKING","name":kind,"points":[[40.,y],[70.,y],[70.,y+12.],[40.,y+12.]],"props":{"mark_type":kind,"home_diameter":6.,"home_dx":2.,"home_dy":1.}})).unwrap();
        if i == 0 {
            bridge_id = a["id"].as_str().unwrap().into();
        }
        e.request(json!({"op":"add","kind":"SIGN","name":kind,"points":[[55.,y-3.]],"props":{"text":kind,"height":0.7}})).unwrap();
    }
    let scene = e.request(json!({"op":"render","mode":"edit"})).unwrap();
    let mut strips = 0;
    for item in scene["items"].as_array().unwrap() {
        if item["id"] != bridge_id
            || item["type"] != "path"
            || item["points"].as_array().unwrap().len() != 2
        {
            continue;
        }
        let a = &item["points"][0];
        let b = &item["points"][1];
        let (x, y) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap());
        let (dx, dy) = (b[0].as_f64().unwrap() - x, b[1].as_f64().unwrap() - y);
        let t = (((57. - x) * dx + (7. - y) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        let distance = ((x + t * dx - 57.).powi(2) + (y + t * dy - 7.).powi(2)).sqrt();
        assert!(
            distance >= 3.0625 - 1e-8,
            "Hatch enters the home circle: {distance}"
        );
        strips += 1;
    }
    assert!(strips > 10, "Bridge hatching missing");
    let saved = e.request(json!({"op":"export_acp"})).unwrap();
    std::fs::write(
        "Examples/Apron-Markings.ACP",
        serde_json::to_string_pretty(&saved).unwrap(),
    )
    .unwrap();
    println!("PASS: 5 vehicle presets and 3 apron area variants; {strips} bridge hatch fragments clear the home circle");
}
