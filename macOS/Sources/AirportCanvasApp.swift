import AppKit

// SPDX-License-Identifier: GPL-3.0-only

import SwiftUI

@main struct AirportCanvasApp: App {
  @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
  @StateObject private var model = AirportModel()
  @AppStorage("appearance") var appearance = "system"
  @AppStorage("language") var language = "zh-Hans"
  var body: some Scene {
    WindowGroup {
      EditorView(model: model)
        .tint(.blue)
        .environment(\.locale, Locale(identifier: language))
        .frame(minWidth: 1050, minHeight: 700)
        .preferredColorScheme(appearance == "dark" ? .dark : appearance == "light" ? .light : nil)
        .onAppear {
          delegate.model = model
          NSApp.setActivationPolicy(.regular)
          NSApp.activate(ignoringOtherApps: true)
          if let path = ProcessInfo.processInfo.arguments.dropFirst().first(where: {
            $0.lowercased().hasSuffix(".acp")
          }) {
            model.load(URL(fileURLWithPath: path))
          }
          if let path = ProcessInfo.processInfo.environment["AIRPORT_CANVAS_VERIFY"] {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
              model.verifyOutputs(URL(fileURLWithPath: path))
            }
          }
        }
        .onOpenURL { model.load($0) }
        .alert(
          "Airport Canvas",
          isPresented: Binding(get: { model.error != nil }, set: { if !$0 { model.error = nil } })
        ) {
          Button(L("好"), role: .cancel) { model.error = nil }
        } message: {
          Text(model.error ?? "")
        }
        .sheet(isPresented: $model.showLayout) { ChartLayoutView(model: model) }
        .sheet(isPresented: $model.showReview) { ReviewView(model: model) }
    }.defaultSize(width: 1420, height: 900).commands { EditorCommands(model: model) }
    Settings { PreferencesView(model: model).environment(\.locale, Locale(identifier: language)) }
  }
}
final class AppDelegate: NSObject, NSApplicationDelegate {
  weak var model: AirportModel?
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    guard let model, model.dirty else { return .terminateNow }
    var should = false
    model.confirmDiscard { should = true }
    return should ? .terminateNow : .terminateCancel
  }
  func application(_ application: NSApplication, open urls: [URL]) {
    if let u = urls.first { model?.load(u) }
  }
  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}
struct EditorCommands: Commands {
  @ObservedObject var model: AirportModel
  var body: some Commands {
    CommandGroup(replacing: .newItem) {
      Button(L("新建工程")) { model.newDocument() }.keyboardShortcut("n")
      Button(L("打开工程…")) { model.open() }.keyboardShortcut("o")
      Button(L("打开 ZSQD 示例")) { model.example() }
      Button(L("机位与连接示例")) { model.example("Native-Showcase.ACP") }
      Button(L("标识目录示例")) { model.example("Marking-Catalog.ACP") }
      Button(L("机坪配套组合示例")) { model.example("Apron-Kit.ACP") }
      Button(L("远机位引出线示例")) { model.example("Remote-Exits.ACP") }
      Button(L("机坪标识示例")) { model.example("Apron-Markings.ACP") }
      Divider()
      Button(L("保存")) { model.save() }.keyboardShortcut("s")
      Button(L("另存为…")) { model.save(asNew: true) }.keyboardShortcut(
        "s", modifiers: [.command, .shift])
    }
    CommandGroup(after: .saveItem) {
      Menu("导出") {
        Button(L("PNG 图片…")) { model.export("png") }
        Button(L("SVG 矢量图…")) { model.export("svg") }
        Button(L("PDF 矢量图…")) { model.export("pdf") }
          Button(L("分层 PSD…")) { model.export("psd") }
          Button(L("分层 PPTX…")) { model.export("pptx") }
          Button(L("多模式 ZIP…")) { model.export("zip") }
          Toggle(L("透明背景"), isOn: $model.exportTransparent)
        Button(L("灯光动画 GIF…")) {
          let old = model.mode
          model.mode = .lighting
          model.export("gif")
          model.mode = old
        }
      }
      Button(L("导入底图并校准…")) { model.importBitmap() }
    }
    CommandGroup(replacing: .undoRedo) {
      Button(L("撤销")) { model.undo() }.keyboardShortcut("z")
      Button(L("重做")) { model.redo() }.keyboardShortcut("z", modifiers: [.command, .shift])
    }
    CommandGroup(replacing: .pasteboard) {
      Button(L("剪切")) {
        model.copy()
        model.deleteSelection()
      }.keyboardShortcut("x")
      Button(L("复制")) { model.copy() }.keyboardShortcut("c")
      Button(L("粘贴")) { model.paste() }.keyboardShortcut("v")
      Button(L("创建副本")) { model.duplicate() }.keyboardShortcut("d")
      Button(L("全选")) { model.selection = Set(model.assets.keys) }.keyboardShortcut("a")
      Button(L("删除选中对象")) { model.deleteSelection() }.keyboardShortcut(.delete, modifiers: [])
    }
    CommandMenu(L("显示")) {
      ForEach(ViewMode.allCases) { mode in Button(L(mode.title)) { model.mode = mode } }
      Divider()
      Button(L("适合窗口")) { model.fitToken += 1 }.keyboardShortcut("0")
      Button(L("放大")) { model.zoomAction += 1 }.keyboardShortcut("+")
      Button(L("缩小")) { model.zoomAction -= 1 }.keyboardShortcut("-")
      Toggle(L("网格"), isOn: $model.grid)
      Toggle(L("吸附"), isOn: $model.snap)
      Toggle(L("灯光动画"), isOn: $model.animate)
    }
    CommandMenu(L("机场")) {
      Button(L("添加机坪配套候选标记组")) { model.createApronKit() }
        .disabled(model.selected?["kind"] as? String != "APRON")
      Button(L("组合所选对象")) { model.createGroup() }.disabled(model.selection.isEmpty)
      Button(L("选择组合成员")) { model.selectGroup() }.disabled(model.selectedGroup == nil)
      Button(L("解散所选组合")) { model.ungroup() }.disabled(model.selectedGroup == nil)
      Divider()
      Menu(L("道面布尔运算")) {
        Button(L("合并选中区域")) { model.boolean("UNION") }
        Button(L("求交集")) { model.boolean("INTERSECTION") }
        Button(L("从主对象减去其他区域")) { model.boolean("DIFFERENCE") }
      }.disabled(model.selection.count < 2)
      Button(L("绑定来源…")) { model.beginBinding() }.disabled(model.selection.isEmpty)
      Button(L("解除绑定")) {
        if let id = model.selected?["id"] as? String { model.edit(["op": "unbind", "id": id]) }
      }
      Divider()
      Button(L("生成方向标记牌")) {
        model.edit(["op": "generate_signs"])
        model.mode = .signs
      }
      Button(L("分割选中路线")) {
        if let id = model.selection.first { model.edit(["op": "split", "id": id]) }
      }
      Divider()
      Button(L("航图排版…")) {
        model.mode = .chart
        model.showLayout = true
      }
      Button(L("工程审阅…")) {
        model.review = model.request(["op": "review"]) as? [JSON] ?? []
        model.showReview = true
      }
      Divider()
      Button(L("旋转 90°")) { model.transformSelection(rotation: 90) }
      Button(L("放大对象 10%")) { model.transformSelection(scale: 1.1) }
      Button(L("缩小对象 10%")) { model.transformSelection(scale: 1 / 1.1) }
      Button(L("移除所有底图")) { model.edit(["op": "remove_bitmaps"]) }
    }
    CommandGroup(replacing: .help) {
      Link(L("原项目与使用手册"), destination: URL(string: "https://github.com/RXLX-CHINA/Airport-Canvas")!)
      Button(L("快捷操作")) {
        let a = NSAlert()
        a.messageText = "画布快捷操作"
        a.informativeText =
          "V 选择 · N 节点 · R 跑道 · T 滑行道\n点击放置节点，Return / 双击完成，Esc 取消\nShift 限制为 45°方向，Shift 点击多选\n滚轮缩放，触控板双指平移，捏合缩放\n空格 / Option 拖动平移，F 适合窗口\nF5 标识 · F6 网络 · F7 灯光 · F8 航图\n⌘Z 撤销 · ⇧⌘Z 重做 · ⌘D 副本\n⌘S 保存 · ⌘O 打开"
        a.runModal()
      }
    }
  }
}
struct EditorView: View {
  @ObservedObject var model: AirportModel
  @State var tab = 0
  var body: some View {
    NavigationSplitView {
      VStack(spacing: 0) {
        Picker(L("侧栏"), selection: $tab) {
          Text(L("工具")).tag(0)
          Text(L("对象")).tag(1)
          Text(L("图层")).tag(2)
        }.pickerStyle(.segmented).padding(12)
        if tab == 0 {
          List(
            selection: Binding<String?>(get: { model.tool }, set: { model.tool = $0 ?? "select" })
          ) {
            ForEach(["编辑", "道面", "设施", "引导", "灯光", "航图"], id: \.self) { group in
              Section(L(group)) {
                ForEach(Tool.all.filter { $0.group == group }) { tool in
                  Label(L(tool.title), systemImage: tool.symbol).tag(tool.id).padding(.vertical, 3)
                }
              }
            }
          }.listStyle(.sidebar)
          if model.tool == "MARKING" {
            VStack(alignment: .leading, spacing: 8) {
              MarkingPicker(catalog: model.markingCatalog, selection: $model.markingType)
              Text(L(model.markingSpec["mode"] as? String == "AREA" ? "绘制区域，按 Return 完成" : "首点定位，第二点设置方向；按 Return 完成"))
                .font(.caption).foregroundStyle(.secondary)
            }.padding(12)
          }
        } else if tab == 1 {
          TextField(L("搜索对象"), text: $model.search).textFieldStyle(.roundedBorder).padding(
            .horizontal, 12
          ).padding(.bottom, 8)
          List(selection: $model.selection) {
            ForEach(model.sortedAssets, id: \.assetID) { asset in
              HStack {
                Image(
                  systemName: Tool.all.first { $0.id == asset["kind"] as? String }?.symbol
                    ?? "square.on.square"
                ).foregroundStyle(.secondary)
                VStack(alignment: .leading, spacing: 3) {
                  Text(asset["name"] as? String ?? "Object").lineLimit(1)
                  Text(asset["kind"] as? String ?? "").font(.caption2).foregroundStyle(.secondary)
                }
              }.tag(asset["id"] as? String ?? "")
            }
          }.listStyle(.sidebar)
        } else {
          List {
            ForEach(
              Array(Set(model.assets.values.compactMap { $0["kind"] as? String })).sorted(),
              id: \.self
            ) { kind in
              Toggle(
                isOn: Binding(
                  get: { !model.hidden.contains(kind) },
                  set: { if $0 { model.hidden.remove(kind) } else { model.hidden.insert(kind) } })
              ) {
                HStack {
                  Text(L(Tool.all.first { $0.id == kind }?.title ?? kind))
                  Spacer()
                  Text("\(model.assets.values.filter{$0["kind"] as? String==kind}.count)")
                    .foregroundStyle(.tertiary)
                }
              }
            }
          }
        }
        Divider()
        HStack {
          Text("\(model.assets.count) 个对象")
          Spacer()
          Button {
            model.example()
          } label: {
            Image(systemName: "sparkles")
          }.buttonStyle(.plain).help("打开 ZSQD 示例")
        }.font(.caption).foregroundStyle(.secondary).padding(12)
      }.navigationSplitViewColumnWidth(min: 205, ideal: 225, max: 300)
    } detail: {
      HStack(spacing: 0) {
        VStack(spacing: 0) {
          ZStack(alignment: .topLeading) {
            CanvasHost(model: model)
            if model.assets.isEmpty {
              VStack(alignment: .leading, spacing: 14) {
                Image(systemName: "airplane.circle").font(.system(size: 42, weight: .light))
                  .foregroundStyle(.blue)
                Text(L("开始绘制机场")).font(.title2).fontWeight(.semibold)
                Text(L("选择左侧工具，在画布上放置节点。\n按 Return 完成绘制，或打开示例开始编辑。")).foregroundStyle(.secondary)
                HStack {
                  Button(L("打开工程…")) { model.open() }
                  Button(L("探索 ZSQD")) { model.example() }.buttonStyle(.borderedProminent)
                }
              }.padding(28).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18))
                .padding(28)
            }
            if !model.draft.isEmpty {
              HStack {
                Image(systemName: "pencil.tip")
                Text("\(model.draft.count) 个节点 · Return 完成 · Esc 取消")
                Button(L("完成")) { model.add(points: model.draft) }.buttonStyle(.borderedProminent)
              }.font(.callout).padding(12).background(.regularMaterial, in: Capsule()).padding(16)
            }
          }
          Divider()
          HStack(spacing: 16) {
            Text(model.status).lineLimit(1)
            Spacer()
            Text(String(format: "E %.1f  N %.1f m", model.cursor.x, model.cursor.y))
              .monospacedDigit()
            Text(String(format: "%.0f%%", model.zoom * 100)).monospacedDigit()
            Toggle(L("吸附"), isOn: $model.snap).toggleStyle(.checkbox)
            Toggle(L("网格"), isOn: $model.grid).toggleStyle(.checkbox)
          }.font(.caption).foregroundStyle(.secondary).padding(.horizontal, 14).frame(height: 32)
            .background(.bar)
        }
        Divider()
        InspectorView(model: model).frame(width: 285)
      }
    }
    .navigationTitle(model.title + (model.dirty ? " — 已编辑" : ""))
    .toolbar {
      ToolbarItemGroup(placement: .navigation) {
        Button {
          model.open()
        } label: {
          Label(L("打开"), systemImage: "folder")
        }
        Button {
          model.save()
        } label: {
          Label(L("保存"), systemImage: "square.and.arrow.down")
        }
      }
      ToolbarItem(placement: .principal) {
        Picker(L("视图"), selection: $model.mode) {
          ForEach(ViewMode.allCases) { mode in
            Label(L(mode.title), systemImage: mode.symbol).tag(mode)
          }
        }.pickerStyle(.segmented).frame(width: 450)
      }
      ToolbarItemGroup {
        Button {
          model.undo()
        } label: {
          Image(systemName: "arrow.uturn.backward")
        }.help("撤销")
        Button {
          model.redo()
        } label: {
          Image(systemName: "arrow.uturn.forward")
        }.help("重做")
        Button {
          model.fitToken += 1
        } label: {
          Image(systemName: "arrow.up.left.and.arrow.down.right")
        }.help("适合窗口")
        Menu {
          Button(L("PNG…")) { model.export("png") }
          Button(L("SVG…")) { model.export("svg") }
          Button(L("PDF…")) { model.export("pdf") }
          Button(L("分层 PSD…")) { model.export("psd") }
          Button(L("分层 PPTX…")) { model.export("pptx") }
          Button(L("多模式 ZIP…")) { model.export("zip") }
          Toggle(L("透明背景"), isOn: $model.exportTransparent)
          Button(L("灯光 GIF…")) {
            model.mode = .lighting
            model.export("gif")
          }
          Divider()
          Button(L("航图排版…")) {
            model.mode = .chart
            model.showLayout = true
          }
        } label: {
          Label(L("导出"), systemImage: "square.and.arrow.up")
        }
      }
    }
    .onChange(of: model.tool) { _, _ in model.draft = [] }
  }
}
extension Dictionary where Key == String, Value == Any {
  var assetID: String { self["id"] as? String ?? "" }
}
struct InspectorView: View {
  @ObservedObject var model: AirportModel
  @State var advanced = false
  @State var raw = ""
  @State var rotation = 0.0
  @State var showStops = false
  @State var showExit = false
  var props: JSON { model.selected?["props"] as? JSON ?? [:] }
  func text(_ key: String, _ fallback: String = "") -> Binding<String> {
    Binding(get: { props[key] as? String ?? fallback }, set: { model.update([key: $0]) })
  }
  func numeric(_ key: String, _ fallback: Double = 0) -> Binding<Double> {
    Binding(get: { number(props[key], fallback) }, set: { model.update([key: $0]) })
  }
  func toggle(_ key: String, _ fallback: Bool = true) -> Binding<Bool> {
    Binding(get: { props[key] as? Bool ?? fallback }, set: { model.update([key: $0]) })
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Image(systemName: "slider.horizontal.3")
        Text(L(model.selection.isEmpty ? "工程检查器" : "对象检查器")).fontWeight(.semibold)
        Spacer()
        if model.selection.count > 1 {
          Text("\(model.selection.count)").foregroundStyle(.secondary)
        }
      }.padding(16)
      Divider()
      if let asset = model.selected {
        Form {
          Section(L("基本信息")) {
            TextField(
              L("名称"),
              text: Binding(get: { asset["name"] as? String ?? "" }, set: { model.updateName($0) }))
            LabeledContent(L("类型"), value: asset["kind"] as? String ?? "")
            Toggle(L("隐藏对象"), isOn: toggle("hidden", false))
            Toggle(L("关闭道面"), isOn: toggle("closed", false))
          }
          Section(L("几何与外观")) {
            TextField(L("宽度 / m"), value: numeric("width", 23), format: .number)
            TextField(L("道肩 / m"), value: numeric("shoulder", 7.5), format: .number)
            TextField(L("转弯半径 / m"), value: numeric("corner_radius", 25), format: .number)
            Toggle(L("中心线"), isOn: toggle("center_visible"))
            Toggle(L("边线"), isOn: toggle("edges_visible"))
            Toggle(L("自动标线"), isOn: toggle("auto_markings"))
            ColorPicker(
              "道面颜色",
              selection: Binding(
                get: { Color(nsColor: NSColor(hex: props["fill"] as? String ?? "#b9b7ab")) },
                set: {
                  let c = NSColor($0).usingColorSpace(.sRGB) ?? .gray
                  model.update([
                    "fill": String(
                      format: "#%02x%02x%02x", Int(c.redComponent * 255),
                      Int(c.greenComponent * 255), Int(c.blueComponent * 255))
                  ])
                }))
          }
          if asset["kind"] as? String == "RUNWAY" {
            Section(L("跑道")) {
              Toggle(L("自动航向编号"), isOn: toggle("auto_number"))
              TextField(L("入口 A"), text: text("label_a", "18"))
              TextField(L("入口 B"), text: text("label_b", "36"))
              TextField(L("停止道 A / m"), value: numeric("stopway_a"), format: .number)
              TextField(L("停止道 B / m"), value: numeric("stopway_b"), format: .number)
              Toggle(L("进近灯光"), isOn: toggle("approach_lights"))
              Toggle(L("PAPI"), isOn: toggle("papi"))
            }
          }
          if (asset["kind"] as? String ?? "").contains("STAND") {
            Section(L("机位")) {
              Picker(L("引入构型"), selection: text("lead_type", "A")) {
                ForEach(["A", "B", "C", "D"], id: \.self) { Text($0).tag($0) }
              }
              Picker(L("引入方向"), selection: text("lead_direction", "BOTH")) {
                Text(L("两侧")).tag("BOTH")
                Text(L("左侧")).tag("LEFT")
                Text(L("右侧")).tag("RIGHT")
              }
              TextField(L("引入半径 / m"), value: numeric("lead_radius", 35), format: .number)
              TextField(L("飞机翼展 / m"), value: numeric("aircraft_span", 36), format: .number)
              TextField(L("飞机长度 / m"), value: numeric("aircraft_length", 40), format: .number)
              TextField(L("安全净距 / m"), value: numeric("safety_clearance", 4.5), format: .number)
              Toggle(L("安全线"), isOn: toggle("show_safety"))
              Toggle(L("廊桥"), isOn: toggle("has_bridge", false))
              Button(L("绑定来源…")) { model.beginBinding() }
              Button(L("绑定引出线至滑行道…")) { model.beginBinding(exit: true) }
              Button(L("引出线设置…")) { showExit = true }
              Button(L("解除引出线绑定")) {
                if let id = asset["id"] as? String { model.edit(["op": "unbind", "id": id, "exit": true]) }
              }
              Button(L("机型停止线…")) { showStops = true }
            }
          }
          if asset["kind"] as? String == "CONNECTION" {
            Section(L("路线连接")) {
              Picker(L("几何"), selection: text("geometry", "BEZIER")) {
                Text(L("切线曲线")).tag("BEZIER")
                Text(L("直线")).tag("STRAIGHT")
              }
              TextField(L("控制柄长度 / m"), value: numeric("handle", 25), format: .number)
              Toggle(L("双向"), isOn: toggle("bidirectional"))
              Toggle(L("道面可见"), isOn: toggle("pavement_visible"))
              Toggle(L("引导线可见"), isOn: toggle("guide_visible"))
              Toggle(L("等待位置"), isOn: toggle("show_holding"))
            }
          }
          if ["MARKING", "SIGN", "BOARD", "HOTSPOT"].contains(asset["kind"] as? String ?? "") {
            Section(L("标识")) {
              TextField(L("文字"), text: text("text", asset["name"] as? String ?? "A →"))
              if asset["kind"] as? String == "MARKING" {
                MarkingProperties(model: model, props: props)
              } else {
                TextField(L("字高 / m"), value: numeric("height", 8), format: .number)
              }
              TextField(L("角度 / °"), value: numeric("rotation"), format: .number)
            }
          }
          Section(L("灯光")) {
            Toggle(L("启用灯光"), isOn: toggle("lights_enabled"))
            TextField(L("灯距 / m"), value: numeric("light_spacing", 30), format: .number)
            Toggle(L("动画"), isOn: $model.animate)
          }
          Section(L("变换")) {
            HStack {
              TextField(L("角度"), value: $rotation, format: .number)
              Button(L("旋转")) { model.transformSelection(rotation: rotation) }
            }
            HStack {
              Button(L("创建副本")) { model.duplicate() }
              Button(L("删除"), role: .destructive) { model.deleteSelection() }
            }
          }
          Section {
            Button(L("编辑全部 ACP 属性…")) {
              raw = jsonText(asset)
              advanced = true
            }.font(.callout)
          }
        }.formStyle(.grouped).controlSize(.small)
      } else {
        Form {
          Section(L("工程")) {
            TextField(
              L("机场名称"),
              text: Binding(
                get: { model.meta["name"] as? String ?? "" }, set: { model.setMeta(["name": $0]) }))
            TextField(
              L("磁偏角 / °"),
              value: Binding<Double>(
                get: { number(model.meta["magnetic_declination"]) },
                set: { model.setMeta(["magnetic_declination": $0]) }), format: .number)
            LabeledContent(L("坐标"), value: "LOCAL · 米")
            LabeledContent(L("对象"), value: "\(model.assets.count)")
          }
          Section(L("工作环境")) {
            Toggle(L("网格"), isOn: $model.grid)
            Toggle(L("节点吸附"), isOn: $model.snap)
            TextField(L("网格吸附 / m"), value: $model.snapStep, format: .number)
            Toggle(L("灯光动画"), isOn: $model.animate)
          }
          Section(L("底图")) {
            Button(L("导入图片并校准…")) { model.importBitmap() }
            ForEach(
              Array(model.bitmapLayers.enumerated()), id: \.offset
            ) { _, a in Text(a["name"] as? String ?? "Bitmap").font(.caption) }
            if !model.bitmapLayers.isEmpty {
              Button(L("移除底图")) { model.edit(["op": "remove_bitmaps"]) }
            }
          }
          Section(L("导出")) {
            TextField(L("图片宽度 / px"), value: $model.exportWidth, format: .number)
            Button(L("航图排版…")) {
              model.mode = .chart
              model.showLayout = true
            }
            Button(L("审阅工程…")) {
              model.review = model.request(["op": "review"]) as? [JSON] ?? []
              model.showReview = true
            }
          }
          Section {
            Text(L("Airport Canvas for Mac\nRust + SwiftUI\nGPL-3.0-only")).font(.caption)
              .foregroundStyle(.secondary)
          }
        }.formStyle(.grouped).controlSize(.small)
      }
    }.background(.background).sheet(isPresented: $showExit) { StandExitView(model: model) }.sheet(isPresented: $showStops) { StandStopsView(model: model) }.sheet(
      isPresented: $advanced
    ) {
      VStack(alignment: .leading, spacing: 14) {
        Text(L("ACP 对象属性")).font(.title2)
        Text(L("可编辑节点、曲线控制柄及原工程保留的全部字段。")).foregroundStyle(.secondary)
        TextEditor(text: $raw).font(.system(.body, design: .monospaced)).border(.quaternary)
        HStack {
          Button(L("取消")) { advanced = false }
          Spacer()
          Button(L("应用")) {
            do {
              let value = try JSONSerialization.jsonObject(with: Data(raw.utf8))
              guard let a = value as? JSON, let id = model.selection.first else { return }
              model.edit(["op": "replace_asset", "id": id, "asset": a])
              advanced = false
            } catch { model.error = error.localizedDescription }
          }.buttonStyle(.borderedProminent)
        }
      }.padding(24).frame(width: 680, height: 600)
    }
  }
}
struct ReviewView: View {
  @ObservedObject var model: AirportModel
  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      Text(L("工程审阅")).font(.title2).bold()
      Text(L("检查几何尺寸。模拟航图仅供学习与场景设计。")).foregroundStyle(.secondary)
      if model.review.isEmpty {
        ContentUnavailableView(
          "未发现尺寸问题", systemImage: "checkmark.circle", description: Text(L("当前检查涵盖无效宽度与跑道长宽关系。")))
      } else {
        List(Array(model.review.enumerated()), id: \.offset) { _, issue in
          Button(issue["message"] as? String ?? "Issue") {
            if let id = issue["id"] as? String {
              model.selection = [id]
              model.showReview = false
            }
          }
        }
      }
      HStack {
        Spacer()
        Button(L("完成")) { model.showReview = false }.keyboardShortcut(.defaultAction)
      }
    }.padding(24).frame(width: 600, height: 420)
  }
}
struct PreferencesView: View {
  @ObservedObject var model: AirportModel
  @AppStorage("appearance") var appearance = "system"
  @AppStorage("language") var language = "zh-Hans"
  @State var keys = drawingKeys()
  var body: some View {
    Form {
      Picker(L("语言 / Language"), selection: $language) {
        Text(L("简体中文")).tag("zh-Hans")
        Text(L("English")).tag("en")
      }
      Picker(L("外观"), selection: $appearance) {
        Text(L("跟随系统")).tag("system")
        Text(L("浅色")).tag("light")
        Text(L("深色")).tag("dark")
      }
      Toggle(L("显示网格"), isOn: $model.grid)
      Toggle(L("节点吸附"), isOn: $model.snap)
      TextField(L("网格间距 / m"), value: $model.snapStep, format: .number)
      TextField(L("导出宽度 / px"), value: $model.exportWidth, format: .number)
      Section(L("画布快捷键")) {
        ForEach(["select", "nodes", "RUNWAY", "TAXIWAY", "fit"], id: \.self) { key in
          TextField(
            L(Tool.all.first { $0.id == key }?.title ?? "适合窗口"),
            text: Binding(
              get: { keys[key] ?? defaultKeys[key] ?? "" },
              set: {
                keys[key] = String($0.lowercased().prefix(1))
                UserDefaults.standard.set(keys, forKey: "drawingKeys")
              }))
        }
        Button(L("恢复默认快捷键")) {
          keys = defaultKeys
          UserDefaults.standard.removeObject(forKey: "drawingKeys")
        }
      }
      Text(L("绘图：点击放置节点，Return 完成，Esc 取消。\n触控板双指平移，捏合缩放，空格拖动画布。")).font(.caption).foregroundStyle(
        .secondary)
    }.padding(24).frame(width: 460)
  }
}
