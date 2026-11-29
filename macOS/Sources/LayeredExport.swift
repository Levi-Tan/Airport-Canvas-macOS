// SPDX-License-Identifier: GPL-3.0-only
// Layered export format structure adapted from upstream layered_export21.py.
import AppKit
import ImageIO
import UniformTypeIdentifiers

struct ExportLayer {
  let name: String
  let x: Int
  let y: Int
  let image: CGImage
  func rgba() -> [UInt8] {
    let c = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
      bytesPerRow: image.width * 4, space: CGColorSpaceCreateDeviceRGB(),
      bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    var bytes = Array(UnsafeBufferPointer(start: c.data!.assumingMemoryBound(to: UInt8.self), count: image.width * image.height * 4))
    for i in stride(from: 0, to: bytes.count, by: 4) {
      let alpha = Int(bytes[i + 3])
      if alpha > 0 && alpha < 255 {
        for channel in 0..<3 { bytes[i + channel] = UInt8(min(255, Int(bytes[i + channel]) * 255 / alpha)) }
      }
    }
    return bytes
  }
}
struct ExportFrame {
  let width: Int
  let height: Int
  let center: CGPoint
  let scale: Double
}
func exportError(_ message: String) -> NSError {
  NSError(domain: "AirportCanvas.Export", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
}
extension AirportCanvasView {
  func exportFrame(width: Int) -> ExportFrame {
    let b = model.scene["export_bounds"] as? [Double] ?? [-500, -500, 500, 500]
    let w = max(1, b[2] - b[0]), h = max(1, b[3] - b[1])
    let width = max(1, width)
    return ExportFrame(width: width, height: max(1, Int(Double(width) * h / w)),
      center: CGPoint(x: (b[0] + b[2]) / 2, y: (b[1] + b[3]) / 2), scale: Double(width) / w)
  }
  func exportBitmap(_ frame: ExportFrame, items: [JSON], background: Bool = false, bitmaps: Bool = false) throws -> CGImage {
    guard let c = CGContext(data: nil, width: frame.width, height: frame.height, bitsPerComponent: 8,
      bytesPerRow: frame.width * 4, space: CGColorSpaceCreateDeviceRGB(),
      bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue)
    else { throw exportError("无法创建导出画布") }
    let previous = NSGraphicsContext.current
    NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
    defer { NSGraphicsContext.current = previous }
    if background {
      c.setFillColor(NSColor(hex: model.scene["background"] as? String ?? "#ffffff").cgColor)
      c.fill(CGRect(x: 0, y: 0, width: frame.width, height: frame.height))
    }
    transform(c, size: CGSize(width: frame.width, height: frame.height), center: frame.center, scale: frame.scale)
    if bitmaps { drawBitmaps(c) }
    renderItems(c, scene: ["items": items])
    guard let image = c.makeImage() else { throw exportError("无法生成导出图像") }
    return image
  }
  func exportLayers(_ frame: ExportFrame, transparent: Bool) throws -> [ExportLayer] {
    var layers: [ExportLayer] = []
    if !transparent {
      layers.append(ExportLayer(name: "Background", x: 0, y: 0,
        image: try exportBitmap(frame, items: [], background: true)))
    }
    if !model.bitmapLayers.isEmpty {
      if let layer = croppedLayer("Reference images", image: try exportBitmap(frame, items: [], bitmaps: true)) { layers.append(layer) }
    }
    var runs: [(String, [JSON])] = []
    for item in model.scene["items"] as? [JSON] ?? [] {
      let id = item["id"] as? String ?? "Geometry"
      if runs.last?.0 == id { runs[runs.count - 1].1.append(item) }
      else { runs.append((id, [item])) }
    }
    var counts: [String: Int] = [:]
    for (id, items) in runs {
      let name = model.assets[id]?["name"] as? String ?? id
      counts[name, default: 0] += 1
      let title = counts[name] == 1 ? name : "\(name) (\(counts[name]!))"
      if let layer = croppedLayer(title, image: try exportBitmap(frame, items: items)) { layers.append(layer) }
    }
    if layers.isEmpty {
      layers.append(ExportLayer(name: "Empty drawing", x: 0, y: 0, image: try exportBitmap(frame, items: [])))
    }
    return layers
  }
  func croppedLayer(_ name: String, image: CGImage) -> ExportLayer? {
    guard let data = image.dataProvider?.data, let bytes = CFDataGetBytePtr(data) else { return nil }
    var left = image.width, top = image.height, right = -1, bottom = -1
    for y in 0..<image.height {
      for x in 0..<image.width where bytes[y * image.bytesPerRow + x * 4 + 3] > 0 {
        left = min(left, x); right = max(right, x); top = min(top, y); bottom = max(bottom, y)
      }
    }
    guard right >= left, let cropped = image.cropping(to: CGRect(x: left, y: top, width: right - left + 1, height: bottom - top + 1)) else { return nil }
    return ExportLayer(name: name, x: left, y: top, image: cropped)
  }
  func exportLayered(to url: URL, format: String, width: Int, transparent: Bool) throws {
    let frame = exportFrame(width: width)
    if format == "psd" && max(frame.width, frame.height) > 30000 { throw exportError("PSD 最大边长为 30000 像素，请减小导出宽度。") }
    let layers = try exportLayers(frame, transparent: transparent)
    if format == "psd" {
      let composite = try exportBitmap(frame, items: model.scene["items"] as? [JSON] ?? [], background: !transparent, bitmaps: true)
      try LayeredWriter.psd(url, frame: frame, layers: layers, composite: composite)
    } else { try LayeredWriter.pptx(url, frame: frame, layers: layers) }
  }
}
extension Data {
  mutating func be16(_ value: Int) { var n = UInt16(truncatingIfNeeded: value).bigEndian; Swift.withUnsafeBytes(of: &n) { append(contentsOf: $0) } }
  mutating func be32(_ value: Int) { var n = UInt32(truncatingIfNeeded: value).bigEndian; Swift.withUnsafeBytes(of: &n) { append(contentsOf: $0) } }
  mutating func ascii(_ text: String) { append(contentsOf: text.utf8) }
}
enum LayeredWriter {
  static func png(_ image: CGImage) throws -> Data {
    guard let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else { throw exportError("PNG 编码失败") }
    return data
  }
  static func psd(_ url: URL, frame: ExportFrame, layers: [ExportLayer], composite: CGImage) throws {
    var records = Data(), pixels = Data()
    for layer in layers {
      let w = layer.image.width, h = layer.image.height
      records.be32(layer.y); records.be32(layer.x); records.be32(layer.y + h); records.be32(layer.x + w)
      records.be16(4)
      for channel in [0, 1, 2, -1] { records.be16(channel); records.be32(2 + w * h) }
      records.ascii("8BIMnorm"); records.append(contentsOf: [255, 0, 0, 0])
      var extra = Data(); extra.be32(0); extra.be32(0)
      let name = Array(layer.name.unicodeScalars.map { $0.isASCII ? UInt8($0.value) : UInt8(63) }.prefix(255))
      var pascal = Data([UInt8(name.count)]); pascal.append(contentsOf: name)
      while pascal.count % 4 != 0 { pascal.append(0) }; extra.append(pascal)
      // Unicode layer name for Photoshop / Affinity, in addition to the Pascal fallback.
      let unicode = Array(layer.name.utf16)
      var unicodeData = Data(); unicodeData.be32(unicode.count); for unit in unicode { unicodeData.be16(Int(unit)) }
      extra.ascii("8BIMluni"); extra.be32(unicodeData.count); extra.append(unicodeData)
      if unicodeData.count % 2 != 0 { extra.append(0) }
      records.be32(extra.count); records.append(extra)
      let rgba = layer.rgba()
      for channel in 0..<4 { pixels.be16(0); pixels.append(contentsOf: stride(from: channel, to: rgba.count, by: 4).map { rgba[$0] }) }
    }
    var info = Data(); info.be16(-layers.count); info.append(records); info.append(pixels)
    if info.count % 2 != 0 { info.append(0) }
    guard info.count < Int(Int32.max) - 8 else { throw exportError("PSD 图层数据过大，请减小导出宽度。") }
    var output = Data(); output.ascii("8BPS"); output.be16(1); output.append(Data(count: 6)); output.be16(4)
    output.be32(frame.height); output.be32(frame.width); output.be16(8); output.be16(3)
    output.be32(0); output.be32(0); output.be32(4 + info.count + 4); output.be32(info.count); output.append(info); output.be32(0)
    output.be16(0)
    let rgba = ExportLayer(name: "Composite", x: 0, y: 0, image: composite).rgba()
    for channel in 0..<4 { output.append(contentsOf: stride(from: channel, to: rgba.count, by: 4).map { rgba[$0] }) }
    try output.write(to: url, options: .atomic)
  }
  static func xml(_ text: String) -> String {
    text.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
      .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
  }
  static let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
  static let main = "http://schemas.openxmlformats.org/presentationml/2006/main"
  static let draw = "http://schemas.openxmlformats.org/drawingml/2006/main"
  static var ns: String { "xmlns:p=\"\(main)\" xmlns:a=\"\(draw)\" xmlns:r=\"\(office)\"" }
  static let rootGroup = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"
  static func rels(_ entries: [(String, String)]) -> String {
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">" + entries.enumerated().map { i, entry in
      "<Relationship Id=\"rId\(i + 1)\" Type=\"\(office)/\(entry.0)\" Target=\"\(entry.1)\"/>"
    }.joined() + "</Relationships>"
  }
  static func package(_ folder: URL, to url: URL) throws {
    let temporary = url.deletingLastPathComponent().appendingPathComponent(".airport-\(UUID().uuidString).zip")
    defer { try? FileManager.default.removeItem(at: temporary) }
    let process = Process(); process.executableURL = URL(fileURLWithPath: "/usr/bin/zip")
    process.arguments = ["-q", "-r", temporary.path, "."]; process.currentDirectoryURL = folder
    let errors = Pipe(); process.standardError = errors
    try process.run(); process.waitUntilExit()
    guard process.terminationStatus == 0 else { throw exportError(String(data: errors.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? "ZIP 导出失败") }
    try Data(contentsOf: temporary).write(to: url, options: .atomic)
  }
  static func pptx(_ url: URL, frame: ExportFrame, layers: [ExportLayer]) throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("airport-pptx-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    func write(_ name: String, _ text: String) throws {
      let target = folder.appendingPathComponent(name)
      try FileManager.default.createDirectory(at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
      try Data(text.utf8).write(to: target)
    }
    let scale = 914400 * min(12 / Double(frame.width), 12 / Double(frame.height))
    let sw = max(914400, Int((Double(frame.width) * scale).rounded())), sh = max(914400, Int((Double(frame.height) * scale).rounded()))
    let dx = (Double(sw) - Double(frame.width) * scale) / 2, dy = (Double(sh) - Double(frame.height) * scale) / 2
    var pictures = "", entries = [("slideLayout", "../slideLayouts/slideLayout1.xml")]
    try FileManager.default.createDirectory(at: folder.appendingPathComponent("ppt/media"), withIntermediateDirectories: true)
    for (i, layer) in layers.enumerated() {
      let index = i + 2, filename = "image\(index).png"
      try png(layer.image).write(to: folder.appendingPathComponent("ppt/media/\(filename)"))
      entries.append(("image", "../media/" + filename))
      pictures += """
      <p:pic><p:nvPicPr><p:cNvPr id="\(index)" name="\(xml(layer.name))"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId\(index)"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="\(Int((Double(layer.x) * scale + dx).rounded()))" y="\(Int((Double(layer.y) * scale + dy).rounded()))"/><a:ext cx="\(max(1, Int((Double(layer.image.width) * scale).rounded())))" cy="\(max(1, Int((Double(layer.image.height) * scale).rounded())))"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>
      """
    }
    let type = "application/vnd.openxmlformats-officedocument.presentationml."
    let types = [("presentation.xml", "presentation.main"), ("slides/slide1.xml", "slide"), ("slideLayouts/slideLayout1.xml", "slideLayout"), ("slideMasters/slideMaster1.xml", "slideMaster")]
    let overrides = types.map { "<Override PartName=\"/ppt/\($0.0)\" ContentType=\"\(type)\($0.1)+xml\"/>" }.joined()
    try write("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/>\(overrides)<Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>")
    try write("_rels/.rels", rels([("officeDocument", "ppt/presentation.xml")]))
    try write("ppt/_rels/presentation.xml.rels", rels([("slide", "slides/slide1.xml"), ("slideMaster", "slideMasters/slideMaster1.xml")]))
    try write("ppt/presentation.xml", "<p:presentation \(ns)><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId2\"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/></p:sldIdLst><p:sldSz cx=\"\(sw)\" cy=\"\(sh)\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>")
    try write("ppt/slides/_rels/slide1.xml.rels", rels(entries))
    try write("ppt/slides/slide1.xml", "<p:sld \(ns)><p:cSld><p:spTree>\(rootGroup)\(pictures)</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>")
    try write("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels([("slideMaster", "../slideMasters/slideMaster1.xml")]))
    try write("ppt/slideLayouts/slideLayout1.xml", "<p:sldLayout \(ns) type=\"blank\" preserve=\"1\"><p:cSld name=\"Blank\"><p:spTree>\(rootGroup)</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>")
    try write("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels([("slideLayout", "../slideLayouts/slideLayout1.xml"), ("theme", "../theme/theme1.xml")]))
    let colors = "bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\""
    try write("ppt/slideMasters/slideMaster1.xml", "<p:sldMaster \(ns)><p:cSld><p:spTree>\(rootGroup)</p:spTree></p:cSld><p:clrMap \(colors)/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>")
    let palette = [("dk1", "000000"), ("lt1", "FFFFFF"), ("dk2", "20354A"), ("lt2", "EEF3F7"), ("accent1", "207390"), ("accent2", "4E83A2"), ("accent3", "FFD868"), ("accent4", "64758C"), ("accent5", "44685B"), ("accent6", "B84D5A"), ("hlink", "0563C1"), ("folHlink", "954F72")]
    let scheme = palette.map { "<a:\($0.0)><a:srgbClr val=\"\($0.1)\"/></a:\($0.0)>" }.joined()
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>", face = "<a:latin typeface=\"Arial\"/><a:ea typeface=\"PingFang SC\"/><a:cs typeface=\"Arial\"/>"
    try write("ppt/theme/theme1.xml", "<a:theme xmlns:a=\"\(draw)\" name=\"Airport Canvas\"><a:themeElements><a:clrScheme name=\"Airport Canvas\">\(scheme)</a:clrScheme><a:fontScheme name=\"Airport Canvas\"><a:majorFont>\(face)</a:majorFont><a:minorFont>\(face)</a:minorFont></a:fontScheme><a:fmtScheme name=\"Airport Canvas\"><a:fillStyleLst>\(String(repeating: fill, count: 3))</a:fillStyleLst><a:lnStyleLst>\(String(repeating: "<a:ln w=\"9525\">\(fill)</a:ln>", count: 3))</a:lnStyleLst><a:effectStyleLst>\(String(repeating: "<a:effectStyle><a:effectLst/></a:effectStyle>", count: 3))</a:effectStyleLst><a:bgFillStyleLst>\(String(repeating: fill, count: 3))</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>")
    try package(folder, to: url)
  }
}

extension AirportModel {
  func exportBundle(to url: URL, width: Int) throws {
    guard let canvas else { throw exportError("画布尚未就绪") }
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("airport-bundle-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let originalMode = mode
    defer { mode = originalMode; try? FileManager.default.removeItem(at: folder) }
    var manifest: [JSON] = []
    for viewMode in ViewMode.allCases {
      mode = viewMode
      for format in ["png", "pdf"] {
        try canvas.export(to: folder.appendingPathComponent("\(viewMode.rawValue).\(format)"), format: format, width: width, transparent: exportTransparent)
      }
      let result = request(["op": "svg", "mode": viewMode.rawValue, "hidden": Array(hidden), "transparent": exportTransparent]) as? JSON ?? [:]
      try Data((result["svg"] as? String ?? "").utf8).write(to: folder.appendingPathComponent("\(viewMode.rawValue).svg"))
      manifest.append(["mode": viewMode.rawValue, "files": ["png", "svg", "pdf"].map { "\(viewMode.rawValue).\($0)" }])
    }
    try Data(jsonText(projectForSaving()).utf8).write(to: folder.appendingPathComponent("Project.ACP"))
    try Data(jsonText(["application": "Airport Canvas macOS", "transparent": exportTransparent, "width": width, "modes": manifest]).utf8).write(to: folder.appendingPathComponent("manifest.json"))
    try Data("""
    Airport Canvas macOS multi-mode export
    edit: airport drawing; signs: markings; taxiways: colored network; lighting: schematic lights; chart: simulated chart.
    Each mode includes PNG, SVG and PDF. Project.ACP contains the editable source.
    PNG/PDF include visible reference images. SVG embeds visible reference images alongside vector objects.
    Lighting and chart views are for design and learning, not operational navigation.
    Source: https://github.com/Levi-Tan/Airport-Canvas-macOS — GPL-3.0-only.
    """.utf8).write(to: folder.appendingPathComponent("README.txt"))
    try LayeredWriter.package(folder, to: url)
  }
}
