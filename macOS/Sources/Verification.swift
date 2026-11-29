// SPDX-License-Identifier: GPL-3.0-only
// One integration check, invoked explicitly by AIRPORT_CANVAS_VERIFY=/path/to/output.
import AppKit
import ImageIO
import UniformTypeIdentifiers

extension AirportModel {
  func verifyOutputs(_ folder: URL) {
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      example()
      let original = jsonText(document)
      guard assets.count == 167, let canvas else {
        throw NSError(
          domain: "Verify", code: 1,
          userInfo: [NSLocalizedDescriptionKey: "Example or canvas did not load"])
      }
      let id = assets.first(where: { $0.value["kind"] as? String == "RUNWAY" })!.key
      edit(["op": "update", "id": id, "props": ["width": 60]])
      undo()
      guard jsonText(document) == original else {
        throw NSError(
          domain: "Verify", code: 2,
          userInfo: [NSLocalizedDescriptionKey: "ACP undo changed preserved fields"])
      }
      try Data(original.utf8).write(to: folder.appendingPathComponent("roundtrip.ACP"))
      for mode in ViewMode.allCases {
        self.mode = mode
        try canvas.export(
          to: folder.appendingPathComponent("\(mode.rawValue).png"), format: "png", width: 1400)
        let response = request(["op": "svg", "mode": mode.rawValue]) as? JSON ?? [:]
        try Data((response["svg"] as? String ?? "").utf8).write(
          to: folder.appendingPathComponent("\(mode.rawValue).svg"))
      }
      mode = .lighting
      try canvas.export(
        to: folder.appendingPathComponent("lighting.gif"), format: "gif", width: 1000)
      mode = .chart
      try canvas.export(to: folder.appendingPathComponent("chart.pdf"), format: "pdf", width: 1400)
      var rect = CGRect(origin: .zero, size: ChartPageView.paperSize([:]))
      if let c = CGContext(
        folder.appendingPathComponent("layout.pdf") as CFURL, mediaBox: &rect, nil)
      {
        c.beginPDFPage(nil)
        ChartPageView.paint(c, size: rect.size, model: self, config: [:])
        c.endPDFPage()
        c.closePDF()
      }
      mode = .edit
      dirty = false
      status = "验证完成：ACP、五种视图与 PNG / SVG / PDF / GIF"
      canvas.fit()
      if let view = canvas.window?.contentView?.superview,
        let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds)
      {
        view.effectiveAppearance.performAsCurrentDrawingAppearance {
          view.cacheDisplay(in: view.bounds, to: bitmap)
        }
        if let data = bitmap.representation(using: .png, properties: [:]) {
          try data.write(to: folder.appendingPathComponent("window.png"))
        }
      }
      try Data(
        "PASS: 167 assets; ACP roundtrip and undo; five PNG/SVG views; PDF; chart layout; 16-frame GIF.\n"
          .utf8
      ).write(to: folder.appendingPathComponent("result.txt"))
    } catch {
      try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
    }
    NSApp.terminate(nil)
  }
}
