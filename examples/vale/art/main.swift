// Draws the pictures of `examples/vale`:
//   swiftc -O examples/vale/art/*.swift -o /tmp/vale-art && /tmp/vale-art examples/vale/pictures
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let folder = URL(fileURLWithPath: CommandLine.arguments[1])

func draw(_ name: String, _ w: Int, _ h: Int, _ body: (CGContext) -> Void) {
    let isPhoto = name.hasSuffix(".jpg")
    let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                      bitmapInfo: (isPhoto ? CGImageAlphaInfo.noneSkipLast : .premultipliedLast).rawValue)!
    body(c)
    let to = CGImageDestinationCreateWithURL(folder.appendingPathComponent(name) as CFURL, (isPhoto ? UTType.jpeg : .png).identifier as CFString, 1, nil)!
    // Two pixels for each point.
    CGImageDestinationAddImage(to, c.makeImage()!, [kCGImageDestinationLossyCompressionQuality: 0.86, kCGImagePropertyDPIWidth: 144, kCGImagePropertyDPIHeight: 144] as CFDictionary)
    CGImageDestinationFinalize(to)
}

let S = 160.0
let names = ["spring", "summer", "autumn", "winter"]
let soils = [Tint(0x6b4630), Tint(0x8a5a36), Tint(0x7a432c), Tint(0xdde8f4)]

func oval(_ c: CGContext, _ x: Double, _ y: Double, _ rx: Double, _ ry: Double, _ color: Tint, turn: Double = 0) {
    c.saveGState()
    c.translateBy(x: x, y: y)
    c.rotate(by: turn)
    c.setFillColor(color.cg)
    c.fillEllipse(in: CGRect(x: -rx, y: -ry, width: rx * 2, height: ry * 2))
    c.restoreGState()
}

func soil(_ c: CGContext, _ season: Int, ripe: Bool = false, _ dice: inout Dice) {
    c.addPath(CGPath(roundedRect: CGRect(x: 1, y: 1, width: S - 2, height: S - 2), cornerWidth: 26, cornerHeight: 26, transform: nil))
    c.clip()
    let base = ripe ? soils[season].mix(Tint(0xd98f2e), 0.34) : soils[season]
    let dark = season == 3 ? Tint(0xa9c0dc) : Tint(0x2c1a14)
    gradient(c, [(0, base.mix(Tint(0xffffff), 0.12)), (1, base.mix(dark, 0.30))], from: CGPoint(x: 0, y: S), to: .zero)
    for i in 0..<5 {
        let y = 14 + Double(i) * 33
        for (dy, color) in [(0.0, dark.fade(0.34)), (7.0, Tint(0xffffff).fade(season == 3 ? 0.55 : 0.09))] {
            c.beginPath()
            c.move(to: CGPoint(x: -5, y: y + dy))
            c.addCurve(to: CGPoint(x: S + 5, y: y + dy), control1: CGPoint(x: 50, y: y + dy + 7), control2: CGPoint(x: 105, y: y + dy - 7))
            c.setStrokeColor(color.cg)
            c.setLineWidth(dy == 0 ? 9 : 5)
            c.strokePath()
        }
    }
    for _ in 0..<26 {
        oval(c, dice.between(4, S - 4), dice.between(4, S - 4), dice.between(0.8, 2.4), dice.between(0.8, 1.8), dice.next() < 0.5 ? dark.fade(0.3) : Tint(0xffffff).fade(0.14))
    }
    if ripe {
        glow(c, CGPoint(x: S / 2, y: S / 2), S * 0.72, [(0, Tint(0xffd873, 0.55)), (1, Tint(0xffd873, 0))])
    }
    // What the season leaves along the edges.
    for _ in 0..<(season == 3 ? 0 : 10) {
        let side = Int(dice.next() * 4), along = dice.between(8, S - 8), off = dice.between(3, 13)
        let p = [(along, off), (along, S - off), (off, along), (S - off, along)][side]
        switch season {
        case 0: oval(c, p.0, p.1, 3.4, 3.4, [Tint(0xf9c3d6), Tint(0xffffff), Tint(0x9bd06c)][Int(dice.next() * 3)])
        case 1: oval(c, p.0, p.1, 2.2, 6, Tint(0x7fae45), turn: dice.between(-0.6, 0.6))
        default: oval(c, p.0, p.1, 3.2, 6, [Tint(0xe0632a), Tint(0xf2a93b), Tint(0xb23a2a)][Int(dice.next() * 3)], turn: dice.between(0, 3))
        }
    }
}

func rim(_ c: CGContext, _ ripe: Bool) {
    c.addPath(CGPath(roundedRect: CGRect(x: 2.5, y: 2.5, width: S - 5, height: S - 5), cornerWidth: 25, cornerHeight: 25, transform: nil))
    c.setStrokeColor((ripe ? Tint(0xffdf8a, 0.95) : Tint(0xffffff, 0.16)).cg)
    c.setLineWidth(ripe ? 4 : 2)
    c.strokePath()
}

func stalk(_ c: CGContext, _ a: CGPoint, _ b: CGPoint, _ bend: Double, _ width: Double, _ color: Tint) {
    c.beginPath()
    c.move(to: a)
    c.addQuadCurve(to: b, control: CGPoint(x: (a.x + b.x) / 2 - bend, y: (a.y + b.y) / 2))
    c.setStrokeColor(color.cg)
    c.setLineWidth(width)
    c.setLineCap(.round)
    c.strokePath()
}

func leaf(_ c: CGContext, _ at: CGPoint, _ length: Double, _ width: Double, _ turn: Double, _ color: Tint) {
    c.saveGState()
    c.translateBy(x: at.x, y: at.y)
    c.rotate(by: turn)
    c.beginPath()
    c.move(to: .zero)
    c.addQuadCurve(to: CGPoint(x: length, y: 0), control: CGPoint(x: length * 0.45, y: width))
    c.addQuadCurve(to: .zero, control: CGPoint(x: length * 0.45, y: -width))
    c.setFillColor(color.cg)
    c.fillPath()
    c.setStrokeColor(Tint(0xffffff, 0.18).cg)
    c.setLineWidth(1.2)
    c.move(to: .zero)
    c.addLine(to: CGPoint(x: length * 0.85, y: 0))
    c.strokePath()
    c.restoreGState()
}

func shadow(_ c: CGContext, _ x: Double, _ y: Double, _ r: Double) {
    glow(c, CGPoint(x: x, y: y), r, [(0, Tint(0x1a0f0a, 0.45)), (1, Tint(0x1a0f0a, 0))])
}

func sprout(_ c: CGContext, _ tone: Tint) {
    for (x, y) in [(42.0, 38.0), (112.0, 30.0), (80.0, 74.0), (40.0, 106.0), (120.0, 102.0)] {
        shadow(c, x, y, 15)
        stalk(c, CGPoint(x: x, y: y), CGPoint(x: x, y: y + 13), 0, 3, tone)
        leaf(c, CGPoint(x: x, y: y + 12), 17, 9, 0.6, tone.mix(Tint(0xffffff), 0.15))
        leaf(c, CGPoint(x: x, y: y + 12), 17, 9, Double.pi - 0.6, tone)
    }
}

func wheat(_ c: CGContext, _ stage: Int, _ dice: inout Dice) {
    let green = Tint(0x74b04a), gold = Tint(0xf2b632)
    let color = stage == 4 ? gold : stage == 3 ? green.mix(gold, 0.35) : green
    let tall = [0.0, 0, 46, 78, 88][stage]
    for y in [86.0, 50, 14] {
        for i in 0..<7 {
            let x = 20 + Double(i) * 20 + dice.between(-5, 5), top = tall * dice.between(0.82, 1.08), lean = dice.between(-9, 9)
            let foot = CGPoint(x: x, y: y), head = CGPoint(x: x + lean, y: min(y + top, S - 16))
            stalk(c, foot, head, lean * 0.6, 3.2, color.mix(Tint(0x3a2a10), 0.28))
            leaf(c, CGPoint(x: x + lean * 0.2, y: y + top * 0.3), 20, 6, lean > 0 ? 1.0 : 2.1, color.mix(Tint(0x2f5a20), stage == 4 ? 0.1 : 0.3))
            if stage >= 3 {
                for k in 0..<5 {
                    let at = CGPoint(x: head.x + lean * 0.03 * Double(k), y: head.y - 12 + Double(k) * 5.6)
                    oval(c, at.x - 3.4, at.y, 2.9, 5.2, color.mix(Tint(0x8a4d0c), 0.18), turn: 0.45)
                    oval(c, at.x + 3.4, at.y, 2.9, 5.2, color.mix(Tint(0xfff3c4), 0.34), turn: -0.45)
                }
            }
        }
    }
}

func sunflower(_ c: CGContext, _ stage: Int, _ dice: inout Dice) {
    let green = Tint(0x4d9a45)
    let plants: [(Double, Double, Double)] = [(118, 60, 0.72), (38, 48, 0.78), (82, 10, 1)]
    for (x, y, s) in plants {
        let top = [0.0, 0, 42, 74, 84][stage] * s
        shadow(c, x, y, 20 * s)
        stalk(c, CGPoint(x: x, y: y), CGPoint(x: x, y: y + top), 5, 6 * s, green.mix(Tint(0x1f4420), 0.25))
        for (k, up) in [0.28, 0.5, 0.68].enumerated() {
            leaf(c, CGPoint(x: x, y: y + top * up), 30 * s, 14 * s, k % 2 == 0 ? 0.35 : Double.pi - 0.35, green.mix(Tint(0xffffff), Double(k) * 0.06))
        }
        let head = CGPoint(x: x, y: y + top)
        if stage == 3 {
            oval(c, head.x, head.y, 13 * s, 12 * s, green)
            for i in 0..<9 { leaf(c, head, 17 * s, 5 * s, Double(i) * 0.7, Tint(0xe8c83c)) }
            oval(c, head.x, head.y, 9 * s, 9 * s, green.mix(Tint(0x1f4420), 0.2))
        } else if stage == 4 {
            for ring in 0..<2 {
                for i in 0..<16 { leaf(c, head, (37 - Double(ring) * 7) * s, 9 * s, (Double(i) + Double(ring) * 0.5) * .pi / 8, ring == 0 ? Tint(0xf0a11c) : Tint(0xffcf33)) }
            }
            oval(c, head.x, head.y, 15.5 * s, 15.5 * s, Tint(0x5a3217))
            oval(c, head.x, head.y, 10 * s, 10 * s, Tint(0x7d4a22))
            for i in 0..<30 {
                let a = Double(i) * 2.4, r = sqrt(Double(i)) * 2.5 * s
                oval(c, head.x + cos(a) * r, head.y + sin(a) * r, 1.1, 1.1, Tint(0xd99a4a, 0.8))
            }
        }
    }
}

func pumpkin(_ c: CGContext, _ stage: Int, _ dice: inout Dice) {
    let green = Tint(0x3f8a46)
    let spots: [(Double, Double, Double)] = [(38, 112, 0.5), (124, 116, 0.55), (78, 58, 1)]
    for i in 0..<9 {
        let a = Double(i) * 0.7 + 0.3, r = stage == 2 ? 34.0 : 56
        let p = CGPoint(x: 80 + cos(a) * r, y: 74 + sin(a) * r * 0.9)
        stalk(c, CGPoint(x: 80, y: 74), p, 8, 3, green.mix(Tint(0x1f4420), 0.3))
        for k in 0..<3 { oval(c, p.x + Double(k - 1) * 9, p.y + (k == 1 ? 6 : 0), 11, 9, green.mix(k == 1 ? Tint(0xffffff) : Tint(0x1f4420), 0.12)) }
    }
    if stage == 3 {
        for i in 0..<3 { for k in 0..<5 { leaf(c, CGPoint(x: spots[i].0, y: spots[i].1), 13, 6, Double(k) * 1.256, Tint(0xf6b73a)) } }
        oval(c, 80, 60, 13, 10, Tint(0x9fbf4a))
    }
    if stage == 4 {
        for (x, y, s) in spots {
            shadow(c, x, y - 24 * s, 50 * s)
            let orange = Tint(0xf07a1e)
            for (dx, rx, t) in [(-27.0, 17.0, 0.30), (27, 17, 0.36), (-15, 19, 0.12), (15, 19, 0.18), (0, 17, 0)] {
                oval(c, x + dx * s, y, rx * s, 30 * s, orange.mix(Tint(0x7a2608), t))
            }
            oval(c, x - 11 * s, y + 11 * s, 6 * s, 12 * s, Tint(0xffc78a, 0.55), turn: -0.3)
            stalk(c, CGPoint(x: x, y: y + 27 * s), CGPoint(x: x + 6 * s, y: y + 43 * s), 4, 8 * s, Tint(0x5c7a35))
        }
    }
}

func plant(_ c: CGContext, _ crop: Int, _ stage: Int, _ dice: inout Dice) {
    if stage == 1 { sprout(c, [Tint(0x8ccb52), Tint(0x5fb257), Tint(0x4a9c5a)][crop]) }
    else if crop == 0 { wheat(c, stage, &dice) }
    else if crop == 1 { sunflower(c, stage, &dice) }
    else { pumpkin(c, stage, &dice) }
}

let crops = ["wheat", "sunflower", "pumpkin"]
for season in 0..<3 {
    draw("\(names[season])-bare.png", Int(S), Int(S)) { c in
        var dice = Dice(state: UInt64(season + 1))
        soil(c, season, &dice)
        rim(c, false)
    }
    for (crop, name) in crops.enumerated() {
        for stage in 1...4 {
            draw("\(names[season])-\(name)-\(stage).png", Int(S), Int(S)) { c in
                var dice = Dice(state: UInt64(season + 1))
                soil(c, season, ripe: stage == 4, &dice)
                plant(c, crop, stage, &dice)
                rim(c, stage == 4)
            }
        }
    }
}
for kind in 0..<4 {
    draw("winter-\(kind).png", Int(S), Int(S)) { c in
        var dice = Dice(state: UInt64(kind + 40))
        soil(c, 3, &dice)
        if kind == 1 {
            for (x, y, s) in [(52.0, 58.0, 74.0), (108.0, 26.0, 92.0)] {
                glow(c, CGPoint(x: x, y: y), s * 0.45, [(0, Tint(0x6f8fbd, 0.5)), (1, Tint(0x6f8fbd, 0))])
                var other = dice
                tree(c, CGPoint(x: x, y: y), s, seasons[3], pine: true, &other)
            }
        } else if kind == 2 {
            glow(c, CGPoint(x: 80, y: 26), 52, [(0, Tint(0x6f8fbd, 0.6)), (1, Tint(0x6f8fbd, 0))])
            for (y, r) in [(48.0, 34.0), (92, 25), (124, 18)] {
                oval(c, 80, y, r, r, Tint(0xc4d5ea))
                oval(c, 77, y + 3, r * 0.92, r * 0.92, Tint(0xffffff))
            }
            for x in [73.0, 86] { oval(c, x, 128, 2.4, 2.8, Tint(0x1f2430)) }
            leaf(c, CGPoint(x: 80, y: 122), 20, 5, -0.15, Tint(0xf07a1e))
            for y in [84.0, 97] { oval(c, 79, y, 2.6, 2.6, Tint(0x1f2430)) }
            stalk(c, CGPoint(x: 60, y: 108), CGPoint(x: 101, y: 108), 0, 9, Tint(0xd23b3b))
            stalk(c, CGPoint(x: 96, y: 108), CGPoint(x: 102, y: 84), 0, 8, Tint(0xb52f2f))
            stalk(c, CGPoint(x: 56, y: 94), CGPoint(x: 26, y: 114), 3, 4, Tint(0x5a4030))
            stalk(c, CGPoint(x: 104, y: 94), CGPoint(x: 134, y: 118), -3, 4, Tint(0x5a4030))
        } else if kind == 3 {
            for i in 0..<8 { oval(c, 24 + Double(i) * 16, 32 + Double(i) * 13 + (i % 2 == 0 ? 7 : -7), 6, 4, Tint(0x8fabd0, 0.75), turn: 0.7) }
        }
        rim(c, false)
    }
}
// What to sow next, as large as it is in the field, and brighter if it's chosen.
for (crop, name) in crops.enumerated() {
    for chosen in [false, true] {
        draw("seed-\(name)\(chosen ? "-chosen" : "").png", Int(S), Int(S)) { c in
            var dice = Dice(state: 3)
            c.addPath(CGPath(roundedRect: CGRect(x: 1, y: 1, width: S - 2, height: S - 2), cornerWidth: 44, cornerHeight: 44, transform: nil))
            c.clip()
            gradient(c, chosen ? [(0, Tint(0xffe7a3)), (1, Tint(0xe79a2c))] : [(0, Tint(0x8f9aa8, 0.42)), (1, Tint(0x6c7787, 0.42))], from: CGPoint(x: 0, y: S), to: .zero)
            c.translateBy(x: 10, y: 8)
            c.scaleBy(x: 0.88, y: 0.88)
            if !chosen { c.setAlpha(0.8) }
            c.beginTransparencyLayer(auxiliaryInfo: nil)
            plant(c, crop, 4, &dice)
            c.endTransparencyLayer()
        }
    }
}
// Three for each season, as it goes by.
for part in 0..<12 {
    let (w, h) = (1744, 380)
    draw("vale-\(part).jpg", w, h) { c in
        // A little before and after the season's middle, so that each turns into the next.
        let season = Double(part / 3) + Double(part % 3 - 1) * 0.28
        scene(c, Double(w), Double(h), season: season < 0 ? season + 4 : season, drift: Double(part) * 0.05, time: Double(part) * 0.9, horizon: 0.42)
        var dice = Dice(state: UInt64(part + 90))
        for _ in 0..<(part >= 9 ? 170 : part >= 6 ? 40 : 0) {
            let x = dice.next() * Double(w), y = dice.next() * Double(h), r = dice.between(1.2, 3.8)
            oval(c, x, y, r, part >= 9 ? r : r * 0.5, part >= 9 ? Tint(0xffffff, 0.8) : Tint(0xf2a93b, 0.85), turn: dice.between(0, 3))
        }
    }
}
