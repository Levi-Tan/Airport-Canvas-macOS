// SPDX-License-Identifier: GPL-3.0-only
import SwiftUI

struct MarkingPicker: View {
  let catalog: [JSON]
  @Binding var selection: String
  var body: some View {
    Picker(L("标识目录"), selection: $selection) {
      if !catalog.contains(where: { $0["id"] as? String == selection }) {
        Text(selection).tag(selection)
      }
      ForEach(catalog, id: \.catalogID) { spec in
        Text("\(L(spec["name"] as? String ?? "")) · \(spec.catalogID)").tag(spec.catalogID)
      }
    }
  }
}
extension Dictionary where Key == String, Value == Any {
  var catalogID: String { self["id"] as? String ?? "" }
}
struct MarkingProperties: View {
  @ObservedObject var model: AirportModel
  let props: JSON
  var spec: JSON { model.markingCatalog.first { $0.catalogID == props["mark_type"] as? String } ?? [:] }
  var defaults: JSON { spec["defaults"] as? JSON ?? [:] }
  static let labels = [
    "width": "宽度 / m", "line_width": "线宽 / m", "spacing": "间距 / m",
    "text_height": "字高 / m", "dash": "虚线长度 / m", "gap": "虚线间隔 / m",
    "background": "绘制底色", "red_background": "红色底色", "category": "ILS 类别",
    "crossing_depth14": "步道纵深 / m", "stripe_width14": "条纹宽度 / m",
    "crossing_skew13": "步道斜角 / °", "surface_length": "铺筑面长度 / m",
    "surface_color": "铺筑面底色", "lda": "可用着陆距离 / m", "bars": "接地带条数",
    "aim_width": "瞄准点宽 / m", "aim_gap": "瞄准点净距 / m", "aim_length": "瞄准点长 / m",
    "hatch_angle": "填线角度 / °", "hatch_phase": "填线偏移 / m",
    "maxspan": "允许最大翼展 / m", "icao_arrow": "ICAO 引入箭头",
    "lead_direction": "引入方向", "stop_board_length14": "停止板线长 / m",
    "stop_board_offset": "停止板偏移 / m", "arrow_length": "箭头长度 / m",
    "bay_length": "车位长度 / m", "direction_arrow": "停车方向箭头",
    "show_home": "显示回位圆", "home_diameter": "回位圆外径 / m",
    "home_dx": "回位点横移 / m", "home_dy": "回位点纵移 / m",
    "home_white19": "回位圆白色底色", "row_spacing": "内部行距 / m"
  ]
  func fallback(_ key: String) -> Double {
    if key == "text_height" { return number(props["height"], number(defaults[key], 4)) }
    if key == "aim_width" { return number(props["lda"], 2400) < 800 ? 4 : 6 }
    if key == "aim_gap" { let lda = number(props["lda"], 2400); return lda < 800 ? 6 : lda < 1200 ? 9 : 18 }
    if key == "aim_length" { return number(props["lda"], 2400) < 1200 ? 30 : 45 }
    return number(defaults[key], key == "hatch_angle" ? 45 : 0)
  }
  var body: some View {
    MarkingPicker(catalog: model.markingCatalog, selection: Binding(
      get: { props["mark_type"] as? String ?? "HOLD_A" },
      set: { value in
        var update = model.markingCatalog.first { $0.catalogID == value }?["defaults"] as? JSON ?? [:]
        update["mark_type"] = value
        model.update(update)
      }))
    ForEach((spec["fields"] as? [String] ?? []).filter { $0 != "text" }, id: \.self) { key in
      let label = L(Self.labels[key] ?? key)
      if key == "lead_direction" {
        Picker(label, selection: Binding(get: { props[key] as? String ?? "BOTH" }, set: { model.update([key: $0]) })) {
          Text(L("双侧")).tag("BOTH")
          Text(L("左侧")).tag("LEFT")
          Text(L("右侧")).tag("RIGHT")
        }
      } else if ["background", "red_background", "icao_arrow", "direction_arrow", "show_home", "home_white19"].contains(key) {
        Toggle(label, isOn: Binding(get: { props[key] as? Bool ?? defaults[key] as? Bool ?? true }, set: { model.update([key: $0]) }))
      } else if ["surface_color", "category"].contains(key) {
        TextField(label, text: Binding(get: { props[key] as? String ?? defaults[key] as? String ?? "" }, set: { model.update([key: $0]) }))
      } else {
        TextField(label, value: Binding<Double>(get: { number(props[key], fallback(key)) }, set: { model.update([key: $0]) }), format: .number)
      }
    }
    Text("\(spec["clause"] as? String ?? "") · \(props["mark_type"] as? String ?? "")")
      .font(.caption).foregroundStyle(.secondary)
  }
}
