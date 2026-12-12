// Makes Broidy.icns, the picture the Mac shows for the app in the Finder
// and the Dock: the app's icon in the shape the Mac gives its apps', a
// little smaller than its square with the corners rounded off (Apple's
// grid: the body is 824 of 1024, its corners 185.4). Run on a Mac, from
// this folder, with the icon as a square picture of 1024:
//
//     swift icon.swift icon-1024.png
//
// It's run by hand when the icon changes; what it makes is kept here.

import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 2, let icon = NSImage(contentsOfFile: arguments[1]) else {
    print("swift icon.swift <the icon, 1024 square>.png")
    exit(1)
}
let folder = FileManager.default.temporaryDirectory.appendingPathComponent("Broidy.iconset")
try? FileManager.default.removeItem(at: folder)
try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

func drawn(_ side: Int) -> Data {
    let picture = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: picture)
    NSGraphicsContext.current?.imageInterpolation = .high
    let whole = CGFloat(side)
    let body = whole * 824 / 1024
    let edge = (whole - body) / 2
    let within = NSRect(x: edge, y: edge, width: body, height: body)
    let corner = whole * 185.4 / 1024
    NSBezierPath(roundedRect: within, xRadius: corner, yRadius: corner).addClip()
    icon.draw(in: within, from: .zero, operation: .copy, fraction: 1)
    NSGraphicsContext.restoreGraphicsState()
    return picture.representation(using: .png, properties: [:])!
}

for (points, twice) in [(16, false), (16, true), (32, false), (32, true), (128, false), (128, true),
                        (256, false), (256, true), (512, false), (512, true)] {
    let name = "icon_\(points)x\(points)\(twice ? "@2x" : "").png"
    try drawn(twice ? points * 2 : points).write(to: folder.appendingPathComponent(name))
}

let made = Process()
made.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
made.arguments = ["-c", "icns", folder.path, "-o", "Broidy.icns"]
try made.run()
made.waitUntilExit()
try? FileManager.default.removeItem(at: folder)
exit(made.terminationStatus)
