import AppKit
import ImageIO
import SwiftUI
import UniformTypeIdentifiers

// SPDX-License-Identifier: GPL-3.0-only

struct ChartLayoutView: View {
  @ObservedObject var model: AirportModel
  @State var config: JSON = [:]
  @State var revision = 0
  @State var saved = false
  func text(_ key: String, _ fallback: String = "") -> Binding<String> {
    Binding(
      get: { config[key] as? String ?? fallback },
      set: {
        config[key] = $0
        revision += 1
      })
  }
  func flag(_ key: String, _ fallback: Bool = true) -> Binding<Bool> {
    Binding(
      get: { config[key] as? Bool ?? fallback },
      set: {
        config[key] = $0
        revision += 1
      })
  }
  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Label(L("航图排版"), systemImage: "doc.richtext").font(.title2).bold()
        Spacer()
        Button(L("取消")) { model.showLayout = false }
        Button(L("保存排版")) {
          model.setMeta(["macos_chart_layout": config])
          model.showLayout = false
        }.buttonStyle(.borderedProminent)
      }.padding(20)
      Divider()
      HStack(spacing: 0) {
        ChartPreview(model: model, config: config, revision: revision).padding(30).background(
          Color(nsColor: .windowBackgroundColor))
        Divider()
        Form {
          Section(L("纸张与范围")) {
            Picker(L("纸张"), selection: text("paper", "A4")) {
              Text(L("A4")).tag("A4")
              Text(L("A3")).tag("A3")
              Text(L("Letter")).tag("Letter")
            }
            Toggle(L("横向"), isOn: flag("landscape", false))
            Button(L("使用当前画布范围")) {
              if let v = model.canvas {
                let a = v.world(.zero)
                let b = v.world(CGPoint(x: v.bounds.width, y: v.bounds.height))
                config["crop"] = [a.x, a.y, b.x, b.y]
                revision += 1
              }
            }
            Button(L("包含整个机场")) {
              config.removeValue(forKey: "crop")
              revision += 1
            }
            Text(config["crop"] == nil ? "范围：整个机场" : "范围：当前画布选区").font(.caption).foregroundStyle(
              .secondary)
          }
          Section(L("页眉")) {
            TextField(L("机场名称"), text: text("name", model.meta["name"] as? String ?? "AIRPORT"))
            TextField(L("机场代码"), text: text("icao", "XXXX"))
            TextField(L("航图标题"), text: text("title", "AERODROME CHART"))
            TextField(L("图号"), text: text("number", "AD 2-1"))
            TextField(L("生效日期"), text: text("effective", ""))
            TextField(L("频率"), text: text("frequency", "TWR 118.000 · GND 121.900"))
          }
          Section(L("图内元素")) {
            Toggle(L("指北针"), isOn: flag("north"))
            Toggle(L("比例尺"), isOn: flag("scale"))
            Toggle(L("图例"), isOn: flag("legend"))
            TextField(
              L("注记"), text: text("notes", "For simulation and educational use only."),
              axis: .vertical
            ).lineLimit(3...8)
            TextField(L("制图单位"), text: text("author", "Airport Canvas"))
          }
          Section(L("导出整页")) {
            Button(L("导出 PDF…")) { export("pdf") }
            Button(L("导出 PNG…")) { export("png") }
          }
        }.formStyle(.grouped).frame(width: 300)
      }
    }.frame(width: 1120, height: 800).onAppear {
      config = model.meta["macos_chart_layout"] as? JSON ?? [:]
    }
  }
  func export(_ format: String) {
    model.setMeta(["macos_chart_layout": config])
    let p = NSSavePanel()
    p.nameFieldStringValue = "\(config["icao"] as? String ?? "Airport")-chart.\(format)"
    p.allowedContentTypes = [UTType(filenameExtension: format) ?? .data]
    guard p.runModal() == .OK, let u = p.url else { return }
    let size = ChartPageView.paperSize(config)
    if format == "pdf" {
      var rect = CGRect(origin: .zero, size: size)
      if let c = CGContext(u as CFURL, mediaBox: &rect, nil) {
        c.beginPDFPage(nil)
        ChartPageView.paint(c, size: size, model: model, config: config)
        c.endPDFPage()
        c.closePDF()
      }
    } else {
      let w = Int(model.exportWidth)
      let h = Int(Double(w) * size.height / size.width)
      if let c = CGContext(
        data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      {
        c.scaleBy(x: Double(w) / size.width, y: Double(h) / size.height)
        ChartPageView.paint(c, size: size, model: model, config: config)
        if let image = c.makeImage(),
          let d = CGImageDestinationCreateWithURL(
            u as CFURL, UTType.png.identifier as CFString, 1, nil)
        {
          CGImageDestinationAddImage(d, image, nil)
          CGImageDestinationFinalize(d)
        }
      }
    }
    model.status = "已导出航图 \(u.lastPathComponent)"
  }
}
struct ChartPreview: NSViewRepresentable {
  let model: AirportModel
  let config: JSON
  let revision: Int
  func makeNSView(context: Context) -> ChartPageView { ChartPageView(model: model) }
  func updateNSView(_ view: ChartPageView, context: Context) {
    view.config = config
    view.needsDisplay = true
  }
}
final class ChartPageView: NSView {
  let model: AirportModel
  var config: JSON = [:]
  init(model: AirportModel) {
    self.model = model
    super.init(frame: .zero)
  }
  required init?(coder: NSCoder) { fatalError() }
  static func paperSize(_ config: JSON) -> CGSize {
    let paper = config["paper"] as? String ?? "A4"
    var size =
      paper == "A3"
      ? CGSize(width: 842, height: 1191)
      : paper == "Letter" ? CGSize(width: 612, height: 792) : CGSize(width: 595, height: 842)
    if config["landscape"] as? Bool == true {
      size = CGSize(width: size.height, height: size.width)
    }
    return size
  }
  override func draw(_ dirtyRect: NSRect) {
    guard let c = NSGraphicsContext.current?.cgContext else { return }
    let size = Self.paperSize(config)
    let scale = min(bounds.width / size.width, bounds.height / size.height)
    c.saveGState()
    c.translateBy(
      x: (bounds.width - size.width * scale) / 2, y: (bounds.height - size.height * scale) / 2)
    c.scaleBy(x: scale, y: scale)
    Self.paint(c, size: size, model: model, config: config)
    c.restoreGState()
  }
  static func paint(_ c: CGContext, size: CGSize, model: AirportModel, config: JSON) {
    let old = NSGraphicsContext.current
    NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
    defer { NSGraphicsContext.current = old }
    let page = CGRect(origin: .zero, size: size)
    c.setFillColor(NSColor.white.cgColor)
    c.fill(page)
    let margin: CGFloat = 28
    let chart = CGRect(x: margin, y: 110, width: size.width - 2 * margin, height: size.height - 210)
    func text(
      _ s: String, _ x: CGFloat, _ y: CGFloat, _ font: CGFloat = 10,
      _ weight: NSFont.Weight = .regular
    ) {
      (s as NSString).draw(
        at: CGPoint(x: x, y: y),
        withAttributes: [
          .font: NSFont.systemFont(ofSize: font, weight: weight), .foregroundColor: NSColor.black,
        ])
    }
    c.setStrokeColor(NSColor.black.cgColor)
    c.setLineWidth(0.7)
    c.stroke(CGRect(x: margin, y: 28, width: size.width - 2 * margin, height: size.height - 56))
    c.stroke(chart)
    text(config["title"] as? String ?? "AERODROME CHART", margin + 10, size.height - 52, 15, .bold)
    text(
      config["name"] as? String ?? (model.meta["name"] as? String ?? "AIRPORT"), margin + 10,
      size.height - 75, 12, .semibold)
    text(
      "\(config["icao"] as? String ?? "XXXX")  ·  \(config["number"] as? String ?? "AD 2-1")",
      size.width - 175, size.height - 73, 10, .bold)
    text(
      config["frequency"] as? String ?? "TWR 118.000 · GND 121.900", margin + 10, size.height - 93,
      9)
    let b =
      config["crop"] as? [Double] ?? model.scene["bounds"] as? [Double] ?? [-500, -500, 500, 500]
    let w = max(1, b[2] - b[0])
    let h = max(1, b[3] - b[1])
    let scale = min((chart.width - 30) / w, (chart.height - 30) / h)
    c.saveGState()
    c.clip(to: chart.insetBy(dx: 1, dy: 1))
    c.translateBy(x: chart.midX, y: chart.midY)
    c.scaleBy(x: scale, y: scale)
    c.translateBy(x: -(b[0] + b[2]) / 2, y: -(b[1] + b[3]) / 2)
    model.canvas?.renderItems(c, scene: model.scene)
    c.restoreGState()
    if config["north"] as? Bool != false {
      let x = chart.maxX - 30
      let y = chart.maxY - 55
      c.setStrokeColor(NSColor.black.cgColor)
      c.setLineWidth(1)
      c.move(to: CGPoint(x: x, y: y - 20))
      c.addLine(to: CGPoint(x: x, y: y + 20))
      c.strokePath()
      c.beginPath()
      c.move(to: CGPoint(x: x, y: y + 25))
      c.addLine(to: CGPoint(x: x - 4, y: y + 12))
      c.addLine(to: CGPoint(x: x + 4, y: y + 12))
      c.closePath()
      c.setFillColor(NSColor.black.cgColor)
      c.fillPath()
      text("N", x - 4, y + 29, 10, .bold)
      text(
        String(format: "VAR %.1f°", number(model.meta["magnetic_declination"])), x - 30, y - 34, 7)
    }
    if config["scale"] as? Bool != false {
      let metres = pow(10, floor(log10(90 / scale)))
      let length = metres * scale
      let x = chart.minX + 18
      let y = chart.minY + 20
      c.setStrokeColor(NSColor.black.cgColor)
      c.setLineWidth(1)
      c.move(to: CGPoint(x: x, y: y))
      c.addLine(to: CGPoint(x: x + length, y: y))
      c.strokePath()
      text("0", x, y + 4, 7)
      text("\(Int(metres)) m", x + length - 15, y + 4, 7)
    }
    if config["legend"] as? Bool != false {
      text("LEGEND", chart.minX + 18, chart.maxY - 22, 8, .bold)
      text("ARP  Airport reference point", chart.minX + 18, chart.maxY - 36, 7)
      text("HS    Hot spot", chart.minX + 18, chart.maxY - 48, 7)
    }
    let notes = config["notes"] as? String ?? "For simulation and educational use only."
    (notes as NSString).draw(
      in: CGRect(x: margin + 10, y: 52, width: size.width - 2 * margin - 20, height: 46),
      withAttributes: [.font: NSFont.systemFont(ofSize: 8), .foregroundColor: NSColor.black])
    text(config["author"] as? String ?? "Airport Canvas", margin + 10, 35, 8)
    text(config["effective"] as? String ?? "", size.width - 150, 35, 8)
  }
}
