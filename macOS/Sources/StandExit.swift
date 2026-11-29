// SPDX-License-Identifier: GPL-3.0-only
import SwiftUI

struct StandExitView: View {
  @ObservedObject var model: AirportModel
  @Environment(\.dismiss) var dismiss
  @State var direction = "BOTH"
  @State var station = 0.0
  @State var customFork = false
  @State var fork: [Double] = [25, 0]
  @State var vertices: [[Double]] = []
  func coordinate(_ index: Int, _ axis: Int) -> Binding<Double> {
    Binding(get: { vertices[index][axis] }, set: { vertices[index][axis] = $0 })
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Text(L("引出线设置")).font(.title2).bold()
      Text(L("偏移以停止点为原点，纵向沿机位前进方向，横向向左。绑定时末节点随滑行道联动。")).foregroundStyle(.secondary)
      TextField(L("出口桩号 / m"), value: $station, format: .number)
      Picker(L("引出方向"), selection: $direction) {
        Text(L("两侧")).tag("BOTH")
        Text(L("左侧")).tag("LEFT")
        Text(L("右侧")).tag("RIGHT")
      }.pickerStyle(.segmented)
      Toggle(L("自定义分叉偏移"), isOn: $customFork)
      HStack {
        TextField(L("纵向偏移 / m"), value: $fork[0], format: .number)
        TextField(L("横向偏移 / m"), value: $fork[1], format: .number)
      }.disabled(!customFork)
      Text(L("自绘节点（存在节点时替代自动分支）"))
      ScrollView {
        ForEach(vertices.indices, id: \.self) { i in
          HStack {
            Text("\(i+1)")
            TextField(L("纵向偏移 / m"), value: coordinate(i, 0), format: .number)
            TextField(L("横向偏移 / m"), value: coordinate(i, 1), format: .number)
            Button { vertices.remove(at: i) } label: { Image(systemName: "minus.circle") }
          }
        }
      }
      HStack {
        Button(L("添加节点")) { vertices.append([Double(vertices.count+1)*15, 0]) }
        Button(L("自动分支")) { vertices = [] }
        Spacer()
        Button(L("取消")) { dismiss() }
        Button(L("应用")) {
          var props = model.selected?["props"] as? JSON ?? [:]
          props["exit_direction"] = direction
          props["exit_station"] = station
          props["exit_vertices69"] = vertices
          if customFork { props["exit_fork_offset"] = fork } else { props.removeValue(forKey: "exit_fork_offset") }
          if var asset = model.selected, let id = asset["id"] as? String {
            asset["props"] = props
            model.edit(["op": "replace_asset", "id": id, "asset": asset])
          }
          dismiss()
        }.buttonStyle(.borderedProminent)
      }
    }.padding(24).frame(width: 680, height: 460).onAppear {
      let props = model.selected?["props"] as? JSON ?? [:]
      direction = props["exit_direction"] as? String ?? "BOTH"
      station = (props["exit_station"] as? NSNumber)?.doubleValue ?? 0
      if let value = props["exit_fork_offset"] as? [Double], value.count == 2 { fork = value; customFork = true }
      vertices = (props["exit_vertices69"] as? [[Double]] ?? []).filter { $0.count == 2 }
    }
  }
}
