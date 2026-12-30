// Makes the film's frames: film SHOTS PLAN FIRST END > raw BGRA, 1920 by 1080, 60 a second.
// Together with examples/vale/art/scene.swift. make.sh has the whole of it.
import AppKit
import CoreGraphics
import CoreText
import Foundation
import ImageIO

let W = 1920.0, H = 1080.0, rate = 60.0
/// Where in the song the film starts and ends.
let songStart = 122.4, songEnd = 182.0

let shots = URL(fileURLWithPath: CommandLine.arguments[1])
let plan = try! JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[2]))) as! [[Double]]
/// Where each click was, in points from the window's top left.
var places: [Int: CGPoint] = [:]
for line in try! String(contentsOf: shots.appendingPathComponent("places.txt"), encoding: .utf8).split(separator: "\n") {
    let n = line.split(separator: " ").map { Double($0)! }
    places[Int(n[0])] = CGPoint(x: n[1], y: n[2])
}
struct Click { let time: Double, at: CGPoint, kind: Int, item: Int }
let clicks = plan.enumerated().filter { $0.element[1] > 0 }.map { Click(time: $0.element[0], at: places[$0.offset]!, kind: Int($0.element[1]), item: Int($0.element[2])) }

// MARK: Small tools

func ease(_ t: Double, _ a: Double, _ b: Double) -> Double {
    let x = min(1, max(0, (t - a) / (b - a)))
    return x * x * x * (x * (x * 6 - 15) + 10)
}
/// In between `a` and `b`, with this long to come and to go.
func between(_ t: Double, _ a: Double, _ b: Double, _ fade: Double = 0.5) -> Double { min(ease(t, a, a + fade), 1 - ease(t, b - fade, b)) }
func along(_ t: Double, _ points: [(Double, Double)]) -> Double {
    for (a, b) in zip(points, points.dropFirst()) where t < b.0 { return a.1 + (b.1 - a.1) * max(0, (t - a.0) / (b.0 - a.0)) }
    return points.last!.1
}

func font(_ size: Double, _ weight: NSFont.Weight, code: Bool = false) -> NSFont {
    code ? .monospacedSystemFont(ofSize: size, weight: weight) : .systemFont(ofSize: size, weight: weight)
}
func words(_ pieces: [(String, Tint)], _ font: NSFont, spacing: Double = 0) -> CTLine {
    let all = NSMutableAttributedString()
    for (text, color) in pieces {
        all.append(NSAttributedString(string: text, attributes: [.font: font, .kern: spacing, NSAttributedString.Key(kCTForegroundColorAttributeName as String): color.cg]))
    }
    return CTLineCreateWithAttributedString(all)
}
func wide(_ line: CTLine) -> Double { CTLineGetTypographicBounds(line, nil, nil, nil) }

extension CGContext {
    func text(_ line: CTLine, _ x: Double, _ y: Double, alpha: Double = 1, shadow: Double = 0) {
        guard alpha > 0.003 else { return }
        saveGState()
        setAlpha(alpha)
        if shadow > 0 { setShadow(offset: CGSize(width: 0, height: -3), blur: 26, color: Tint(0x0a0c18, shadow).cg) }
        textPosition = CGPoint(x: x, y: y)
        CTLineDraw(line, self)
        restoreGState()
    }
    func middle(_ line: CTLine, _ y: Double, alpha: Double = 1, shadow: Double = 0) { text(line, W / 2 - wide(line) / 2, y, alpha: alpha, shadow: shadow) }
    func card(_ r: CGRect, _ radius: Double, _ fill: Tint, edge: Tint) {
        saveGState()
        setShadow(offset: CGSize(width: 0, height: -26), blur: 70, color: Tint(0x05060f, 0.6 * fill.a).cg)
        let path = CGPath(roundedRect: r, cornerWidth: radius, cornerHeight: radius, transform: nil)
        addPath(path)
        setFillColor(fill.cg)
        fillPath()
        restoreGState()
        addPath(path)
        setStrokeColor(edge.cg)
        setLineWidth(1.5)
        strokePath()
    }
}

// MARK: What shows when, in the song's seconds

func season(_ t: Double) -> Double {
    along(t, [(122.4, 3.05), (127.0, 3.25), (132.4, 3.95), (136.0, 4.1), (139.9, 4.55), (143.0, 5.0), (146.2, 5.5), (149.5, 6.0), (161.0, 6.15), (163.2, 6.95), (166.0, 7.05), (169.2, 7.95), (176, 8.1), (183, 8.35)])
}

let night = Tint(0x12131f), white = Tint(0xffffff), cream = Tint(0xfff4dc), gold = Tint(0xffcf5c)

/// Snow, petals or leaves, from the season.
func weather(_ c: CGContext, _ t: Double, front: Bool) {
    let s = season(t).truncatingRemainder(dividingBy: 4)
    let kinds: [(Double, Int)] = [(max(0, 1 - abs(s - 3) / 0.8), 3), (max(0, 1 - min(s, 4 - s) / 0.55), 0), (max(0, 1 - abs(s - 2) / 0.6), 2)]
    for (much, kind) in kinds where much > 0 {
        var dice = Dice(state: UInt64(kind * 1000 + (front ? 7 : 1)))
        for _ in 0..<Int((front ? 38.0 : 130) * (kind == 3 ? 1.5 : 0.6)) {
            let size = front ? dice.between(5, 11) : dice.between(1.6, 5), speed = dice.between(50, 100) * (front ? 2.2 : 1) * (kind == 3 ? 1 : 0.8)
            let sway = dice.between(0, 6.3), x0 = dice.between(0, W + 300), y0 = dice.between(0, H + 60), turn = dice.between(1, 3), tone = dice.next()
            let y = H + 30 - (y0 + t * speed).truncatingRemainder(dividingBy: H + 60)
            let x = (x0 + t * speed * (kind == 2 ? 0.9 : 0.35) + sin(t * 1.3 + sway) * 26).truncatingRemainder(dividingBy: W + 300) - 150
            c.saveGState()
            c.translateBy(x: x, y: y)
            c.setAlpha(much * (front ? 0.55 : 0.8))
            if kind == 3 {
                glow(c, .zero, size, [(0, white), (0.5, white.fade(0.85)), (1, white.fade(0))])
            } else {
                c.rotate(by: sway + t * turn)
                c.scaleBy(x: 1, y: 0.35 + 0.55 * abs(sin(t * turn * 0.8 + sway)))
                c.setFillColor((kind == 0 ? Tint(0xffc4d8).mix(white, tone * 0.6) : [Tint(0xf2a93b), Tint(0xe0632a), Tint(0xb23a2a)][Int(tone * 3)]).cg)
                c.fillEllipse(in: CGRect(x: -size, y: -size * 0.62, width: size * 2, height: size * 1.24))
            }
            c.restoreGState()
        }
    }
}

var shown = (-1, nil as CGImage?)
func shot(_ t: Double) -> CGImage {
    let n = max(0, plan.lastIndex { $0[0] <= t } ?? 0)
    if shown.0 != n {
        let source = CGImageSourceCreateWithURL(shots.appendingPathComponent(String(format: "%04d.png", n)) as CFURL, nil)!
        shown = (n, CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)!)
    }
    return shown.1!
}

/// The pointer, which is on each place when it clicks, and hurries in between.
func pointer(_ t: Double) -> CGPoint {
    let next = clicks.firstIndex { $0.time > t } ?? clicks.count
    let home = CGPoint(x: 470, y: 560)
    let (a, from) = next == 0 ? (clicks[0].time - 1.4, home) : (clicks[next - 1].time, clicks[next - 1].at)
    let (b, to) = next == clicks.count ? (a + 1.6, CGPoint(x: 700, y: 640)) : (clicks[next].time, clicks[next].at)
    let begin = max(a + 0.03, b - 0.55)
    let x = ease(t, begin, b)
    return CGPoint(x: from.x + (to.x - from.x) * x, y: from.y + (to.y - from.y) * x)
}

func window(_ c: CGContext, _ t: Double) {
    let come = ease(t, 130.35, 131.75), go = ease(t, 168.3, 169.6)
    guard come > 0, go < 1 else { return }
    let image = shot(t), pw = Double(image.width) / 2, ph = Double(image.height) / 2
    // Closer as the harvest goes on.
    let near = along(t, [(132, 0), (146, 0.35), (161, 1), (164, 0.3), (168, 0)])
    let scale = (1.235 + 0.075 * near) * (0.82 + 0.18 * come) * (1 - 0.14 * go)
    let centre = CGPoint(x: 1215 + 6 * sin(t * 0.5), y: H / 2 + 4 * sin(t * 0.7) - (1 - come) * 420 + go * 90)
    let beat = clicks.last { $0.time <= t && $0.kind != 2 }.map { exp(-(t - $0.time) * 11) } ?? 0
    c.saveGState()
    c.setAlpha(come * (1 - go))
    c.translateBy(x: centre.x, y: centre.y)
    c.scaleBy(x: scale, y: scale)
    c.translateBy(x: -pw / 2, y: -ph / 2)
    c.setShadow(offset: CGSize(width: 0, height: -30), blur: 80, color: Tint(0x05060f, 0.62).cg)
    c.interpolationQuality = .high
    c.beginTransparencyLayer(auxiliaryInfo: nil)
    c.draw(image, in: CGRect(x: 0, y: 0, width: pw, height: ph))
    c.endTransparencyLayer()
    c.setShadow(offset: .zero, blur: 0, color: nil)

    // What is reaped flies up, with what it was worth.
    for (n, click) in clicks.enumerated() where click.kind == 1 && t >= click.time && t < click.time + 1.1 {
        let age = t - click.time, at = CGPoint(x: click.at.x, y: ph - click.at.y)
        let column = (click.item - 1) % 10
        let isReap = click.time > 146 || (click.time > 139.8 && n % 2 == clicks.firstIndex { $0.time > 139.8 && $0.kind == 1 }! % 2)
        let ring = 26 + 46 * ease(age, 0, 0.5)
        c.setStrokeColor((isReap ? gold : white).fade(0.9 * (1 - ease(age, 0.05, 0.5))).cg)
        c.setLineWidth(3.5)
        c.strokeEllipse(in: CGRect(x: at.x - ring, y: at.y - ring, width: ring * 2, height: ring * 2))
        guard isReap else { continue }
        var dice = Dice(state: UInt64(n * 31 + 5))
        let tone = column < 4 ? Tint(0xffd45c) : column < 7 ? Tint(0xffb21c) : Tint(0xff8427)
        for _ in 0..<16 {
            let a = dice.between(0, 6.283), v = dice.between(70, 230), r = dice.between(2.5, 6)
            let p = CGPoint(x: at.x + cos(a) * v * age, y: at.y + sin(a) * v * age + 130 * age - 300 * age * age)
            c.setFillColor(tone.mix(white, dice.next() * 0.4).fade(1 - ease(age, 0.3, 0.9)).cg)
            c.fillEllipse(in: CGRect(x: p.x - r, y: p.y - r * 0.7, width: r * 2, height: r * 1.4))
        }
        let worth = words([("+\(column < 4 ? 2 : column < 7 ? 4 : 8)", white)], font(27, .heavy))
        c.text(worth, at.x - wide(worth) / 2, at.y + 34 + 58 * (1 - exp(-age * 4)), alpha: 1 - ease(age, 0.5, 1.0), shadow: 0.95)
    }

    let hand = pointer(t), visible = min(ease(t, 131.4, 131.9), 1 - ease(t, 162.2, 162.8))
    if visible > 0 {
        c.setAlpha(visible)
        c.translateBy(x: hand.x, y: ph - hand.y)
        c.scaleBy(x: 1.35 - 0.2 * beat, y: 1.35 - 0.2 * beat)
        c.beginPath()
        c.addLines(between: [(0, 0), (0, -17), (3.9, -13.4), (6.5, -19.4), (9.1, -18.2), (6.6, -12.3), (12, -12)].map { CGPoint(x: $0.0, y: $0.1) })
        c.closePath()
        let arrow = c.path!
        c.setShadow(offset: CGSize(width: 0, height: -2), blur: 5, color: Tint(0, 0.5).cg)
        c.setFillColor(Tint(0x101010).cg)
        c.fillPath()
        c.setShadow(offset: .zero, blur: 0, color: nil)
        c.addPath(arrow)
        c.setStrokeColor(white.cg)
        c.setLineWidth(1.5)
        c.setLineJoin(.round)
        c.strokePath()
    }
    c.restoreGState()
}

/// A word to each season, beside the window.
func says(_ c: CGContext, _ t: Double) {
    let all: [(Double, Double, String, String, [String])] = [
        (131.9, 139.7, "SPRING", "Native.", ["Every view is a real", "AppKit control."]),
        (139.9, 146.0, "SUMMER", "Total.", ["Every function ends.", "None can panic."]),
        (146.3, 162.2, "AUTUMN", "Proved.", ["The barn can’t overflow.", "The year always ends."]),
        (162.6, 168.4, "WINTER", "Kept.", ["Quit whenever you like.", "It’s all there in spring."]),
    ]
    for (from, to, over, big, small) in all where t > from && t < to {
        let a = between(t, from, to), slide = (1 - ease(t, from, from + 0.8)) * -46
        c.text(words([(over, gold)], font(24, .bold), spacing: 7), 96 + slide, 690, alpha: a, shadow: 0.8)
        c.text(words([(big, white)], font(112, .heavy), spacing: -3), 88 + slide * 1.5, 572, alpha: a, shadow: 0.75)
        for (n, line) in small.enumerated() {
            c.text(words([(line, cream)], font(37, .medium)), 96 + slide * 2, 500 - Double(n) * 50, alpha: a * ease(t, from + 0.25 + 0.15 * Double(n), from + 0.9 + 0.15 * Double(n)), shadow: 0.85)
        }
    }
}

let dim = Tint(0x8b93ad), key = Tint(0xff8fb1), type = Tint(0x7fd1ff), green = Tint(0x8fe388)
let code: [[(String, Tint)]] = [
    [("pub struct ", key), ("Vale", type), (" {", white)],
    [("    plots: ", white), ("Vec<Plot>", type), (",", white)],
    [("    coins: ", white), ("u32", type), (",", white)],
    [("    passed: ", white), ("u64", type), (",", white)],
    [("    …", dim)],
    [("    ghost ", key), ("barn", gold), (": { coins ≤ ", white), ("999999", green), (" },", white)],
    [("    ghost ", key), ("ends", gold), (": { passed < ", white), ("80000", green), (" },", white)],
    [("}", white)],
]

/// As much of a line as is typed by now.
func typed(_ line: [(String, Tint)], _ count: Int) -> [(String, Tint)] {
    var left = count
    return line.compactMap { text, color in
        defer { left -= text.count }
        return left > 0 ? (String(text.prefix(left)), color) : nil
    }
}

func opening(_ c: CGContext, _ t: Double) {
    let title = between(t, 122.7, 126.6, 0.8), rise = (1 - ease(t, 122.7, 124.2)) * -30
    c.middle(words([("Rattlekit", white)], font(176, .heavy), spacing: -5), 560 + rise, alpha: title, shadow: 0.7)
    c.middle(words([("Native Mac apps. ", cream), ("Proved.", gold)], font(50, .semibold)), 462 + rise * 1.6, alpha: title * ease(t, 123.6, 124.5), shadow: 0.8)

    let a = between(t, 126.5, 130.9, 0.6)
    guard a > 0 else { return }
    let lift = (1 - ease(t, 126.5, 127.3)) * -60 + ease(t, 130.2, 130.9) * 60
    c.saveGState()
    c.setAlpha(a)
    c.beginTransparencyLayer(auxiliaryInfo: nil)
    c.translateBy(x: 0, y: lift)
    c.card(CGRect(x: 420, y: 235, width: 1080, height: 610), 26, night.fade(0.94), edge: white.fade(0.14))
    for (n, color) in [Tint(0xff5f57), Tint(0xfebc2e), Tint(0x28c840)].enumerated() {
        c.setFillColor(color.cg)
        c.fillEllipse(in: CGRect(x: 448 + Double(n) * 30, y: 802, width: 16, height: 16))
    }
    c.middle(words([("vale/src/lib.rt", dim)], font(20, .medium)), 803)
    var count = Int((t - 127.0) * 78)
    for (n, line) in code.enumerated() {
        let part = typed(line, count)
        if !part.isEmpty { c.text(words(part, font(36, .medium, code: true)), 480, 728 - Double(n) * 61) }
        count -= line.reduce(0) { $0 + $1.0.count }
    }
    c.endTransparencyLayer()
    c.restoreGState()
}

func ending(_ c: CGContext, _ t: Double) {
    let a = between(t, 168.9, 175.7, 0.6)
    if a > 0 {
        c.saveGState()
        c.setAlpha(a)
        c.beginTransparencyLayer(auxiliaryInfo: nil)
        c.translateBy(x: 0, y: (1 - ease(t, 168.9, 169.8)) * -60)
        c.card(CGRect(x: 240, y: 330, width: 1440, height: 420), 26, night.fade(0.95), edge: white.fade(0.14))
        for (n, color) in [Tint(0xff5f57), Tint(0xfebc2e), Tint(0x28c840)].enumerated() {
            c.setFillColor(color.cg)
            c.fillEllipse(in: CGRect(x: 268 + Double(n) * 30, y: 708, width: 16, height: 16))
        }
        let mono = font(36, .medium, code: true)
        let command = typed([("$ ", green), ("rk prove examples/vale", white)], Int((t - 169.7) * 26))
        if !command.isEmpty { c.text(words(command, mono), 300, 624) }
        c.text(words([("Proving Vale, which takes about half a minute", dim)], font(30, .regular, code: true)), 300, 562, alpha: ease(t, 170.8, 171.0))
        let done = ease(t, 171.62, 171.8)
        c.text(words([("PROVED: ", green), ("nothing in Vale can panic, overflow or", white)], mono), 300, 474, alpha: done)
        c.text(words([("run forever, and its types' invariants always hold.", white)], mono), 300, 416, alpha: done)
        c.endTransparencyLayer()
        c.restoreGState()
    }
    let end = ease(t, 175.6, 176.6) , rise = (1 - ease(t, 175.6, 177)) * -30
    c.middle(words([("Rattlekit", white)], font(150, .heavy), spacing: -4), 640 + rise, alpha: end, shadow: 0.7)
    c.middle(words([("Mac apps in Rattle, for people and their agents.", cream)], font(44, .semibold)), 552 + rise * 1.4, alpha: end * ease(t, 176, 177), shadow: 0.85)
    let b = ease(t, 176.6, 177.4)
    if b > 0 {
        c.saveGState()
        c.setAlpha(b)
        c.beginTransparencyLayer(auxiliaryInfo: nil)
        c.card(CGRect(x: W / 2 - 250, y: 398, width: 500, height: 88), 22, night.fade(0.94), edge: white.fade(0.16))
        c.middle(words([("$ ", green), ("rk new my-app", white)], font(38, .medium, code: true)), 430)
        c.endTransparencyLayer()
        c.restoreGState()
    }
    c.middle(words([("Music: The Reaping Song", cream)], font(24, .medium)), 70, alpha: end * ease(t, 177.2, 178) * 0.9, shadow: 0.9)
}

// MARK: Frames

let c = CGContext(data: nil, width: Int(W), height: Int(H), bitsPerComponent: 8, bytesPerRow: Int(W) * 4, space: space,
                  bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
for frame in Int(CommandLine.arguments[3])!..<Int(CommandLine.arguments[4])! {
    autoreleasepool {
        let t = songStart + Double(frame) / rate
        c.saveGState()
        scene(c, W, H, season: season(t), drift: (t - songStart) * 0.028, time: t, horizon: 0.40, figure: 0.83)
        weather(c, t, front: false)
        // Darker at the edges, and on the left while there is text.
        let text = ease(t, 131.4, 132.4) * (1 - ease(t, 167.8, 168.8))
        gradient(c, [(0, Tint(0x0b0d1c, 0.62 * text)), (0.42, Tint(0x0b0d1c, 0.18 * text)), (1, Tint(0x0b0d1c, 0))], from: .zero, to: CGPoint(x: W, y: 0))
        let calm = 1 - text
        c.setFillColor(Tint(0x0b0d1c, 0.26 * calm).cg)
        c.fill(CGRect(x: 0, y: 0, width: W, height: H))
        glowEdge(c)
        opening(c, t)
        window(c, t)
        says(c, t)
        ending(c, t)
        weather(c, t, front: true)
        c.setFillColor(Tint(0, max(1 - ease(t, songStart, songStart + 0.7), ease(t, songEnd - 1.3, songEnd - 0.1))).cg)
        c.fill(CGRect(x: 0, y: 0, width: W, height: H))
        c.restoreGState()
        FileHandle.standardOutput.write(Data(bytesNoCopy: c.data!, count: Int(W * H) * 4, deallocator: .none))
    }
}

func glowEdge(_ c: CGContext) {
    let g = CGGradient(colorsSpace: space, colors: [Tint(0, 0).cg, Tint(0, 0).cg, Tint(0x05060f, 0.42).cg] as CFArray, locations: [0, 0.55, 1])!
    c.drawRadialGradient(g, startCenter: CGPoint(x: W / 2, y: H / 2), startRadius: 0, endCenter: CGPoint(x: W / 2, y: H / 2), endRadius: W * 0.62, options: [.drawsAfterEndLocation])
}
