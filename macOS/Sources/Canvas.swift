import AppKit

// SPDX-License-Identifier: GPL-3.0-only
import ImageIO

import SwiftUI

import UniformTypeIdentifiers

struct CanvasHost: NSViewRepresentable {
  @ObservedObject var model: AirportModel
  func makeNSView(context: Context) -> AirportCanvasView {
    let v = AirportCanvasView(model: model)
    model.canvas = v
    return v
  }
  func updateNSView(_ v: AirportCanvasView, context: Context) { v.synchronize() }
}
final class AirportCanvasView: NSView {
  let model: AirportModel
  var scale: CGFloat = 0.22
  var center = CGPoint.zero
  var lastFit = -1
  var lastZoom = 0
  var mouseWorld = CGPoint.zero
  var startWorld: CGPoint?
  var startView: CGPoint?
  var panning = false
  var spaceDown = false
  var nodeIndex: Int?
  var handleKey: String?
  var exitHandle: Any?
  var exitSnapPoint: CGPoint?
  var originals: [String: JSON] = [:]
  var dragDelta = CGPoint.zero
  var didDrag = false
  var tracking: NSTrackingArea?
  var cachedBitmaps: [String: NSImage] = [:]
  var timer: Timer?
  var contextWorld = CGPoint.zero
  init(model: AirportModel) {
    self.model = model
    super.init(frame: .zero)
    wantsLayer = true
    timer = Timer.scheduledTimer(withTimeInterval: 0.16, repeats: true) { [weak self] _ in
      guard let self else { return }
      if self.model.animate && self.model.mode == .lighting { self.needsDisplay = true }
    }
  }
  required init?(coder: NSCoder) { fatalError() }
  deinit { timer?.invalidate() }
  override var acceptsFirstResponder: Bool { true }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    window?.acceptsMouseMovedEvents = true
  }
  override func updateTrackingAreas() {
    if let tracking { removeTrackingArea(tracking) }
    tracking = NSTrackingArea(
      rect: .zero, options: [.activeInKeyWindow, .mouseMoved, .inVisibleRect], owner: self,
      userInfo: nil)
    addTrackingArea(tracking!)
    super.updateTrackingAreas()
  }
  func synchronize() {
    if lastFit != model.fitToken && bounds.width > 0 {
      lastFit = model.fitToken
      fit()
    }
    if lastZoom != model.zoomAction {
      let d = model.zoomAction - lastZoom
      scale *= pow(1.25, Double(d))
      lastZoom = model.zoomAction
      model.zoom = scale
    }
    needsDisplay = true
  }
  override func layout() {
    super.layout()
    if lastFit == -1 && bounds.width > 0 { synchronize() }
  }
  func fit() {
    let b = model.scene["bounds"] as? [Double] ?? [-500, -500, 500, 500]
    center = CGPoint(x: (b[0] + b[2]) / 2, y: (b[1] + b[3]) / 2)
    scale = min(
      bounds.width / CGFloat(b[2] - b[0] + 250), bounds.height / CGFloat(b[3] - b[1] + 250))
    model.zoom = scale
    needsDisplay = true
  }
  func world(_ p: CGPoint) -> CGPoint {
    CGPoint(x: (p.x - bounds.midX) / scale + center.x, y: (p.y - bounds.midY) / scale + center.y)
  }
  func screen(_ p: CGPoint) -> CGPoint {
    CGPoint(x: (p.x - center.x) * scale + bounds.midX, y: (p.y - center.y) * scale + bounds.midY)
  }
  func snapped(_ q: CGPoint, shift: Bool = false) -> CGPoint {
    guard model.snap else { return q }
    var best = q
    var distance: CGFloat = 10 / scale
    for a in model.assets.values {
      if let id = a["id"] as? String, originals[id] != nil { continue }
      for p in points(a["points"]) {
        let d = hypot(p.x - q.x, p.y - q.y)
        if d < distance {
          distance = d
          best = p
        }
      }
    }
    if distance < 10 / scale { return best }
    if let axis = model.axis(at: q, tolerance: 10 / scale, exclude: Array(originals.keys)),
      let value = axis["point"]
    {
      return point(value)
    }
    let step = max(0.01, model.snapStep)
    return CGPoint(x: (q.x / step).rounded() * step, y: (q.y / step).rounded() * step)
  }
  func constrain(_ p: CGPoint, event: NSEvent) -> CGPoint {
    guard event.modifierFlags.contains(.shift), let last = model.draft.last else { return p }
    let angle = atan2(p.y - last.y, p.x - last.x)
    let a = (angle / (.pi / 4)).rounded() * (.pi / 4)
    let d = hypot(p.x - last.x, p.y - last.y)
    return CGPoint(x: last.x + cos(a) * d, y: last.y + sin(a) * d)
  }
  func transform(_ c: CGContext, size: CGSize, center: CGPoint, scale: CGFloat) {
    c.translateBy(x: size.width / 2, y: size.height / 2)
    c.scaleBy(x: scale, y: scale)
    c.translateBy(x: -center.x, y: -center.y)
  }
  override func draw(_ dirtyRect: NSRect) {
    guard let c = NSGraphicsContext.current?.cgContext else { return }
    NSColor(hex: model.scene["background"] as? String ?? "#e9ece9").setFill()
    bounds.fill()
    c.saveGState()
    transform(c, size: bounds.size, center: center, scale: scale)
    if model.grid && model.mode != .chart { drawGrid(c) }
    drawBitmaps(c)
    renderItems(c, scene: model.scene, animation: model.mode == .lighting && model.animate)
    drawSelection(c)
    if !model.draft.isEmpty {
      let path = CGMutablePath()
      path.addLines(between: model.draft + [mouseWorld])
      c.addPath(path)
      c.setStrokeColor(NSColor.controlAccentColor.cgColor)
      c.setLineWidth(2 / scale)
      c.setLineDash(phase: 0, lengths: [6 / scale, 4 / scale])
      c.strokePath()
      c.setLineDash(phase: 0, lengths: [])
      for p in model.draft {
        c.setFillColor(NSColor.controlAccentColor.cgColor)
        c.fillEllipse(
          in: CGRect(x: p.x - 3 / scale, y: p.y - 3 / scale, width: 6 / scale, height: 6 / scale))
      }
    }
    c.restoreGState()
    drawScale(c)
  }
  func drawGrid(_ c: CGContext) {
    let step = pow(10, floor(log10(70 / scale)))
    let a = world(.zero)
    let b = world(CGPoint(x: bounds.width, y: bounds.height))
    c.setStrokeColor(NSColor.gray.withAlphaComponent(model.mode == .lighting ? 0.15 : 0.13).cgColor)
    c.setLineWidth(0.5 / scale)
    let path = CGMutablePath()
    for i in Int(floor(a.x / step))...Int(ceil(b.x / step)) {
      let x = Double(i) * step
      path.move(to: CGPoint(x: x, y: a.y))
      path.addLine(to: CGPoint(x: x, y: b.y))
    }
    for i in Int(floor(a.y / step))...Int(ceil(b.y / step)) {
      let y = Double(i) * step
      path.move(to: CGPoint(x: a.x, y: y))
      path.addLine(to: CGPoint(x: b.x, y: y))
    }
    c.addPath(path)
    c.strokePath()
  }
  func drawScale(_ c: CGContext) {
    let metres = pow(10, floor(log10(120 / scale)))
    let length = metres * scale
    let color = NSColor(hex: model.mode == .lighting ? "#b5c4d8" : "#52616c")
    c.setStrokeColor(color.cgColor)
    c.setLineWidth(1.5)
    c.move(to: CGPoint(x: 24, y: 26))
    c.addLine(to: CGPoint(x: 24 + length, y: 26))
    c.move(to: CGPoint(x: 24, y: 22))
    c.addLine(to: CGPoint(x: 24, y: 30))
    c.move(to: CGPoint(x: 24 + length, y: 22))
    c.addLine(to: CGPoint(x: 24 + length, y: 30))
    c.strokePath()
    ("\(Int(metres)) m" as NSString).draw(
      at: CGPoint(x: 24, y: 34),
      withAttributes: [
        .font: NSFont.monospacedDigitSystemFont(ofSize: 10, weight: .medium),
        .foregroundColor: color,
      ])
  }
  func drawBitmaps(_ c: CGContext) {
    for layer in model.bitmapLayers {
      guard layer["hidden"] as? Bool != true, let data = layer["data"] as? String else { continue }
      let id = layer["id"] as? String ?? data.prefix(40).description
      let image = cachedBitmaps[id] ?? Data(base64Encoded: data).flatMap { NSImage(data: $0) }
      guard let image else { continue }
      cachedBitmaps[id] = image
      let width = number(layer["width"], 1000)
      let height = number(layer["height"], 1000)
      c.saveGState()
      c.translateBy(x: number(layer["x"]) + width / 2, y: number(layer["y"]) + height / 2)
      c.rotate(by: number(layer["rotation"]) * .pi / 180)
      let rect = NSRect(x: -width / 2, y: -height / 2, width: width, height: height)
      image.draw(
        in: rect, from: .zero, operation: .sourceOver, fraction: number(layer["opacity"], 0.5))
      c.restoreGState()
    }
  }
  func renderItems(_ c: CGContext, scene: JSON, animation: Bool = false) {
    for item in scene["items"] as? [JSON] ?? [] {
      let type = item["type"] as? String ?? ""
      let id = item["id"] as? String ?? ""
      c.saveGState()
      if originals[id] != nil && didDrag && nodeIndex == nil && exitHandle == nil {
        c.translateBy(x: dragDelta.x, y: dragDelta.y)
      }
      let fill = NSColor(hex: item["fill"] as? String ?? "none")
      let stroke = NSColor(hex: item["stroke"] as? String ?? "none")
      c.setFillColor(fill.cgColor)
      c.setStrokeColor(stroke.cgColor)
      c.setLineWidth(number(item["width"], 1))
      c.setLineJoin(.round)
      c.setLineCap(.butt)
      c.setLineDash(phase: 0, lengths: (item["dash"] as? [Double] ?? []).map { CGFloat($0) })
      switch type {
      case "path", "polygon":
        if let rings = item["rings"] as? [[[Double]]] {
          c.beginPath()
          for ring in rings {
            let ps = points(ring)
            if let first = ps.first {
              c.move(to: first)
              for p in ps.dropFirst() { c.addLine(to: p) }
              c.closePath()
            }
          }
          c.drawPath(using: .eoFillStroke)
          c.restoreGState()
          continue
        }
        let ps = points(item["points"])
        if let first = ps.first {
          c.beginPath()
          c.move(to: first)
          for p in ps.dropFirst() { c.addLine(to: p) }
          if type == "polygon" {
            c.closePath()
            c.drawPath(using: .fillStroke)
          } else {
            c.strokePath()
          }
        }
      case "circle":
        let p = point(item["point"] ?? [0, 0])
        let r = number(item["radius"], 1)
        if animation {
          let phase = Date.timeIntervalSinceReferenceDate * 5 + p.x / 100 + p.y / 100
          c.setAlpha(0.65 + 0.35 * abs(sin(phase)))
        }
        c.fillEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
      case "text":
        let p = point(item["point"] ?? [0, 0])
        c.translateBy(x: p.x, y: p.y)
        c.rotate(by: number(item["angle"]) * .pi / 180)
        let text = NSAttributedString(
          string: item["text"] as? String ?? "",
          attributes: [
            .font: NSFont.systemFont(ofSize: number(item["size"], 10), weight: .semibold),
            .foregroundColor: fill,
          ])
        let size = text.size()
        if let width = item["text_width"] as? Double, size.width > 0, size.height > 0 {
          c.scaleBy(x: width / size.width, y: number(item["text_height"], number(item["size"], 10)) / size.height)
        }
        text.draw(at: CGPoint(x: -size.width / 2, y: -size.height / 2))
      default: break
      }
      c.restoreGState()
    }
  }
  func drawSelection(_ c: CGContext) {
    for id in model.selection {
      guard let a = model.assets[id] else { continue }
      var ps = points(a["points"])
      if originals[id] != nil && didDrag {
        if handleKey != nil || exitHandle != nil {
        } else if let index = nodeIndex, index < ps.count {
          ps[index] = mouseWorld
        } else {
          ps = ps.map { CGPoint(x: $0.x + dragDelta.x, y: $0.y + dragDelta.y) }
        }
      }
      guard let first = ps.first else { continue }
      c.setStrokeColor(NSColor.controlAccentColor.cgColor)
      c.setFillColor(NSColor.white.cgColor)
      c.setLineWidth(1.5 / scale)
      c.setLineDash(phase: 0, lengths: [5 / scale, 3 / scale])
      let props = a["props"] as? JSON ?? [:]
      let margin = max(number(props["width"], 4) / 2, 6 / scale)
      let xs = ps.map(\.x)
      let ys = ps.map(\.y)
      let rect = CGRect(
        x: (xs.min() ?? first.x) - margin, y: (ys.min() ?? first.y) - margin,
        width: (xs.max() ?? first.x) - (xs.min() ?? first.x) + 2 * margin,
        height: (ys.max() ?? first.y) - (ys.min() ?? first.y) + 2 * margin)
      c.stroke(rect)
      c.setLineDash(phase: 0, lengths: [])
      if model.tool == "nodes" {
        if let nodes = a["curve_nodes"] as? [JSON] {
          for (i, node) in nodes.enumerated() {
            let p = point(node["p"] ?? [0, 0])
            for key in ["incoming", "outgoing"] {
              var q = point(node[key] ?? [p.x, p.y])
              if i == nodeIndex && handleKey == key && didDrag { q = mouseWorld }
              if hypot(q.x - p.x, q.y - p.y) > 2 / scale {
                c.move(to: p)
                c.addLine(to: q)
                c.strokePath()
                let r = 3 / scale
                c.fillEllipse(in: CGRect(x: q.x - r, y: q.y - r, width: r * 2, height: r * 2))
                c.strokeEllipse(in: CGRect(x: q.x - r, y: q.y - r, width: r * 2, height: r * 2))
              }
            }
          }
        }
        for p in ps {
          let r = 4 / scale
          c.fillEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
          c.strokeEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
        }
        let exitHandles = model.exitHandles(for: id)
        if !exitHandles.isEmpty {
          let activePreview = exitSnapPoint ?? mouseWorld
          var previewPoints: [CGPoint] = []
          for h in exitHandles {
            var q = point(h["point"] ?? [0, 0])
            if originals[id] != nil && didDrag {
              if h["kind"] as? String == "fork", exitHandle as? String == "FORK" {
                q = activePreview
              } else if let idx = h["index"] as? Int, exitHandle as? Int == idx {
                q = activePreview
              }
            }
            previewPoints.append(q)
          }
          c.saveGState()
          c.setStrokeColor(NSColor(hex: "#008da5").cgColor)
          c.setFillColor(NSColor.white.cgColor)
          if originals[id] != nil && didDrag && exitHandle != nil, let stop = ps.last {
            c.setLineWidth(1.5 / scale)
            c.setLineDash(phase: 0, lengths: [5 / scale, 3 / scale])
            let path = CGMutablePath()
            path.addLines(between: [stop] + previewPoints)
            c.addPath(path)
            c.strokePath()
            c.setLineDash(phase: 0, lengths: [])
          }
          c.setLineWidth(1.8 / scale)
          let r = 4 / scale
          for q in previewPoints {
            let box = CGRect(x: q.x - r, y: q.y - r, width: r * 2, height: r * 2)
            c.fill(box)
            c.stroke(box)
          }
          if originals[id] != nil && didDrag, let snap = exitSnapPoint {
            c.setStrokeColor(NSColor(hex: "#35bbd3").cgColor)
            c.setLineWidth(2 / scale)
            let sr = 6 / scale
            c.strokeEllipse(in: CGRect(x: snap.x - sr, y: snap.y - sr, width: sr * 2, height: sr * 2))
          }
          c.restoreGState()
        }
      }
    }
  }
  func distance(_ p: CGPoint, _ a: CGPoint, _ b: CGPoint) -> CGFloat {
    let dx = b.x - a.x
    let dy = b.y - a.y
    let length = dx * dx + dy * dy
    if length < 0.001 { return hypot(p.x - a.x, p.y - a.y) }
    let t = max(0, min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / length))
    return hypot(p.x - a.x - t * dx, p.y - a.y - t * dy)
  }
  func hit(_ p: CGPoint) -> String? {
    let items = model.scene["items"] as? [JSON] ?? []
    for i in items.reversed() {
      guard let id = i["id"] as? String, model.assets[id] != nil else { continue }
      let type = i["type"] as? String ?? ""
      let ps = points(i["points"])
      if type == "polygon", let first = ps.first {
        let path = CGMutablePath()
        if let rings = i["rings"] as? [[[Double]]] {
          for ring in rings {
            let ps = points(ring)
            if let first = ps.first {
              path.move(to: first)
              for q in ps.dropFirst() { path.addLine(to: q) }
              path.closeSubpath()
            }
          }
        } else {
          path.move(to: first)
          for q in ps.dropFirst() { path.addLine(to: q) }
          path.closeSubpath()
        }
        if path.contains(p, using: .evenOdd) { return id }
      }
      if type == "path" {
        let tolerance = max(6 / scale, number(i["width"]) / 2)
        for (a, b) in zip(ps, ps.dropFirst()) { if distance(p, a, b) < tolerance { return id } }
      }
      if type == "text" || type == "circle" {
        let q = point(i["point"] ?? [0, 0])
        if hypot(p.x - q.x, p.y - q.y) < max(8 / scale, number(i["size"], number(i["radius"], 5))) {
          return id
        }
      }
    }
    return nil
  }
  override func mouseMoved(with e: NSEvent) {
    mouseWorld = constrain(snapped(world(convert(e.locationInWindow, from: nil))), event: e)
    model.cursor = mouseWorld
    if !model.draft.isEmpty { needsDisplay = true }
  }
  override func mouseDown(with e: NSEvent) {
    window?.makeFirstResponder(self)
    let v = convert(e.locationInWindow, from: nil)
    let raw = world(v)
    startView = v
    startWorld = raw
    didDrag = false
    nodeIndex = nil
    handleKey = nil
    exitHandle = nil
    exitSnapPoint = nil
    dragDelta = .zero
    if spaceDown || e.modifierFlags.contains(.option) {
      panning = true
      return
    }
    if model.tool == "bind" {
      if let child = model.bindingChild,
        let axis = model.axis(at: raw, tolerance: 15 / scale, taxiOnly: model.bindingExit),
        let id = axis["id"] as? String
      {
        model.edit(["op": "bind", "id": child, "parent": id, "exit": model.bindingExit, "station": axis["station"] ?? 0])
        model.tool = "select"
        model.bindingChild = nil
      }
      return
    }
    if model.tool == "connect" {
      guard let axis = model.axis(at: raw, tolerance: 15 / scale), let id = axis["id"] as? String,
        let value = axis["point"]
      else { return }
      let p = point(value)
      if let start = model.connectionStart {
        model.edit([
          "op": "connect", "from": start.id, "to": id,
          "from_point": [start.point.x, start.point.y], "to_point": [p.x, p.y],
        ])
        model.connectionStart = nil
        model.draft = []
      } else {
        model.connectionStart = (id, p)
        model.draft = [p]
        model.status = L("点击目标路线中线以建立连接")
      }
      needsDisplay = true
      return
    }
    if model.tool != "select" && model.tool != "nodes" {
      let p = constrain(snapped(raw), event: e)
      if e.clickCount > 1 {
        if let last = model.draft.last, hypot(last.x - p.x, last.y - p.y) < 1 / scale {
          model.draft.removeLast()
        }
        model.add(points: model.draft + [p])
        return
      }
      model.draft.append(p)
      if model.drawingMinimum == 1 {
        model.add(points: model.draft)
      }
      needsDisplay = true
      return
    }
    if model.tool == "nodes", let id = model.selection.first, let a = model.assets[id] {
      for h in model.exitHandles(for: id) {
        let q = point(h["point"] ?? [0, 0])
        if hypot(q.x - raw.x, q.y - raw.y) < 9 / scale {
          if h["kind"] as? String == "fork" {
            exitHandle = "FORK"
          } else if let idx = h["index"] as? Int {
            exitHandle = idx
          } else {
            continue
          }
          originals = [id: a]
          return
        }
      }
      if let nodes = a["curve_nodes"] as? [JSON] {
        for (i, node) in nodes.enumerated() {
          let p = point(node["p"] ?? [0, 0])
          for key in ["incoming", "outgoing"] {
            let q = point(node[key] ?? [p.x, p.y])
            if hypot(q.x - p.x, q.y - p.y) > 3 / scale
              && hypot(q.x - raw.x, q.y - raw.y) < 8 / scale
            {
              nodeIndex = i
              handleKey = key
              originals = [id: a]
              return
            }
          }
        }
      }
      let ps = points(a["points"])
      if let i = ps.indices.first(where: { hypot(ps[$0].x - raw.x, ps[$0].y - raw.y) < 9 / scale })
      {
        nodeIndex = i
        originals = [id: a]
        return
      }
    }
    if let id = hit(raw) {
      if e.modifierFlags.contains(.shift) {
        if model.selection.contains(id) {
          model.selection.remove(id)
        } else {
          model.selection.insert(id)
        }
      } else if !model.selection.contains(id) {
        if let a = model.assets[id], let props = a["props"] as? JSON,
          let group = props["apron_boolean_group20_18"] as? String,
          let groups = model.document["groups"] as? [String: JSON],
          let members = groups[group]?["members"] as? [String]
        {
          model.selection = Set(members)
        } else {
          model.selection = [id]
        }
      }
      model.primary = id
      originals = Dictionary(
        uniqueKeysWithValues: model.selection.compactMap { id in model.assets[id].map { (id, $0) } }
      )
    } else {
      if !e.modifierFlags.contains(.shift) { model.selection = [] }
      originals = [:]
    }
    needsDisplay = true
  }
  override func mouseDragged(with e: NSEvent) {
    let v = convert(e.locationInWindow, from: nil)
    guard let startView, let startWorld else { return }
    if panning {
      let delta = CGPoint(x: (v.x - startView.x) / scale, y: (v.y - startView.y) / scale)
      center.x -= delta.x
      center.y -= delta.y
      self.startView = v
      needsDisplay = true
      return
    }
    guard model.tool == "select" || model.tool == "nodes" else { return }
    didDrag = hypot(v.x - startView.x, v.y - startView.y) > 3
    if !didDrag { return }
    let raw = world(v)
    if let handle = exitHandle {
      if let idx = handle as? Int, let id = originals.keys.first {
        let handles = model.exitHandles(for: id)
        if idx == handles.count - 1 && handles[idx]["kind"] as? String == "vertex",
          let axis = model.axis(at: raw, tolerance: 10 / scale, exclude: Array(originals.keys), taxiOnly: true),
          let value = axis["point"]
        {
          let snappedPoint = point(value)
          exitSnapPoint = snappedPoint
          mouseWorld = snappedPoint
          dragDelta = CGPoint(x: snappedPoint.x - startWorld.x, y: snappedPoint.y - startWorld.y)
          needsDisplay = true
          return
        }
      }
      exitSnapPoint = nil
      let q = snapped(raw)
      mouseWorld = q
      dragDelta = CGPoint(x: q.x - startWorld.x, y: q.y - startWorld.y)
      needsDisplay = true
      return
    }
    let q = snapped(raw)
    mouseWorld = q
    dragDelta = CGPoint(x: q.x - startWorld.x, y: q.y - startWorld.y)
    needsDisplay = true
  }
  override func mouseUp(with e: NSEvent) {
    defer {
      panning = false
      startView = nil
      startWorld = nil
      originals = [:]
      didDrag = false
      nodeIndex = nil
      handleKey = nil
      exitHandle = nil
      exitSnapPoint = nil
      needsDisplay = true
    }
    guard didDrag, !panning else { return }
    if let handle = exitHandle, let id = originals.keys.first {
      let target = exitSnapPoint ?? mouseWorld
      model.edit([
        "op": "move_exit_handle", "id": id, "handle": handle,
        "point": [Double(target.x), Double(target.y)], "snap_tolerance": Double(10 / scale),
      ])
      return
    }
    var changed: [JSON] = []
    for (_, var a) in originals {
      var ps = points(a["points"])
      if let i = nodeIndex, i < ps.count {
        if var nodes = a["curve_nodes"] as? [JSON], i < nodes.count {
          if let key = handleKey {
            nodes[i][key] = [mouseWorld.x, mouseWorld.y]
            if nodes[i]["smooth"] as? Bool == true {
              let p = point(nodes[i]["p"] ?? [0, 0])
              let opposite = key == "incoming" ? "outgoing" : "incoming"
              let old = point(nodes[i][opposite] ?? [p.x, p.y])
              let length = hypot(old.x - p.x, old.y - p.y)
              let d = max(0.001, hypot(mouseWorld.x - p.x, mouseWorld.y - p.y))
              nodes[i][opposite] = [
                p.x - (mouseWorld.x - p.x) * length / d, p.y - (mouseWorld.y - p.y) * length / d,
              ]
            }
          } else {
            let dx = mouseWorld.x - ps[i].x
            let dy = mouseWorld.y - ps[i].y
            ps[i] = mouseWorld
            for key in ["p", "incoming", "outgoing"] {
              let p = point(nodes[i][key] ?? [0, 0])
              nodes[i][key] = [p.x + dx, p.y + dy]
            }
            a.removeValue(forKey: "design_vertices")
          }
          a["curve_nodes"] = nodes
        } else {
          ps[i] = mouseWorld
          a.removeValue(forKey: "design_vertices")
        }
      } else {
        ps = ps.map { CGPoint(x: $0.x + dragDelta.x, y: $0.y + dragDelta.y) }
        if var nodes = a["curve_nodes"] as? [JSON] {
          for i in nodes.indices {
            for key in ["p", "incoming", "outgoing"] {
              let p = point(nodes[i][key] ?? [0, 0])
              nodes[i][key] = [p.x + dragDelta.x, p.y + dragDelta.y]
            }
          }
          a["curve_nodes"] = nodes
        }
        if a["design_vertices"] != nil {
          a["design_vertices"] = pairs(
            points(a["design_vertices"]).map {
              CGPoint(x: $0.x + dragDelta.x, y: $0.y + dragDelta.y)
            })
        }
      }
      a["points"] = pairs(ps)
      changed.append(a)
    }
    model.edit(["op": "apply_assets", "assets": changed])
  }
  override func otherMouseDown(with e: NSEvent) {
    startView = convert(e.locationInWindow, from: nil)
    startWorld = world(startView!)
    panning = true
  }
  override func otherMouseDragged(with e: NSEvent) { mouseDragged(with: e) }
  override func otherMouseUp(with e: NSEvent) {
    panning = false
    startView = nil
  }
  override func rightMouseDown(with e: NSEvent) {
    if model.tool == "connect" || model.tool == "bind" {
      model.connectionStart = nil
      model.bindingChild = nil
      model.draft = []
      model.tool = "select"
      return
    }
    if model.draft.isEmpty, !model.selection.isEmpty {
      contextWorld = world(convert(e.locationInWindow, from: nil))
      let menu = NSMenu()
      if model.tool == "nodes" {
        menu.addItem(withTitle: L("插入节点"), action: #selector(insertVertex), keyEquivalent: "")
          .target = self
        menu.addItem(withTitle: L("删除最近节点"), action: #selector(removeVertex), keyEquivalent: "")
          .target = self
        menu.addItem(withTitle: L("平滑曲线"), action: #selector(smoothVertices), keyEquivalent: "")
          .target = self
        if let id = model.selection.first,
          model.exitHandles(for: id).contains(where: { $0["kind"] as? String == "vertex" })
        {
          menu.addItem(.separator())
          menu.addItem(withTitle: L("插入引出线节点"), action: #selector(insertExitVertex), keyEquivalent: "")
            .target = self
          menu.addItem(withTitle: L("删除最近引出线节点"), action: #selector(removeExitVertex), keyEquivalent: "")
            .target = self
        }
        menu.addItem(.separator())
      }
      menu.addItem(withTitle: L("创建副本"), action: #selector(duplicateObject), keyEquivalent: "")
        .target = self
      menu.addItem(withTitle: L("删除"), action: #selector(deleteObject), keyEquivalent: "").target =
        self
      NSMenu.popUpContextMenu(menu, with: e, for: self)
      return
    }
    model.draft = []
    needsDisplay = true
  }
  @objc func duplicateObject() { model.duplicate() }
  @objc func deleteObject() { model.deleteSelection() }
  @objc func insertExitVertex() {
    guard let id = model.selection.first else { return }
    let p = snapped(contextWorld)
    model.edit(["op": "insert_exit_vertex", "id": id, "point": [Double(p.x), Double(p.y)]])
  }
  @objc func removeExitVertex() {
    guard let id = model.selection.first else { return }
    model.edit(["op": "remove_exit_vertex", "id": id, "point": [Double(contextWorld.x), Double(contextWorld.y)]])
  }
  @objc func insertVertex() {
    guard let id = model.selection.first, let asset = model.assets[id],
      asset["kind"] as? String != "RUNWAY"
    else { return }
    var ps = points(asset["points"])
    guard ps.count > 1 else { return }
    let index =
      (0..<(ps.count - 1)).min {
        distance(contextWorld, ps[$0], ps[$0 + 1]) < distance(contextWorld, ps[$1], ps[$1 + 1])
      } ?? 0
    ps.insert(snapped(contextWorld), at: index + 1)
    model.edit(["op": "update", "id": id, "points": pairs(ps)])
  }
  @objc func removeVertex() {
    guard let id = model.selection.first, let asset = model.assets[id] else { return }
    var ps = points(asset["points"])
    let minimum =
      ["APRON", "BUILDING", "TERMINAL", "HOTSPOT"].contains(asset["kind"] as? String ?? "") ? 3 : 2
    guard ps.count > minimum else { return }
    if let index = ps.indices.min(by: {
      hypot(ps[$0].x - contextWorld.x, ps[$0].y - contextWorld.y)
        < hypot(ps[$1].x - contextWorld.x, ps[$1].y - contextWorld.y)
    }) {
      ps.remove(at: index)
      model.edit(["op": "update", "id": id, "points": pairs(ps)])
    }
  }
  @objc func smoothVertices() {
    guard let id = model.selection.first, let asset = model.assets[id] else { return }
    let ps = points(asset["points"])
    guard ps.count > 2 else { return }
    let nodes: [JSON] = ps.indices.map { i in
      let a = ps[max(0, i - 1)]
      let b = ps[min(ps.count - 1, i + 1)]
      let dx = (b.x - a.x) * 0.16
      let dy = (b.y - a.y) * 0.16
      return [
        "p": [ps[i].x, ps[i].y], "incoming": [ps[i].x - dx, ps[i].y - dy],
        "outgoing": [ps[i].x + dx, ps[i].y + dy], "smooth": true,
      ]
    }
    model.edit(["op": "update", "id": id, "curve_nodes": nodes])
  }
  override func scrollWheel(with e: NSEvent) {
    let v = convert(e.locationInWindow, from: nil)
    if e.hasPreciseScrollingDeltas && !e.modifierFlags.contains(.command) {
      center.x -= e.scrollingDeltaX / scale
      center.y += e.scrollingDeltaY / scale
    } else {
      let before = world(v)
      scale = max(0.005, min(30, scale * exp(e.scrollingDeltaY * 0.035)))
      let after = world(v)
      center.x += before.x - after.x
      center.y += before.y - after.y
      model.zoom = scale
    }
    needsDisplay = true
  }
  override func magnify(with e: NSEvent) {
    let v = convert(e.locationInWindow, from: nil)
    let before = world(v)
    scale = max(0.005, min(30, scale * (1 + e.magnification)))
    let after = world(v)
    center.x += before.x - after.x
    center.y += before.y - after.y
    model.zoom = scale
    needsDisplay = true
  }
  override func keyDown(with e: NSEvent) {
    switch e.keyCode {
    case 36, 76: if !model.draft.isEmpty { model.add(points: model.draft) }
    case 53:
      model.draft = []
      model.tool = "select"
    case 51, 117: model.deleteSelection()
    case 49: spaceDown = true
    case 96: model.mode = model.mode == .signs ? .edit : .signs
    case 97: model.mode = model.mode == .taxiways ? .edit : .taxiways
    case 98: model.mode = model.mode == .lighting ? .edit : .lighting
    case 100: model.mode = model.mode == .chart ? .edit : .chart
    default:
      let char = e.charactersIgnoringModifiers?.lowercased() ?? ""
      if let action = drawingKeys().first(where: { $0.value == char })?.key {
        if action == "fit" { model.fitToken += 1 } else { model.tool = action }
      }
    }
    needsDisplay = true
  }
  override func keyUp(with e: NSEvent) { if e.keyCode == 49 { spaceDown = false } }
  func export(to url: URL, format: String, width: Int, transparent: Bool = false) throws {
    let frame = exportFrame(width: width)
    let size = CGSize(width: frame.width, height: frame.height)
    let center = frame.center
    let w = Double(frame.width) / frame.scale
    if format == "pdf" {
      var rect = CGRect(origin: .zero, size: size)
      guard let c = CGContext(url as CFURL, mediaBox: &rect, nil) else { return }
      c.beginPDFPage(nil)
      drawExport(c, size: size, center: center, scale: size.width / w, frame: 0, transparent: transparent)
      c.endPDFPage()
      c.closePDF()
      return
    }
    let count = format == "gif" ? 16 : 1
    guard
      let destination = CGImageDestinationCreateWithURL(
        url as CFURL, (format == "gif" ? UTType.gif : UTType.png).identifier as CFString, count, nil
      )
    else { return }
    if format == "gif" {
      CGImageDestinationSetProperties(
        destination,
        [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
    }
    for frame in 0..<count {
      guard
        let c = CGContext(
          data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8,
          bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { return }
      drawExport(c, size: size, center: center, scale: size.width / w, frame: frame, transparent: transparent)
      if let image = c.makeImage() {
        CGImageDestinationAddImage(
          destination, image,
          format == "gif"
            ? [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: 0.12]] as CFDictionary
            : nil)
      }
    }
    if !CGImageDestinationFinalize(destination) {
      throw NSError(
        domain: "AirportCanvas", code: 1, userInfo: [NSLocalizedDescriptionKey: "导出文件写入失败"])
    }
  }
  func drawExport(_ c: CGContext, size: CGSize, center: CGPoint, scale: CGFloat, frame: Int, transparent: Bool = false) {
    let old = NSGraphicsContext.current
    NSGraphicsContext.current = NSGraphicsContext(cgContext: c, flipped: false)
    if !transparent {
      c.setFillColor(NSColor(hex: model.scene["background"] as? String ?? "#ffffff").cgColor)
      c.fill(CGRect(origin: .zero, size: size))
    }
    c.saveGState()
    transform(c, size: size, center: center, scale: scale)
    drawBitmaps(c)
    var scene = model.scene
    if frame > 0, var items = scene["items"] as? [JSON] {
      for i in items.indices where items[i]["type"] as? String == "circle" {
        let p = point(items[i]["point"] ?? [0, 0])
        if sin(Double(frame) * 0.8 + p.x / 100 + p.y / 100) > 0.65 { items[i]["fill"] = "#9da5aa" }
      }
      scene["items"] = items
    }
    renderItems(c, scene: scene)
    c.restoreGState()
    NSGraphicsContext.current = old
  }
}
