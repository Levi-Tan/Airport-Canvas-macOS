import AirportCore

import AppKit

// SPDX-License-Identifier: GPL-3.0-only
import ImageIO

import SwiftUI

import UniformTypeIdentifiers

typealias JSON = [String: Any]
func number(_ value: Any?, _ fallback: Double = 0) -> Double {
  (value as? NSNumber)?.doubleValue ?? fallback
}
func point(_ value: Any) -> CGPoint {
  let a = value as? [Double] ?? [0, 0]
  return CGPoint(x: a.first ?? 0, y: a.count > 1 ? a[1] : 0)
}
func points(_ value: Any?) -> [CGPoint] { (value as? [[Double]] ?? []).map { point($0) } }
func pairs(_ value: [CGPoint]) -> [[Double]] { value.map { [Double($0.x), Double($0.y)] } }
func jsonText(_ value: Any) -> String {
  guard JSONSerialization.isValidJSONObject(value),
    let d = try? JSONSerialization.data(
      withJSONObject: value, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
  else { return "{}" }
  return String(data: d, encoding: .utf8) ?? "{}"
}
extension NSColor {
  convenience init(hex: String) {
    let n = UInt64(hex.replacingOccurrences(of: "#", with: ""), radix: 16) ?? 0
    self.init(
      srgbRed: Double((n >> 16) & 255) / 255, green: Double((n >> 8) & 255) / 255,
      blue: Double(n & 255) / 255, alpha: hex == "none" ? 0 : 1)
  }
}
enum ViewMode: String, CaseIterable, Identifiable {
  case edit, signs, taxiways, lighting, chart
  var id: String { rawValue }
  var title: String {
    switch self {
    case .edit: return "机场"
    case .signs: return "标识"
    case .taxiways: return "滑行网络"
    case .lighting: return "灯光"
    case .chart: return "航图"
    }
  }
  var symbol: String {
    switch self {
    case .edit: return "airplane"
    case .signs: return "signpost.right"
    case .taxiways: return "point.topleft.down.to.point.bottomright.curvepath"
    case .lighting: return "light.beacon.max"
    case .chart: return "map"
    }
  }
}
struct Tool: Identifiable {
  let id: String
  let title: String
  let symbol: String
  let group: String
  var minimum: Int {
    ["SIGN", "LIGHT", "PAPI", "ARP", "WINDSOCK"].contains(id)
      ? 1 : ["APRON", "BUILDING", "TERMINAL", "DEICE10", "HOTSPOT"].contains(id) ? 3 : 2
  }
  static let all: [Tool] = [
    .init(id: "select", title: "选择 / 移动", symbol: "cursorarrow", group: "编辑"),
    .init(id: "nodes", title: "编辑节点", symbol: "point.3.connected.trianglepath.dotted", group: "编辑"),
    .init(
      id: "connect", title: "连接路线", symbol: "point.2.connected.trianglepath.dotted", group: "编辑"),
    .init(id: "RUNWAY", title: "跑道", symbol: "airplane", group: "道面"),
    .init(id: "STOPWAY", title: "停止道", symbol: "rectangle.dashed", group: "道面"),
    .init(
      id: "TAXIWAY", title: "滑行道", symbol: "point.topleft.down.to.point.bottomright.curvepath",
      group: "道面"), .init(id: "APRON", title: "机坪", symbol: "square.dashed", group: "道面"),
    .init(id: "STAND", title: "近机位", symbol: "airplane.arrival", group: "道面"),
    .init(id: "REMOTE_STAND", title: "远机位", symbol: "airplane.departure", group: "道面"),
    .init(id: "ROAD", title: "服务车道", symbol: "road.lanes", group: "道面"),
    .init(id: "TERMINAL", title: "航站楼", symbol: "building.2", group: "设施"),
    .init(id: "BUILDING", title: "建筑 / 机库", symbol: "building", group: "设施"),
    .init(id: "DEICE10", title: "除冰坪", symbol: "snowflake", group: "设施"),
    .init(id: "MARKING", title: "地面标识 / 等待线", symbol: "line.3.horizontal", group: "引导"),
    .init(id: "SIGN", title: "方向标记牌", symbol: "signpost.right", group: "引导"),
    .init(id: "LIGHT", title: "灯光", symbol: "lightbulb", group: "灯光"),
    .init(id: "PAPI", title: "PAPI", symbol: "light.beacon.max", group: "灯光"),
    .init(id: "ARP", title: "机场基准点", symbol: "scope", group: "航图"),
    .init(id: "WINDSOCK", title: "风向标", symbol: "wind", group: "航图"),
    .init(id: "HOTSPOT", title: "热点", symbol: "exclamationmark.circle", group: "航图"),
  ]
}
final class AirportModel: ObservableObject {
  let engine: UnsafeMutableRawPointer
  @Published var document: JSON = [:]
  @Published var scene: JSON = [:]
  @Published var selection: Set<String> = []
  @Published var markingType = "HOLD_A"
  lazy var markingCatalog: [JSON] = request(["op": "marking_catalog"]) as? [JSON] ?? []
  var markingSpec: JSON { markingCatalog.first { $0["id"] as? String == markingType } ?? [:] }
  var drawingMinimum: Int {
    if tool == "MARKING" { return markingSpec["mode"] as? String == "AREA" ? 3 : 2 }
    return Tool.all.first { $0.id == tool }?.minimum ?? 2
  }
  @Published var tool = "select"
  @Published var mode: ViewMode = .edit { didSet { refreshScene() } }
  @Published var hidden: Set<String> = [] { didSet { refreshScene() } }
  @Published var url: URL?
  @Published var dirty = false
  @Published var status = "准备就绪"
  @Published var error: String?
  @Published var search = ""
  @Published var grid = UserDefaults.standard.object(forKey: "grid") as? Bool ?? true {
    didSet { UserDefaults.standard.set(grid, forKey: "grid") }
  }
  @Published var snap = UserDefaults.standard.object(forKey: "snap") as? Bool ?? true {
    didSet { UserDefaults.standard.set(snap, forKey: "snap") }
  }
  @Published var snapStep = UserDefaults.standard.object(forKey: "snapStep") as? Double ?? 5.0 {
    didSet { UserDefaults.standard.set(snapStep, forKey: "snapStep") }
  }
  @Published var animate = UserDefaults.standard.object(forKey: "animate") as? Bool ?? true {
    didSet { UserDefaults.standard.set(animate, forKey: "animate") }
  }
  @Published var exportTransparent = false
  @Published var exportWidth =
    UserDefaults.standard.object(forKey: "exportWidth") as? Double ?? 2400.0
  { didSet { UserDefaults.standard.set(exportWidth, forKey: "exportWidth") } }
  @Published var fitToken = 0
  @Published var zoomAction = 0
  @Published var showLayout = false
  @Published var showReview = false
  @Published var review: [JSON] = []
  @Published var cursor = CGPoint.zero
  @Published var zoom = 1.0
  @Published var draft: [CGPoint] = []
  @Published var connectionStart: (id: String, point: CGPoint)?
  @Published var bindingChild: String?
  var bindingExit = false
  @Published var primary: String?
  var clipboard: [JSON] = []
  weak var canvas: AirportCanvasView?
  var assets: [String: JSON] {
    var result = document["assets"] as? [String: JSON] ?? [:]
    for (id, var a) in result {
      if let nodes = a["curve_nodes"] as? [JSON], nodes.count > 1 {
        a["points"] = nodes.map { $0["p"] ?? [0, 0] }
        result[id] = a
      }
    }
    for (id, a) in scene["connections"] as? [String: JSON] ?? [:] { result[id] = a }
    return result
  }
  var sortedAssets: [JSON] {
    assets.values.filter {
      search.isEmpty
        || (($0["name"] as? String ?? "") + ($0["kind"] as? String ?? ""))
          .localizedCaseInsensitiveContains(search)
    }.sorted { ($0["name"] as? String ?? "") < ($1["name"] as? String ?? "") }
  }
  var selected: JSON? {
    (primary.flatMap { selection.contains($0) ? $0 : nil } ?? selection.sorted().first).flatMap {
      assets[$0]
    }
  }
  var meta: JSON { document["meta"] as? JSON ?? [:] }
  var bitmapLayers: [JSON] { scene["bitmaps"] as? [JSON] ?? [] }
  static func today() -> String {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "yyyy-MM-dd"
    return f.string(from: Date())
  }
  func projectForSaving() -> JSON {
    var output = request(["op": "export_acp"]) as? JSON ?? document
    if let legacy = document["bitmap_layers"] as? [JSON] {
      var records: JSON = [:]
      for row in legacy {
        guard let encoded = row["data"] as? String, let data = Data(base64Encoded: encoded),
          let bitmap = NSBitmapImageRep(data: data),
          let png = bitmap.representation(using: .png, properties: [:])
        else { continue }
        let width = number(row["width"], 1000)
        let height = number(row["height"], 1000)
        let id = row["id"] as? String ?? UUID().uuidString
        records[id] = [
          "name": row["name"] as? String ?? "Background", "png": png.base64EncodedString(),
          "width": bitmap.pixelsWide, "height": bitmap.pixelsHigh,
          "scale": width / Double(bitmap.pixelsWide), "x": number(row["x"]) + width / 2,
          "y": number(row["y"]) + height / 2, "rotation": number(row["rotation"]),
          "opacity": number(row["opacity"], 0.5), "locked": false,
        ]
      }
      output["bitmap_layers"] = records
    }
    return output
  }
  var title: String { url?.lastPathComponent ?? (meta["name"] as? String ?? "Untitled Airport") }
  init() {
    engine = ac_new()!
    request(["op": "new", "date": Self.today()])
    refresh()
  }
  deinit { ac_free(engine) }
  @discardableResult func request(_ value: JSON) -> Any {
    let text = jsonText(value)
    guard let result = text.withCString({ ac_request(engine, $0) }) else { return [:] as JSON }
    let data = Data(String(cString: result).utf8)
    ac_string_free(result)
    let value = (try? JSONSerialization.jsonObject(with: data)) ?? [:]
    if let err = (value as? JSON)?["error"] as? String { error = err }
    return value
  }
  func refresh() {
    document = request(["op": "document"]) as? JSON ?? [:]
    refreshScene()
    selection = selection.filter { assets[$0] != nil }
  }
  func refreshScene() {
    scene =
      request(["op": "render", "mode": mode.rawValue, "hidden": Array(hidden)]) as? JSON ?? [:]
  }
  func edit(_ command: JSON) {
    let result = request(command) as? JSON ?? [:]
    if result["error"] != nil { return }
    dirty = true
    refresh()
  }
  func update(_ props: JSON) {
    for id in selection { edit(["op": "update", "id": id, "props": props]) }
  }
  func updateName(_ name: String) {
    if let id = selected?["id"] as? String { edit(["op": "update", "id": id, "name": name]) }
  }
  func axis(at p: CGPoint, tolerance: Double, exclude: [String] = [], taxiOnly: Bool = false) -> JSON? {
    request([
      "op": "snap_axis", "point": [p.x, p.y], "tolerance": tolerance, "exclude": exclude,
      "taxi_only": taxiOnly,
    ])
      as? JSON
  }
  func exitHandles(for id: String) -> [JSON] {
    (scene["exit_handles"] as? [String: [JSON]])?[id] ?? []
  }
  func boolean(_ operation: String) {
    let ids = selection.sorted()
    guard ids.count > 1 else { return }
    let first = (primary.flatMap { selection.contains($0) ? $0 : nil }) ?? ids[0]
    edit(["op": "boolean", "operation": operation, "ids": [first] + ids.filter { $0 != first }])
    selection = [first]
    primary = first
  }
  var selectedGroup: String? {
    guard let asset = selected else { return nil }
    let groups = document["groups"] as? JSON ?? [:]
    let props = asset["props"] as? JSON ?? [:]
    guard let id = (asset["container_id"] ?? props["parent_id"]) as? String,
      let group = groups[id] as? JSON, group["macos_area"] == nil else { return nil }
    return id
  }
  func groupMembers(_ group: String) -> Set<String> {
    let groups = document["groups"] as? JSON ?? [:]
    var containers: Set<String> = [group]
    var changed = true
    while changed {
      changed = false
      for (id, value) in groups {
        guard let g = value as? JSON, let parent = g["container_id"] as? String,
          containers.contains(parent), !containers.contains(id) else { continue }
        containers.insert(id); changed = true
      }
    }
    return Set(assets.compactMap { id, a in
      let props = a["props"] as? JSON ?? [:]
      guard let parent = (a["container_id"] ?? props["parent_id"]) as? String,
        containers.contains(parent) else { return nil }
      return id
    })
  }
  func selectGroup() {
    guard let group = selectedGroup else { return }
    selection = groupMembers(group)
  }
  func createGroup() {
    edit(["op": "group", "ids": Array(selection), "name": L("对象组合")])
  }
  func ungroup() {
    guard let group = selectedGroup else { return }
    edit(["op": "ungroup", "id": group])
  }
  func createApronKit() {
    guard let id = selected?["id"] as? String else { return }
    let result = request(["op": "apron_kit", "id": id]) as? JSON ?? [:]
    guard result["error"] == nil else { return }
    dirty = true
    refresh()
    let created = result["created"] as? [String] ?? []
    let skipped = result["skipped"] as? [String] ?? []
    selection = Set(created)
    primary = created.first
    status = "\(L("已创建")) \(created.count) · \(L("空间不足跳过")) \(skipped.count)"
  }
  func beginBinding(exit: Bool = false) {
    bindingExit = exit
    guard let id = selected?["id"] as? String else { return }
    bindingChild = id
    tool = "bind"
    status = L("点击来源跑道或滑行道中线")
  }
  func setMeta(_ value: JSON) { edit(["op": "meta", "value": value]) }
  func undo() {
    request(["op": "undo"])
    dirty = true
    refresh()
  }
  func redo() {
    request(["op": "redo"])
    dirty = true
    refresh()
  }
  func confirmDiscard(_ action: @escaping () -> Void) {
    guard dirty else {
      action()
      return
    }
    let a = NSAlert()
    a.messageText = "保存当前工程？"
    a.informativeText = "保存后继续，或放弃尚未保存的更改。"
    a.addButton(withTitle: "保存")
    a.addButton(withTitle: "不保存")
    a.addButton(withTitle: "取消")
    switch a.runModal() {
    case .alertFirstButtonReturn: if save() { action() }
    case .alertSecondButtonReturn: action()
    default: break
    }
  }
  func newDocument() {
    confirmDiscard {
      self.request(["op": "new", "date": Self.today()])
      self.url = nil
      self.selection = []
      self.draft = []
      self.dirty = false
      self.refresh()
      self.fitToken += 1
    }
  }
  func open() {
    let p = NSOpenPanel()
    p.allowedContentTypes = [UTType(filenameExtension: "acp") ?? .json, .json]
    if p.runModal() == .OK, let u = p.url { confirmDiscard { self.load(u) } }
  }
  func load(_ u: URL) {
    do {
      let data = try Data(contentsOf: u)
      let d = try JSONSerialization.jsonObject(with: data)
      let result = request(["op": "load", "document": d]) as? JSON ?? [:]
      if result["error"] != nil { return }
      url = u
      selection = []
      draft = []
      dirty = false
      refresh()
      fitToken += 1
      status = "已打开 \(u.lastPathComponent)"
    } catch { self.error = error.localizedDescription }
  }
  func example(_ name: String = "ZSQD.ACP") {
    let paths = [
      Bundle.main.resourceURL?.appendingPathComponent(name),
      URL(fileURLWithPath: FileManager.default.currentDirectoryPath).appendingPathComponent(
        "Examples/\(name)"),
    ]
    if let u = paths.compactMap({ $0 }).first(where: {
      FileManager.default.fileExists(atPath: $0.path)
    }) {
      confirmDiscard {
        self.load(u)
        self.url = nil
        self.dirty = false
      }
    }
  }
  @discardableResult func save(asNew: Bool = false) -> Bool {
    var target = url
    if target == nil || asNew {
      let p = NSSavePanel()
      p.nameFieldStringValue = (url?.lastPathComponent ?? "Airport.ACP")
      p.allowedContentTypes = [UTType(filenameExtension: "acp") ?? .json]
      if p.runModal() != .OK { return false }
      target = p.url
    }
    guard let target else { return false }
    do {
      try Data(jsonText(projectForSaving()).utf8).write(to: target, options: .atomic)
      url = target
      dirty = false
      status = "已保存 \(target.lastPathComponent)"
      return true
    } catch {
      self.error = error.localizedDescription
      return false
    }
  }
  func add(points: [CGPoint]) {
    guard let t = Tool.all.first(where: { $0.id == tool }), points.count >= drawingMinimum else {
      status = "继续放置节点，按 Return 完成"
      return
    }
    let count = assets.values.filter { ($0["kind"] as? String) == tool }.count + 1
    let response =
      request(["op": "add", "kind": tool, "name": "\(t.title) \(count)", "points": pairs(points),
               "props": tool == "MARKING" ? ["mark_type": markingType] : [:]])
      as? JSON ?? [:]
    dirty = true
    refresh()
    if let id = response["id"] as? String { selection = [id] }
    draft = []
    status = "已添加 \(t.title)"
  }
  func deleteSelection() {
    guard !selection.isEmpty else { return }
    edit(["op": "delete", "ids": Array(selection)])
    selection = []
  }
  func copy() {
    clipboard = selection.compactMap { assets[$0] }
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(jsonText(clipboard), forType: .string)
  }
  func paste() {
    if let text = NSPasteboard.general.string(forType: .string),
      let a = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [JSON]
    {
      clipboard = a
    }
    let previous = Set(assets.keys)
    edit(["op": "paste", "assets": clipboard, "dx": 20.0, "dy": -20.0])
    selection = Set(assets.keys).subtracting(previous)
    primary = selection.sorted().first
  }
  func duplicate() {
    copy()
    paste()
  }
  func transformSelection(rotation: Double = 0, scale: Double = 1) {
    let all = selection.compactMap { assets[$0] }.flatMap { points($0["points"]) }
    guard !all.isEmpty else { return }
    let center = CGPoint(
      x: all.map(\.x).reduce(0, +) / Double(all.count),
      y: all.map(\.y).reduce(0, +) / Double(all.count))
    let a = rotation * .pi / 180
    func transform(_ p: CGPoint) -> CGPoint {
      let x = (p.x - center.x) * scale
      let y = (p.y - center.y) * scale
      return CGPoint(x: center.x + x * cos(a) - y * sin(a), y: center.y + x * sin(a) + y * cos(a))
    }
    var changed: [JSON] = []
    for id in selection {
      guard var asset = assets[id] else { continue }
      asset["points"] = pairs(points(asset["points"]).map(transform))
      for key in ["design_vertices"] {
        if asset[key] != nil { asset[key] = pairs(points(asset[key]).map(transform)) }
      }
      if var nodes = asset["curve_nodes"] as? [JSON] {
        for i in nodes.indices {
          for k in ["p", "incoming", "outgoing"] {
            if let v = nodes[i][k] { nodes[i][k] = pairs([transform(point(v))])[0] }
          }
        }
        asset["curve_nodes"] = nodes
      }
      changed.append(asset)
    }
    edit(["op": "apply_assets", "assets": changed])
  }
  func importBitmap() {
    let p = NSOpenPanel()
    p.allowedContentTypes = [.png, .jpeg, .tiff, .bmp]
    guard p.runModal() == .OK, let u = p.url,
      let data = try? Data(contentsOf: u)
    else { return }
    let alert = NSAlert()
    alert.messageText = "底图校准"
    alert.informativeText = "输入图片横向对应的实际长度（米）。底图放置在原点附近。"
    let field = NSTextField(string: "1000")
    field.frame = NSRect(x: 0, y: 0, width: 260, height: 26)
    alert.accessoryView = field
    alert.addButton(withTitle: "导入")
    alert.addButton(withTitle: "取消")
    guard alert.runModal() == .alertFirstButtonReturn, let width = Double(field.stringValue),
      width > 0
    else { return }
    guard let bitmap = NSBitmapImageRep(data: data),
      let encoded = bitmap.representation(using: .png, properties: [:])
    else { return }
    if document["bitmap_layers"] is [JSON] {
      edit(["op": "set_bitmaps", "value": projectForSaving()["bitmap_layers"] ?? [:]])
    }
    edit([
      "op": "bitmap",
      "value": [
        "id": "bitmap-" + UUID().uuidString, "name": u.lastPathComponent,
        "png": encoded.base64EncodedString(),
        "x": 0.0, "y": 0.0, "width": bitmap.pixelsWide, "height": bitmap.pixelsHigh,
        "scale": width / Double(bitmap.pixelsWide), "rotation": 0.0, "opacity": 0.5,
        "locked": false,
      ],
    ])
    fitToken += 1
  }
  func export(_ format: String) {
    let p = NSSavePanel()
    p.nameFieldStringValue = "\((meta["name"] as? String ?? "Airport"))-\(mode.rawValue).\(format)"
    p.allowedContentTypes = [UTType(filenameExtension: format) ?? .data]
    guard p.runModal() == .OK, let u = p.url else { return }
    do {
      if format == "svg" {
        let r =
          request(["op": "svg", "mode": mode.rawValue, "hidden": Array(hidden), "transparent": exportTransparent]) as? JSON ?? [:]
        try Data((r["svg"] as? String ?? "").utf8).write(to: u)
      } else if format == "zip" {
        try exportBundle(to: u, width: Int(exportWidth))
      } else if ["psd", "pptx"].contains(format) {
        try canvas?.exportLayered(to: u, format: format, width: Int(exportWidth), transparent: exportTransparent)
      } else {
        try canvas?.export(to: u, format: format, width: Int(exportWidth), transparent: exportTransparent)
      }
      status = "已导出 \(u.lastPathComponent)"
    } catch { self.error = error.localizedDescription }
  }
}
