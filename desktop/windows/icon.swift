// Makes Broidy.ico, the picture Windows shows for the app's installer and
// for the app among the programs and on the desktop: the app's icon in
// the sizes Windows asks for (16, 24, 32, 48, 64 and 256); and the
// pictures the Microsoft Store's package shows (store/: the icon at 44,
// 50 and 150, and at 150 in the middle of a wide one of its own blue).
// The icon is the whole of its square with the corners rounded off,
// 0.225 of its side, as the app's window has it there (`on_windows` in
// ../src/main.rs); in the wide one it's square, on its own blue.
// Run on a Mac, from this folder, with the icon as a square picture:
//
//     swift icon.swift ../assets/icon.png
//
// It's run by hand when the icon changes; what it makes is kept here.

import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 2, let icon = NSImage(contentsOfFile: arguments[1]) else {
    print("swift icon.swift <the icon, square>.png")
    exit(1)
}

func drawn(_ side: Int, rounded: Bool = true) -> NSBitmapImageRep {
    let picture = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: picture)
    NSGraphicsContext.current?.imageInterpolation = .high
    let whole = NSRect(x: 0, y: 0, width: side, height: side)
    if rounded {
        let corner = CGFloat(side) * 0.225
        NSBezierPath(roundedRect: whole, xRadius: corner, yRadius: corner).addClip()
    }
    icon.draw(in: whole, from: .zero, operation: .copy, fraction: 1)
    NSGraphicsContext.restoreGraphicsState()
    return picture
}

extension Data {
    mutating func two(_ number: Int) {
        append(contentsOf: [UInt8(number & 0xff), UInt8((number >> 8) & 0xff)])
    }
    mutating func four(_ number: Int) {
        two(number & 0xffff)
        two((number >> 16) & 0xffff)
    }
}

// A picture as an .ico keeps its small ones: Windows' own bitmap, the
// rows from the bottom up, blue first, the color as it is and not
// already dimmed by how clear it is; then a row of bits for each row,
// set where nothing shows.
func bitmap(_ picture: NSBitmapImageRep) -> Data {
    let side = picture.pixelsWide
    let pixels = picture.bitmapData!
    let across = picture.bytesPerRow
    let bits = (side + 31) / 32 * 4
    var data = Data()
    data.four(40)
    data.four(side)
    data.four(side * 2)
    data.two(1)
    data.two(32)
    data.four(0)
    data.four(side * side * 4 + side * bits)
    data.four(0)
    data.four(0)
    data.four(0)
    data.four(0)
    var clear = Data()
    for row in stride(from: side - 1, through: 0, by: -1) {
        var these = [UInt8](repeating: 0, count: bits)
        for column in 0..<side {
            let at = row * across + column * 4
            let alpha = Int(pixels[at + 3])
            func whole(_ part: UInt8) -> UInt8 {
                alpha == 0 ? 0 : UInt8(min(255, (Int(part) * 255 + alpha / 2) / alpha))
            }
            data.append(contentsOf: [whole(pixels[at + 2]), whole(pixels[at + 1]), whole(pixels[at]), UInt8(alpha)])
            if alpha == 0 {
                these[column / 8] |= UInt8(0x80 >> (column % 8))
            }
        }
        clear.append(contentsOf: these)
    }
    data.append(clear)
    return data
}

// The largest is kept as a PNG, as Windows has it.
let sides = [16, 24, 32, 48, 64, 256]
let pictures = sides.map { side -> Data in
    let picture = drawn(side)
    return side == 256 ? picture.representation(using: .png, properties: [:])! : bitmap(picture)
}

var file = Data()
file.two(0)
file.two(1)
file.two(sides.count)
var place = 6 + 16 * sides.count
for (side, picture) in zip(sides, pictures) {
    file.append(contentsOf: [UInt8(side & 0xff), UInt8(side & 0xff), 0, 0])
    file.two(1)
    file.two(32)
    file.four(picture.count)
    file.four(place)
    place += picture.count
}
for picture in pictures {
    file.append(picture)
}
try file.write(to: URL(fileURLWithPath: "Broidy.ico"))

// The store's: the icon as it is, and the wide one, the icon in the
// middle of the blue its own corner has.
func png(_ picture: NSBitmapImageRep) -> Data {
    picture.representation(using: .png, properties: [:])!
}
for (name, side) in [("Square44x44Logo", 44), ("StoreLogo", 50), ("Square150x150Logo", 150)] {
    try png(drawn(side)).write(to: URL(fileURLWithPath: "store/\(name).png"))
}
let wide = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: 310, pixelsHigh: 150, bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: wide)
NSGraphicsContext.current?.imageInterpolation = .high
(drawn(16, rounded: false).colorAt(x: 1, y: 1) ?? .black).setFill()
NSRect(x: 0, y: 0, width: 310, height: 150).fill()
icon.draw(in: NSRect(x: 80, y: 0, width: 150, height: 150), from: .zero, operation: .sourceOver, fraction: 1)
NSGraphicsContext.restoreGraphicsState()
try png(wide).write(to: URL(fileURLWithPath: "store/Wide310x150Logo.png"))
