// SPDX-License-Identifier: GPL-3.0-only
use airport_canvas_core::Engine;
use serde_json::json;
fn main() {
    let mut e = Engine::default();
    e.request(json!({"op":"add","kind":"APRON","points":[[-80,-90],[350,-90],[350,170],[-80,170]],"props":{"shoulder":0}})).unwrap();
    let taxi = e.request(json!({"op":"add","kind":"TAXIWAY","name":"Exit taxiway","points":[[-70,125],[340,125]],"props":{"width":23,"shoulder":0}})).unwrap()["id"].as_str().unwrap().to_owned();
    for (i, direction) in ["BOTH", "LEFT", "RIGHT", "DRAWN"].iter().enumerate() {
        let x = i as f64 * 85.;
        let id=e.request(json!({"op":"add","kind":"REMOTE_STAND","name":format!("R{}",i+1),"points":[[x,-75.],[x,0.]],"props":{"lead_type":"B","lead_direction":"BOTH","stand_support":false,"has_bridge":false,"exit_direction":direction,"exit_fork_offset":[20.,0.],"exit_vertices69":if *direction=="DRAWN" {json!([[30.,-10.],[70.,15.],[125.,0.]])}else{json!([])}}})).unwrap()["id"].as_str().unwrap().to_owned();
        e.request(json!({"op":"bind","id":id,"parent":taxi,"exit":true,"station":x+70.}))
            .unwrap();
    }
    let acp = e.request(json!({"op":"export_acp"})).unwrap();
    std::fs::write(
        "Examples/Remote-Exits.ACP",
        serde_json::to_string_pretty(&acp).unwrap(),
    )
    .unwrap();
}
