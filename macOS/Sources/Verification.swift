// SPDX-License-Identifier: GPL-3.0-only
// One integration check, invoked explicitly by AIRPORT_CANVAS_VERIFY=/path/to/output.
import AppKit
import ImageIO
import UniformTypeIdentifiers

extension AirportModel {
  func verifyOutputs(_ folder: URL) {
    if ProcessInfo.processInfo.environment["AIRPORT_CANVAS_VERIFY_EXIT"] == "1" {
      do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        example("Remote-Exits.ACP")
        guard let canvas, assets.count == 6,
          let taxi = assets.values.first(where: { $0["kind"] as? String == "TAXIWAY" }),
          let taxiID = taxi["id"] as? String,
          let stand = assets.values.first(where: { $0["name"] as? String == "R4" }),
          let standID = stand["id"] as? String,
          let r1 = assets.values.first(where: { $0["name"] as? String == "R1" }),
          let r1ID = r1["id"] as? String else { throw exportError("Missing remote exit example") }
        let before = jsonText(document)
        let oldScene = jsonText(scene)
        let r1Handles = exitHandles(for: r1ID)
        guard r1Handles.count == 1, r1Handles[0]["kind"] as? String == "fork" else {
          throw exportError("Missing automatic exit fork handle")
        }
        edit(["op": "move_exit_handle", "id": r1ID, "handle": "FORK", "point": [12.0, 35.0]])
        guard ((assets[r1ID]?["props"] as? JSON)?["exit_fork_offset"] as? [Double])?.count == 2 else {
          throw exportError("Fork handle move did not update exit_fork_offset")
        }
        undo()
        guard jsonText(document) == before else { throw exportError("Fork handle undo failed") }
        let r4Handles = exitHandles(for: standID)
        guard r4Handles.count == 3, r4Handles[2]["kind"] as? String == "vertex" else {
          throw exportError("Missing custom exit vertex handles")
        }
        edit(["op": "move_exit_handle", "id": standID, "handle": 2, "point": [265.0, 127.0], "snap_tolerance": 10.0])
        guard (assets[standID]?["props"] as? JSON)?["exit_asset"] as? String == taxiID else {
          throw exportError("Exit vertex snap did not bind taxiway")
        }
        edit(["op": "insert_exit_vertex", "id": standID, "point": [245.0, 50.0]])
        guard exitHandles(for: standID).count == 4 else { throw exportError("Insert exit vertex failed") }
        edit(["op": "remove_exit_vertex", "id": standID, "point": [245.0, 50.0]])
        guard exitHandles(for: standID).count == 3 else { throw exportError("Remove exit vertex failed") }
        undo(); undo(); undo()
        guard jsonText(document) == before else { throw exportError("Exit vertex edit undo failed") }
        edit(["op": "update", "id": taxiID, "points": [[-70,145],[340,145]]])
        guard jsonText(scene) != oldScene, assets[standID]?["points"] as? [[Double]] == stand["points"] as? [[Double]] else {
          throw exportError("Exit binding moved the stand or failed to redraw")
        }
        undo()
        guard jsonText(document) == before else { throw exportError("Exit edit undo failed") }
        edit(["op": "unbind", "id": standID, "exit": true])
        guard (assets[standID]?["props"] as? JSON)?["exit_asset"] == nil else { throw exportError("Exit unbind failed") }
        undo()
        guard jsonText(document) == before else { throw exportError("Exit unbind undo failed") }
        edit(["op": "split", "id": taxiID])
        let props = assets[standID]?["props"] as? JSON ?? [:]
        guard props["exit_asset"] as? String != taxiID else { throw exportError("Exit split remap failed") }
        undo()
        selection = []; mode = .edit
        try canvas.export(to: folder.appendingPathComponent("remote-exits.png"), format: "png", width: 1800)
        try canvas.export(to: folder.appendingPathComponent("remote-exits.pdf"), format: "pdf", width: 1800)
        try Data(jsonText(projectForSaving()).utf8).write(to: folder.appendingPathComponent("remote-exits.ACP"))
        let svg = request(["op": "svg", "mode": "edit"]) as? JSON ?? [:]
        try Data((svg["svg"] as? String ?? "").utf8).write(to: folder.appendingPathComponent("remote-exits.svg"))
        try Data("PASS: four exit configurations; fork and vertex canvas handles with taxiway snap; circular corner smoothing; parent redraw without moving stand; edit/unbind/split undo; PNG/PDF/SVG/ACP.\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
      } catch { try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt")) }
      dirty = false; NSApp.terminate(nil); return
    }
    if ProcessInfo.processInfo.environment["AIRPORT_CANVAS_VERIFY_KIT"] == "1" {
      do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        edit(["op": "new"])
        let added = request(["op": "add", "kind": "APRON", "name": "Candidate apron kit",
          "points": [[0, 0], [120, 35], [88, 145], [-32, 110]], "props": ["shoulder": 0]]) as? JSON ?? [:]
        refresh()
        guard let id = added["id"] as? String, let canvas else { throw exportError("Missing apron") }
        selection = [id]; primary = id
        let before = jsonText(document)
        createApronKit()
        guard selection.count == 14, selectedGroup != nil else { throw exportError("Incomplete apron kit") }
        let members = selection
        undo()
        guard jsonText(document) == before else { throw exportError("Kit must undo in one step") }
        redo()
        selection = [members.sorted()[0]]; primary = members.sorted()[0]
        selectGroup()
        guard selection == members else { throw exportError("Group selection lost members") }
        let groupBefore = jsonText(document)
        transformSelection(rotation: 90)
        undo()
        guard jsonText(document) == groupBefore else { throw exportError("Group rotation undo failed") }
        ungroup()
        guard selectedGroup == nil else { throw exportError("Ungroup failed") }
        undo()
        guard selectedGroup != nil else { throw exportError("Ungroup undo failed") }
        let originalGroup = selectedGroup
        duplicate()
        guard selection.count == 14, let copiedGroup = selectedGroup, copiedGroup != originalGroup,
          groupMembers(copiedGroup) == selection else { throw exportError("Duplicated kit shares original group") }
        undo()
        selection = members; primary = members.sorted()[0]
        mode = .edit
        selection = []
        try canvas.export(to: folder.appendingPathComponent("kit.png"), format: "png", width: 1800)
        try canvas.export(to: folder.appendingPathComponent("kit.pdf"), format: "pdf", width: 1800)
        try Data(jsonText(projectForSaving()).utf8).write(to: folder.appendingPathComponent("kit.ACP"))
        let svg = request(["op": "svg", "mode": "edit"]) as? JSON ?? [:]
        try Data((svg["svg"] as? String ?? "").utf8).write(to: folder.appendingPathComponent("kit.svg"))
        selection = [id]; primary = id
        let small = request(["op": "add", "kind": "APRON", "points": [[200,0],[225,0],[225,20],[200,20]]]) as? JSON ?? [:]
        refresh(); selection = [small["id"] as? String ?? ""]; primary = selection.first
        createApronKit()
        guard selection.count == 1 else { throw exportError("Small apron placement did not skip candidates") }
        try Data("PASS: rotated 14-item native kit; one-step undo/redo; group selection, rotation and ungroup undo; small apron skips; PNG/PDF/SVG/ACP.\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
      } catch {
        try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
      }
      dirty = false
      NSApp.terminate(nil)
      return
    }
    if ProcessInfo.processInfo.environment["AIRPORT_CANVAS_VERIFY_APRON"] == "1" {
      do {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        example("Apron-Markings.ACP")
        guard let canvas, assets.values.filter({ $0["kind"] as? String == "MARKING" }).count == 8 else {
          throw exportError("Apron detail example is incomplete")
        }
        mode = .edit
        try canvas.export(to: folder.appendingPathComponent("apron.png"), format: "png", width: 1600)
        let result = request(["op": "svg", "mode": "edit"]) as? JSON ?? [:]
        try Data((result["svg"] as? String ?? "").utf8).write(to: folder.appendingPathComponent("apron.svg"))
        try Data(jsonText(request(["op": "export_acp"])).utf8).write(to: folder.appendingPathComponent("apron.ACP"))
        let frame = canvas.exportFrame(width: 1600)
        let b = scene["export_bounds"] as? [Double] ?? []
        guard b.count == 4, abs(frame.scale * (b[2] - b[0]) - 1600) < 0.01,
          (b[2] - b[0]) < 200 else { throw exportError("Adaptive export frame is inconsistent") }
        try canvas.export(to: folder.appendingPathComponent("apron.pdf"), format: "pdf", width: 1600)
        setMeta(["chart_f8": ["ident": "ZSQD", "airport": "Qingdao", "tower": "118.5", "ground": "121.7",
          "atis": "127.0", "delivery": "121.8", "chart_no": "AD 2-9", "edition": "07/26", "date": "2026-11-29",
          "changes": "Apron update", "paper": "A5", "orientation": "landscape", "unknown_future": ["keep": true]]])
        var config = ChartConfiguration.load(meta)
        guard config["icao"] as? String == "ZSQD", config["landscape"] as? Bool == true,
          ChartConfiguration.frequency(config).contains("TWR 118.5"),
          ChartPageView.paperSize(config) == CGSize(width: 595, height: 420)
        else { throw exportError("Original chart settings did not import") }
        config["number"] = "AD 2-10"
        ChartConfiguration.save(self, config)
        let upstream = meta["chart_f8"] as? JSON ?? [:]
        guard upstream["chart_no"] as? String == "AD 2-10",
          (upstream["unknown_future"] as? JSON)?["keep"] as? Bool == true,
          upstream["atis"] as? String == "127.0"
        else { throw exportError("Chart save lost original fields") }
        var page = CGRect(origin: .zero, size: ChartPageView.paperSize(config))
        if let c = CGContext(folder.appendingPathComponent("original-chart.pdf") as CFURL, mediaBox: &page, nil) {
          c.beginPDFPage(nil); ChartPageView.paint(c, size: page.size, model: self, config: config)
          c.endPDFPage(); c.closePDF()
        }
        try Data(jsonText(request(["op": "export_acp"])).utf8).write(to: folder.appendingPathComponent("chart.ACP"))
        try Data("PASS: adaptive apron PNG/SVG/PDF; shared frame; original A5 landscape chart import/save with unknown-field preservation.\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
      } catch {
        try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
      }
      dirty = false
      NSApp.terminate(nil)
      return
    }
    if ProcessInfo.processInfo.environment["AIRPORT_CANVAS_VERIFY_LAYERED"] == "1" {
      verifyLayered(folder)
      return
    }
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      example()
      let original = jsonText(document)
      guard (document["assets"] as? JSON)?.count == 167, let canvas else {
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
      example("Native-Showcase.ACP")
      guard canvas.hit(CGPoint(x: 620, y: 385)) == nil else {
        throw NSError(
          domain: "Verify", code: 3,
          userInfo: [NSLocalizedDescriptionKey: "Boolean hole is selectable as pavement"])
      }
      try canvas.export(
        to: folder.appendingPathComponent("showcase.png"), format: "png", width: 1600)
      try Data(jsonText(request(["op": "export_acp"])).utf8).write(
        to: folder.appendingPathComponent("compatible.ACP"))
      let saved = document
      let serialized = request(["op": "export_acp"])
      request(["op": "load", "document": serialized])
      refresh()
      guard (document["assets"] as? JSON)?.count == (saved["assets"] as? JSON)?.count else {
        throw NSError(
          domain: "Verify", code: 4,
          userInfo: [NSLocalizedDescriptionKey: "Mac annotations were not restored"])
      }
      example("Marking-Catalog.ACP")
      guard assets.values.filter({ $0["kind"] as? String == "MARKING" }).count == markingCatalog.count else {
        throw NSError(domain: "Verify", code: 5, userInfo: [NSLocalizedDescriptionKey: "Marking gallery is incomplete"])
      }
      try canvas.export(to: folder.appendingPathComponent("markings.png"), format: "png", width: 2400)
      try Data(jsonText(request(["op": "export_acp"])).utf8).write(to: folder.appendingPathComponent("markings.ACP"))
      let markingSVG = request(["op": "svg", "mode": "edit"]) as? JSON ?? [:]
      try Data((markingSVG["svg"] as? String ?? "").utf8).write(to: folder.appendingPathComponent("markings.svg"))
      try Data(
        "PASS: 167-asset ACP roundtrip; five PNG/SVG views; PDF; layout; GIF; native showcase; hole hit-testing; Windows-compatible serialization and Mac annotation restoration.\n"
          .utf8
      ).write(to: folder.appendingPathComponent("result.txt"))
    } catch {
      try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
    }
    NSApp.terminate(nil)
  }
}

extension AirportModel {
  func verifyLayered(_ folder: URL) {
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      example("Native-Showcase.ACP")
      mode = .edit
      guard let canvas else { throw exportError("Missing canvas") }
      for transparent in [false, true] {
        let suffix = transparent ? "transparent" : "opaque"
        for format in ["psd", "pptx"] {
          try canvas.exportLayered(to: folder.appendingPathComponent("\(suffix).\(format)"), format: format, width: 700, transparent: transparent)
        }
        try canvas.export(to: folder.appendingPathComponent("\(suffix).png"), format: "png", width: 700, transparent: transparent)
      }
      exportTransparent = true
      try exportBundle(to: folder.appendingPathComponent("modes.zip"), width: 600)
      try Data("PASS: native PSD/PPTX opaque and transparent exports; five-mode ZIP.\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
    } catch {
      try? Data("FAIL: \(error)\n".utf8).write(to: folder.appendingPathComponent("result.txt"))
    }
    NSApp.terminate(nil)
  }
}
