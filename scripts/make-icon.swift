// SPDX-License-Identifier: GPL-3.0-only
import AppKit
let image=NSImage(size:NSSize(width:1024,height:1024))
image.lockFocus()
let background=NSBezierPath(roundedRect:NSRect(x:54,y:54,width:916,height:916),xRadius:210,yRadius:210)
NSGradient(starting:NSColor(srgbRed:0.12,green:0.31,blue:0.50,alpha:1),ending:NSColor(srgbRed:0.035,green:0.10,blue:0.20,alpha:1))!.draw(in:background,angle:70)
NSGraphicsContext.current?.saveGraphicsState()
NSGraphicsContext.current?.cgContext.translateBy(x:512,y:512)
NSGraphicsContext.current?.cgContext.rotate(by:-24 * .pi/180)
let shoulder=NSBezierPath(roundedRect:NSRect(x:-122,y:-365,width:244,height:730),xRadius:24,yRadius:24)
NSColor(srgbRed:0.30,green:0.51,blue:0.67,alpha:1).setFill();shoulder.fill()
let runway=NSBezierPath(roundedRect:NSRect(x:-90,y:-350,width:180,height:700),xRadius:12,yRadius:12)
NSColor(srgbRed:0.08,green:0.17,blue:0.27,alpha:1).setFill();runway.fill()
NSColor.white.setFill()
for y in stride(from:-245,through:245,by:85){NSRect(x:-8,y:y,width:16,height:48).fill()}
for y in [-318,278]{for x in [-65,-43,31,53]{NSRect(x:x,y:y,width:12,height:42).fill()}}
let taxiway=NSBezierPath();taxiway.move(to:NSPoint(x:115,y:-275));taxiway.line(to:NSPoint(x:270,y:-275));taxiway.line(to:NSPoint(x:270,y:240));taxiway.line(to:NSPoint(x:115,y:240));taxiway.lineWidth=38
NSColor(srgbRed:0.30,green:0.51,blue:0.67,alpha:1).setStroke();taxiway.stroke()
taxiway.lineWidth=5;NSColor(srgbRed:0.97,green:0.79,blue:0.32,alpha:1).setStroke();taxiway.stroke()
NSGraphicsContext.current?.restoreGraphicsState()
image.unlockFocus()
let destination=CommandLine.arguments[1]
try FileManager.default.createDirectory(atPath:destination,withIntermediateDirectories:true)
for size in [16,32,128,256,512]{for factor in [1,2]{let pixels=size*factor;let rep=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:pixels,pixelsHigh:pixels,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!;rep.size=NSSize(width:size,height:size);NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:rep);image.draw(in:NSRect(x:0,y:0,width:size,height:size));NSGraphicsContext.restoreGraphicsState();try rep.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:destination+"/icon_\(size)x\(size)\(factor==2 ? "@2x":"").png"))}}
