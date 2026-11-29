// SPDX-License-Identifier: GPL-3.0-only
import SwiftUI

struct StandStopsView: View {
  @ObservedObject var model: AirportModel
  @Environment(\.dismiss) var dismiss
  @State var rows: [JSON] = []
  func text(_ index: Int, _ key: String, _ fallback: String = "") -> Binding<String> {
    Binding(get: { rows[index][key] as? String ?? fallback }, set: { rows[index][key] = $0 })
  }
  func number(_ index: Int, _ key: String, _ fallback: Double = 0) -> Binding<Double> {
    Binding(
      get: { (rows[index][key] as? NSNumber)?.doubleValue ?? fallback },
      set: { rows[index][key] = $0 })
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      Text(L("机型停止线")).font(.title2).bold()
      Text(L("为不同机型添加停止位置，可设置偏移、角度和停止线形状。")).foregroundStyle(.secondary)
      ScrollView {
        VStack(spacing: 12) {
          ForEach(rows.indices, id: \.self) { i in
            GroupBox {
              VStack(alignment: .leading, spacing: 10) {
                HStack {
                  TextField(L("名称"), text: text(i, "name"))
                  TextField(L("适用机型"), text: text(i, "aircraft", "A320"))
                  Button(role: .destructive) {
                    rows.remove(at: i)
                  } label: {
                    Image(systemName: "minus.circle")
                  }
                }
                HStack {
                  TextField(L("纵向偏移 / m"), value: number(i, "offset"), format: .number)
                  TextField(L("横向偏移 / m"), value: number(i, "lateral"), format: .number)
                }
                HStack {
                  TextField(L("角度 / °"), value: number(i, "rotation"), format: .number)
                  TextField(L("长度 / m"), value: number(i, "length", 2), format: .number)
                  TextField(L("线宽 / m"), value: number(i, "width", 0.15), format: .number)
                }
                Picker(L("形状"), selection: text(i, "shape", "T")) {
                  Text("T").tag("T")
                  Text(L("十字")).tag("CROSS")
                  Text(L("横线")).tag("BAR")
                  Text(L("无引导")).tag("UNGUIDED")
                }.pickerStyle(.segmented)
                Toggle(
                  L("显示"),
                  isOn: Binding(
                    get: { rows[i]["visible"] as? Bool ?? true }, set: { rows[i]["visible"] = $0 }))
              }.padding(6)
            }
          }
        }
      }
      HStack {
        Button(L("添加停止线")) {
          rows.append([
            "id": UUID().uuidString, "name": "\(rows.count+1)", "aircraft": "B737",
            "offset": Double(rows.count) * -3, "lateral": 0.0, "rotation": 0.0, "length": 2.0,
            "width": 0.15, "shape": "T", "visible": true,
          ])
        }
        Spacer()
        Button(L("取消")) { dismiss() }
        Button(L("应用")) {
          model.update(["stops": rows])
          dismiss()
        }.buttonStyle(.borderedProminent)
      }
    }.padding(24).frame(width: 720, height: 540).onAppear {
      let props = model.selected?["props"] as? JSON ?? [:]
      rows =
        props["stops"] as? [JSON] ?? [
          [
            "id": "default", "name": "1", "aircraft": "A320", "offset": 0.0, "length": 2.0,
            "width": 0.15, "shape": "T", "visible": true,
          ]
        ]
    }
  }
}
