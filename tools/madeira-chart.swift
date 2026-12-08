// Reads Madeira's shade card for Polyneon and writes its threads to
// engine/src/threads/madeira_data.rs.
//
//     swiftc -O tools/madeira-chart.swift -o madeira-chart
//     ./madeira-chart path/to/MADEIRA_POLYNEON.pdf
//
// The card ("Shade Card No. 86, Digital Version", from
// https://www.madeira.com/fileadmin/user_upload/Downloads/Shade_Cards/MADEIRA_POLYNEON.pdf)
// shows each thread as a flat patch of color with its number under it. A
// page is drawn as a screen shows it (sRGB), and under each four-figure
// number's place the patch above it is looked at: its color is the
// thread's.
//
// Left out: the multicolor threads, whose patch is a picture of several
// colors and not one. It runs on a Mac (it reads the card with PDFKit).
import Foundation
import PDFKit

// Two numbers are printed twice in card No. 86, under different colors.
// Madeira's shop sells 1886 as Silver Grey and 1990 as Pink Rose, so the
// patch of that color is the thread, on this page; the other is some
// thread the card misnumbers, and is left out.
let printedTwice = ["1886": 22, "1990": 8]

guard CommandLine.arguments.count == 2, let card = PDFDocument(url: URL(fileURLWithPath: CommandLine.arguments[1])) else {
    print("usage: madeira-chart path/to/MADEIRA_POLYNEON.pdf")
    exit(1)
}
let number = try! NSRegularExpression(pattern: "(?<![0-9])[0-9]{4}(?![0-9])")
// A thread's number, its color, and the page it's on.
var threads: [(number: String, color: Int, page: Int)] = []
var multicolor = 0
for index in 0..<card.pageCount {
    let page = card.page(at: index)!
    let box = page.bounds(for: .mediaBox)
    let (wide, tall) = (Int(box.width), Int(box.height))
    var pixels = [UInt8](repeating: 255, count: wide * tall * 4)
    let screen = CGContext(
        data: &pixels, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    screen.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    screen.fill(CGRect(x: 0, y: 0, width: wide, height: tall))
    screen.translateBy(x: -box.minX, y: -box.minY)
    page.draw(with: .mediaBox, to: screen)
    // The color at a place on the page (y up, as the page has it).
    func color(_ x: Int, _ y: Int) -> Int {
        let at = ((tall - 1 - y) * wide + x) * 4
        return Int(pixels[at]) << 16 | Int(pixels[at + 1]) << 8 | Int(pixels[at + 2])
    }
    let text = (page.string ?? "") as NSString
    for found in number.matches(in: text as String, range: NSRange(location: 0, length: text.length)) {
        guard let place = page.selection(for: found.range)?.bounds(for: page) else { continue }
        // Up from the number over the white between it and its patch,
        // then up the patch for as long as it's one color.
        let x = Int(place.midX - box.minX)
        var y = Int(place.maxY - box.minY) + 2
        while y < tall && color(x, y) == 0xFFFFFF { y += 1 }
        guard y < tall else { continue }
        let (from, patch) = (y, color(x, y))
        while y < tall && color(x, y) == patch { y += 1 }
        // (A patch is 180 high; a picture of a multicolor thread changes
        // color within a row or two.)
        guard y - from > 100 else {
            multicolor += 1
            continue
        }
        threads.append((text.substring(with: found.range), patch, index + 1))
    }
}

var chart: [(number: String, color: Int)] = []
for (name, same) in Dictionary(grouping: threads, by: { $0.number }).sorted(by: { $0.key < $1.key }) {
    if same.count == 1 {
        chart.append((name, same[0].color))
    } else if let page = printedTwice[name], let kept = same.first(where: { $0.page == page }) {
        chart.append((name, kept.color))
    } else {
        print("\(name) is printed \(same.count) times, on pages \(same.map { $0.page }): say which is the thread.")
        exit(1)
    }
}

var out = [
    "//! Madeira's Polyneon threads, read from Madeira's own shade card",
    "//! (\"Shade Card No. 86, Digital Version\",",
    "//! <https://www.madeira.com/fileadmin/user_upload/Downloads/Shade_Cards/MADEIRA_POLYNEON.pdf>):",
    "//! each thread's number, and the color the card shows it in on a screen.",
    "//! The multicolor threads aren't here: none is one color.",
    "//!",
    "//! Made by tools/madeira-chart.swift: not to be changed by hand.",
    "",
    "/// (0xRRGGBB, number, name), in number order. The card names no thread.",
    "pub static MADEIRA_POLYNEON: [(u32, &str, &str); \(chart.count)] = [",
]
for thread in chart {
    out.append("    (0x\(String(format: "%06X", thread.color)), \"\(thread.number)\", \"\"),")
}
out.append("];")
out.append("")
try! out.joined(separator: "\n").write(toFile: "engine/src/threads/madeira_data.rs", atomically: true, encoding: .utf8)
print("wrote engine/src/threads/madeira_data.rs: \(chart.count) threads, \(multicolor) multicolor left out")
