// SPDX-License-Identifier: GPL-3.0-only
//! Regenerate the editable native-feature showcase: cargo run --example showcase -- output.ACP
use airport_canvas_core::Engine;
use serde_json::{json, Value};
fn asset(id: &str, kind: &str, p: Value, props: Value) -> Value {
    let mut defaults = json!({"width":23.,"shoulder":7.5,"flow":"BOTH","closed":false,"corner_radius":0.,"center_visible":true,"edges_visible":true,"auto_markings":true});
    for (k, v) in props.as_object().unwrap() {
        defaults[k] = v.clone();
    }
    json!({"id":id,"kind":kind,"name":id,"points":p,"props":defaults})
}
fn main() {
    let mut engine = Engine::default();
    let mut assets = json!({
    "Runway":asset("Runway","RUNWAY",json!([[-400.,-850.],[-400.,1250.]]),json!({"width":45.,"auto_number":true,"stopway_a":60.,"stopway_b":60.})),
    "A":asset("A","TAXIWAY",json!([[-150.,-850.],[-150.,1250.]]),json!({})),
    "B":asset("B","TAXIWAY",json!([[-150.,500.],[700.,500.]]),json!({})),
    "Apron":asset("Apron","APRON",json!([[-90.,300.],[740.,300.],[740.,720.],[-90.,720.]]),json!({"shoulder":0.,"fill":"#bbc2bd"})),
    "Courtyard":asset("Courtyard","APRON",json!([[580.,340.],[660.,340.],[660.,430.],[580.,430.]]),json!({"shoulder":0.})),
    "Terminal":asset("Terminal","TERMINAL",json!([[20.,680.],[690.,680.],[690.,750.],[20.,750.]]),json!({"shoulder":0.,"fill":"#9db8cb"}))
    });
    for (i, lead) in ["A", "B", "C", "D"].iter().enumerate() {
        let id = format!("Stand-{}", lead);
        let x = 100. + i as f64 * 150.;
        assets[&id] = asset(
            &id,
            "STAND",
            json!([[x, 500.], [x, 625.]]),
            json!({"width":36.,"shoulder":0.,"stand_number":format!("10{}",i+1),"lead_type":lead,"lead_radius":30.,"lead_direction":"BOTH","number_height":4.,"aircraft_length":40.,"aircraft_span":36.,"safety_clearance":4.5,"show_safety":true,"has_bridge":true,"entry_attached":true,"entry_asset":"B","entry_station":x+150.,"stops":[{"id":"a","name":"1","aircraft":"A320","offset":0.,"length":3.,"width":0.15,"shape":"T","visible":true},{"id":"b","name":"2","aircraft":"B737","offset":-5.,"length":3.,"width":0.15,"shape":"BAR","visible":true}]}),
        );
    }
    let mut doc = engine.request(json!({"op":"document"})).unwrap();
    doc["assets"] = assets;
    doc["meta"]["name"] = json!("Native geometry showcase");
    doc["meta"]["design_date"] = json!("2026-11-29");
    doc["scenario"]["date"] = json!("2026-11-29");
    engine.request(json!({"op":"load","document":doc})).unwrap();
    engine
        .request(json!({"op":"boolean","ids":["Apron","Courtyard"],"operation":"DIFFERENCE"}))
        .unwrap();
    for (y, offset) in [(-600., 100.), (1000., -100.)] {
        engine.request(json!({"op":"connect","from":"Runway","to":"A","from_point":[-400.,y],"to_point":[-150.,y+offset]})).unwrap();
    }
    engine.request(json!({"op":"generate_signs"})).unwrap();
    let doc = engine.request(json!({"op":"export_acp"})).unwrap();
    let path = std::env::args()
        .nth(1)
        .unwrap_or("Examples/Native-Showcase.ACP".into());
    std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    println!("Wrote {}", path);
}
