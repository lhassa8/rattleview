// Measures the characters that `crates/rattleview/src/lines.rt` has tables for, in the six fonts as the shell makes
// them (`font_of` in views.rs), and prints the tables. Run it when a test says that the Mac's fonts have changed:
//
//     swift scripts/widths.swift > /tmp/tables.txt
//
// and put what it prints in place of the tables at the end of lines.rt.
import AppKit

let fonts: [(String, NSFont)] = [
    ("BODY", NSFont.systemFont(ofSize: NSFont.systemFontSize)),
    ("LARGE", NSFont.monospacedDigitSystemFont(ofSize: 48, weight: .regular)),
    ("TITLE", NSFont.systemFont(ofSize: 22, weight: .semibold)),
    ("HEADING", NSFont.systemFont(ofSize: 15, weight: .semibold)),
    ("SMALL", NSFont.systemFont(ofSize: NSFont.smallSystemFontSize)),
    ("CODE", NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)),
]
// The same characters, in the same order, as `place_of` in lines.rt.
var codes: [UInt32] = []
codes += Array(0x20...0x7E)
codes += Array(0xA0...0x24F)
codes += Array(0x384...0x3CE)
codes += Array(0x400...0x45F)
codes += Array(0x1E00...0x1EFF)
codes += Array(0x2010...0x2044)
codes += [0x20AC, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x2713]

for (name, font) in fonts {
    // In 1024ths of a point, rounded up: a sum of them is never less than the text is wide.
    let wide = codes.map { code -> Int in
        let text = String(Character(Unicode.Scalar(code)!)) as NSString
        return Int((Double(text.size(withAttributes: [.font: font]).width) * 1024).rounded(.up))
    }
    print("const \(name): [u32; \(wide.count)] = [")
    for row in stride(from: 0, to: wide.count, by: 20) {
        print("    " + wide[row..<min(row + 20, wide.count)].map(String.init).joined(separator: ", ") + ",")
    }
    print("];\n")
}
