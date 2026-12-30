// Makes the film's frames: film SHOTS BEATS FIRST END > raw BGRA, 1920 by 1080, 60 a second. make.sh has the whole of it.
import AppKit
import CoreGraphics
import CoreText
import Foundation
import ImageIO

let W = 1920.0, H = 1080.0, rate = 60.0
/// Where in the song the film starts and ends.
let songStart = 122.4, songEnd = 182.0
let shots = URL(fileURLWithPath: CommandLine.arguments[1])
let beats = try! String(contentsOfFile: CommandLine.arguments[2], encoding: .utf8).split(separator: "\n").map { Double($0)! }
let space = CGColorSpace(name: CGColorSpace.sRGB)!

// MARK: Small tools

struct Tint {
    var r, g, b, a: Double
    init(_ hex: UInt32, _ a: Double = 1) {
        (r, g, b) = (Double(hex >> 16 & 255) / 255, Double(hex >> 8 & 255) / 255, Double(hex & 255) / 255)
        self.a = a
    }
    func mix(_ o: Tint, _ t: Double) -> Tint {
        var c = self
        (c.r, c.g, c.b, c.a) = (r + (o.r - r) * t, g + (o.g - g) * t, b + (o.b - b) * t, a + (o.a - a) * t)
        return c
    }
    func fade(_ by: Double) -> Tint { var c = self; c.a *= by; return c }
    var cg: CGColor { CGColor(colorSpace: space, components: [r, g, b, a])! }
}

/// The same numbers each time.
struct Dice {
    var state: UInt64
    mutating func next() -> Double {
        state = state &+ 0x9e3779b97f4a7c15
        var n = state
        n = (n ^ (n >> 30)) &* 0xbf58476d1ce4e5b9
        n = (n ^ (n >> 27)) &* 0x94d049bb133111eb
        return Double((n ^ (n >> 31)) >> 11) / 9007199254740992
    }
    mutating func between(_ a: Double, _ b: Double) -> Double { a + (b - a) * next() }
}

func gradient(_ c: CGContext, _ stops: [(Double, Tint)], from: CGPoint, to: CGPoint) {
    let g = CGGradient(colorsSpace: space, colors: stops.map { $0.1.cg } as CFArray, locations: stops.map { CGFloat($0.0) })!
    c.drawLinearGradient(g, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
}

func glow(_ c: CGContext, _ at: CGPoint, _ radius: Double, _ stops: [(Double, Tint)]) {
    let g = CGGradient(colorsSpace: space, colors: stops.map { $0.1.cg } as CFArray, locations: stops.map { CGFloat($0.0) })!
    c.drawRadialGradient(g, startCenter: at, startRadius: 0, endCenter: at, endRadius: radius, options: [])
}

func ease(_ t: Double, _ a: Double, _ b: Double) -> Double {
    let x = min(1, max(0, (t - a) / (b - a)))
    return x * x * x * (x * (x * 6 - 15) + 10)
}
/// In between `a` and `b`, with this long to come and to go.
func between(_ t: Double, _ a: Double, _ b: Double, _ fade: Double = 0.5) -> Double { min(ease(t, a, a + fade), 1 - ease(t, b - fade, b)) }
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

/// As much of a line as is typed by now.
func typed(_ line: [(String, Tint)], _ count: Int) -> [(String, Tint)] {
    var left = count
    return line.compactMap { text, color in
        defer { left -= text.count }
        return left > 0 ? (String(text.prefix(left)), color) : nil
    }
}


/// The photographs of one app, in the order they were taken: "c" for its checks, "s" for `rk shake`.
var lists: [String: [URL]] = [:]
func photos(_ app: String, _ kind: String) -> [URL] {
    if let had = lists[app + kind] { return had }
    let all = try! FileManager.default.contentsOfDirectory(at: shots.appendingPathComponent(app), includingPropertiesForKeys: nil)
        .filter { $0.lastPathComponent.hasPrefix(kind) && $0.pathExtension == "png" }.sorted { $0.path < $1.path }
    lists[app + kind] = all
    return all
}
var images: [(URL, CGImage)] = []
func load(_ url: URL) -> CGImage {
    if let had = images.first(where: { $0.0 == url }) { return had.1 }
    let source = CGImageSourceCreateWithURL(url as CFURL, nil)!
    let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary)!
    images.append((url, image))
    if images.count > 20 { images.removeFirst() }
    return image
}
func photo(_ app: String, _ kind: String, _ n: Int) -> CGImage {
    let all = photos(app, kind)
    return load(all[min(max(0, n), all.count - 1)])
}

/// 1 on a beat, and gone before the next.
func pulse(_ t: Double, _ speed: Double = 7) -> Double { beats.last { $0 <= t }.map { exp(-(t - $0) * speed) } ?? 0 }

extension CGContext {
    /// Draws together what `draw` does, so that it fades and moves as one.
    func group(_ alpha: Double, x: Double = 0, y: Double = 0, _ draw: () -> Void) {
        guard alpha > 0.003 else { return }
        saveGState()
        setAlpha(alpha)
        beginTransparencyLayer(auxiliaryInfo: nil)
        translateBy(x: x, y: y)
        draw()
        endTransparencyLayer()
        restoreGState()
    }
    func window(_ image: CGImage, at: CGPoint, scale: Double, alpha: Double = 1) {
        guard alpha > 0.003 else { return }
        let w = Double(image.width) / 2 * scale, h = Double(image.height) / 2 * scale
        saveGState()
        setAlpha(alpha)
        let r = CGRect(x: at.x - w / 2, y: at.y - h / 2, width: w, height: h)
        let path = CGPath(roundedRect: r, cornerWidth: 15 * scale, cornerHeight: 15 * scale, transform: nil)
        saveGState()
        setShadow(offset: CGSize(width: 0, height: -24), blur: 64, color: Tint(0x02030a, 0.65).cg)
        setFillColor(white.cg)
        addPath(path)
        fillPath()
        restoreGState()
        addPath(path)
        clip()
        interpolationQuality = .high
        draw(image, in: r)
        restoreGState()
    }
    func panel(_ r: CGRect, _ title: String) {
        card(r, 20, night.fade(0.95), edge: white.fade(0.15))
        for (n, color) in [Tint(0xff5f57), Tint(0xfebc2e), Tint(0x28c840)].enumerated() {
            setFillColor(color.cg)
            fillEllipse(in: CGRect(x: r.minX + 24 + Double(n) * 24, y: r.maxY - 34, width: 13, height: 13))
        }
        let name = words([(title, dim)], font(18, .medium))
        text(name, r.midX - wide(name) / 2, r.maxY - 34)
    }
}

let night = Tint(0x10121f), white = Tint(0xffffff), cream = Tint(0xdfe4f5), gold = Tint(0xffcf5c)
let dim = Tint(0x8b93ad), pink = Tint(0xff8fb1), blue = Tint(0x7fd1ff), green = Tint(0x7ee28a), red = Tint(0xff6b6b)

// MARK: Behind it all

/// The two colours that light each part.
let lights: [(Double, Tint, Tint)] = [
    (122.4, Tint(0x6a4dff), Tint(0xff7a59)), (131.5, Tint(0x6a4dff), Tint(0xff7a59)), (133.0, Tint(0x2f6bff), Tint(0x7a4dff)), (140.8, Tint(0x2f6bff), Tint(0x7a4dff)),
    (141.3, Tint(0xd92b4b), Tint(0x7a2dff)), (145.9, Tint(0xb02b6b), Tint(0x5a2dff)), (146.3, Tint(0x16b879), Tint(0x1f7bff)), (149.5, Tint(0x16a0b8), Tint(0x5a4dff)),
    (153.8, Tint(0xff8a3c), Tint(0xc13cff)), (161.8, Tint(0xff8a3c), Tint(0xc13cff)), (163.2, Tint(0x7a4dff), Tint(0x1fa8ff)), (168.5, Tint(0x7a4dff), Tint(0x1fa8ff)),
    (169.6, Tint(0x12a88a), Tint(0x2f6bff)), (175.0, Tint(0x12a88a), Tint(0x2f6bff)), (176.4, Tint(0x6a4dff), Tint(0xff7a59)), (183, Tint(0x6a4dff), Tint(0xff7a59)),
]
func backdrop(_ c: CGContext, _ t: Double) {
    c.setFillColor(Tint(0x080914).cg)
    c.fill(CGRect(x: 0, y: 0, width: W, height: H))
    let n = max(0, lights.lastIndex { $0.0 <= t } ?? 0), next = min(n + 1, lights.count - 1)
    let part = lights[next].0 > lights[n].0 ? ease(t, lights[n].0, lights[next].0) : 0
    let one = lights[n].1.mix(lights[next].1, part), two = lights[n].2.mix(lights[next].2, part)
    let beat = 0.92 + 0.14 * pulse(t, 4)
    for (k, (color, x, y, r)) in [(one, 380.0, 860.0, 980.0), (two, 1600.0, 260.0, 1050.0), (one.mix(two, 0.5), 1100.0, 1000.0, 760.0), (two, 240.0, 80.0, 620.0)].enumerated() {
        let a = Double(k) * 1.7
        let at = CGPoint(x: x + 170 * sin(t * 0.31 + a), y: y + 110 * cos(t * 0.27 + a * 1.3))
        let strong = (k < 2 ? 0.52 : 0.26) * beat
        glow(c, at, r, [(0, color.fade(strong)), (0.45, color.fade(strong * 0.36)), (1, color.fade(0))])
    }
    // A sheet of dots, with a wave of light through it on the beat.
    let last = beats.last { $0 <= t } ?? t, front = (t - last) * 2600
    for i in 0...38 {
        for j in 0...21 {
            let x = Double(i) * 52 - 28, y = Double(j) * 52 - 6
            let far = abs(hypot(x - W / 2, y - H / 2) - front)
            let lit = far < 130 ? (1 - far / 130) * 0.22 * exp(-(t - last) * 3) : 0
            c.setFillColor(white.fade(0.055 + lit).cg)
            c.fillEllipse(in: CGRect(x: x, y: y, width: 3, height: 3))
        }
    }
    var dice = Dice(state: 11)
    for _ in 0..<70 {
        let x = dice.between(0, W), y0 = dice.between(0, H), speed = dice.between(8, 34), size = dice.between(1, 3.2), phase = dice.between(0, 6.3)
        let y = (y0 + t * speed).truncatingRemainder(dividingBy: H)
        c.setFillColor(white.fade(0.10 + 0.22 * (0.5 + 0.5 * sin(t * 1.7 + phase))).cg)
        c.fillEllipse(in: CGRect(x: x + 14 * sin(t * 0.6 + phase), y: y, width: size, height: size))
    }
}

/// What a part is about, at the top left.
func heading(_ c: CGContext, _ t: Double, _ from: Double, _ to: Double, _ big: String, _ small: String) {
    let a = between(t, from, to, 0.35), slide = (1 - ease(t, from, from + 0.6)) * -50
    let line = words([(big, white)], font(66, .heavy), spacing: -1.5)
    c.text(line, 72 + slide, 962, alpha: a, shadow: 0.6)
    c.text(words([(small, cream)], font(33, .medium)), 72 + slide + wide(line) + 30, 965, alpha: a * ease(t, from + 0.2, from + 0.7), shadow: 0.6)
}

// MARK: Start

let mono = font(24, .medium, code: true)

func opening(_ c: CGContext, _ t: Double) {
    let title = between(t, 122.6, 127.4, 0.6), rise = (1 - ease(t, 122.6, 124)) * -34
    c.middle(words([("RattleView", white)], font(190, .heavy), spacing: -6), 560 + rise, alpha: title, shadow: 0.6)
    c.middle(words([("Build native Mac apps. ", cream), ("Prove their logic.", gold)], font(52, .semibold)), 452 + rise * 1.6, alpha: title * ease(t, 123.4, 124.3), shadow: 0.7)
    c.middle(words([("The Mac kit for Rattle, Anthropic’s language with proofs", dim.mix(white, 0.35))], font(30, .medium)), 384 + rise * 2, alpha: title * ease(t, 124.3, 125.1), shadow: 0.7)

    let a = between(t, 127.2, 132.5, 0.45)
    c.group(a, y: (1 - ease(t, 127.2, 128)) * -60) {
        c.panel(CGRect(x: 330, y: 300, width: 1260, height: 470), "Terminal")
        let big = font(38, .medium, code: true)
        func line(_ n: Int, _ pieces: [(String, Tint)], _ at: Double, typing: Bool) {
            let part = typing ? typed(pieces, Int((t - at) * 24)) : (t >= at ? pieces : [])
            if !part.isEmpty { c.text(words(part, big), 384, 660 - Double(n) * 60) }
        }
        line(0, [("$ ", green), ("rk new tea", white)], 127.8, typing: true)
        line(1, [("Made tea. Next: rk run tea, or rk check tea", dim)], 128.73, typing: false)
        line(2, [("$ ", green), ("ls tea", white)], 129.3, typing: true)
        line(3, [("AGENTS.md   CLAUDE.md   rk.toml   src", cream)], 130.0, typing: false)
        line(5, [("$ ", green), ("open -t tea/src/lib.rt", white)], 130.6, typing: true)
    }
}

// MARK: One app, from its first line to its proof

typealias Line = [(String, Tint)]
/// Colours for a line of Rattle.
func colored(_ line: String) -> Line {
    let words = try! NSRegularExpression(pattern: #"("[^"]*")|(#\[total\])|\b(fn|match|self|let|vec|true|mut)\b|\b([A-Z]\w*)|\b(\d+)\b|\b([a-z_]+)(?=\()"#)
    let all = line as NSString
    var out: Line = [], at = 0
    for m in words.matches(in: line, range: NSRange(location: 0, length: all.length)) {
        if m.range.location > at { out.append((all.substring(with: NSRange(location: at, length: m.range.location - at)), cream)) }
        let color = [green, dim, pink, blue, gold, Tint(0xc9b1ff)][(1...6).first { m.range(at: $0).location != NSNotFound }! - 1]
        out.append((all.substring(with: m.range), color))
        at = m.range.location + m.range.length
    }
    if at < all.length { out.append((all.substring(from: at), cream)) }
    return out
}
/// Each line, and when it starts to be typed. 0 is there from the start.
let viewCode: [(String, Double)] = [
    ("fn view(&self) -> View {", 0), ("    column(vec![", 0),
    ("        symbol(\"cup.and.saucer.fill\", \"Tea\", Font::Large, Color::Orange),", 132.9),
    ("        styled(clock(self.left), Font::Large, Color::Normal),", 133.85),
    ("        row(vec![", 134.7), ("            button(GREEN, \"Green\", true),", 134.8), ("            button(BLACK, \"Black\", true),", 135.05), ("            button(MINT, \"Mint\", true),", 135.3), ("        ]),", 135.55),
    ("    ])", 0), ("}", 0),
]
let tick = 137.1
let updateCode: [(String, Double)] = [
    ("fn update(&mut self, event: Event) {", 0), ("    match event {", 0),
    ("        Event::Click { id: GREEN, .. } => self.left = 120,", 136.4), ("        Event::Click { id: BLACK, .. } => self.left = 240,", 136.65), ("        Event::Click { id: MINT, .. } => self.left = 300,", 136.9),
    ("        Event::Tick { .. } => self.left -= 1,", tick),
    ("        _ => {}", 0), ("    }", 0), ("}", 0),
]
let stages = [133.724, 134.583, 135.86]
let clicked = 138.275, counting = 138.55, zero = 141.05, refused = 141.224, fixing = 143.314, again = 144.567, proved = 146.216

func editor(_ c: CGContext, _ t: Double) {
    let a = between(t, 132.3, 149.2, 0.4)
    c.group(a, x: ease(t, 148.7, 149.2) * -120, y: (1 - ease(t, 132.3, 132.9)) * -60) {
        c.panel(CGRect(x: 70, y: 372, width: 1150, height: 536), "tea/src/lib.rt")
        for (code, from, to) in [(viewCode, 0, 136.2), (updateCode, 136.2, 999)] where t >= from && t < to {
            let come = from == 0 ? 1 : ease(t, from, from + 0.3)
            for (n, (line, at)) in code.enumerated() {
                let y = 832 - Double(n) * 39 + (1 - come) * -40
                let isTick = at == tick
                if isTick && t >= refused && t < fixing + 0.1 {
                    let flash = 0.20 + 0.35 * exp(-(t - refused) * 4)
                    c.setFillColor(red.fade(flash).cg)
                    c.fill(CGRect(x: 72, y: y - 12, width: 1146, height: 38))
                    c.setFillColor(red.cg)
                    c.fill(CGRect(x: 72, y: y - 12, width: 6, height: 38))
                }
                if isTick && t >= proved {
                    c.setFillColor(green.fade(0.14 + 0.4 * exp(-(t - proved) * 3)).cg)
                    c.fill(CGRect(x: 72, y: y - 12, width: 1146, height: 38))
                    c.setFillColor(green.cg)
                    c.fill(CGRect(x: 72, y: y - 12, width: 6, height: 38))
                }
                var part = colored(line)
                if isTick && t >= fixing {
                    let head = "        Event::Tick { .. } => self.left "
                    part = typed(colored(head + "= self.left.saturating_sub(1),"), head.count + Int((t - fixing) * 34))
                } else if at > 0 {
                    part = typed(part, Int((t - at) * 105))
                }
                if !part.isEmpty { c.text(words(part, mono), 104, y, alpha: come) }
            }
        }
    }
}

func terminal(_ c: CGContext, _ t: Double) {
    let a = between(t, 132.6, 149.2, 0.4)
    c.group(a, x: ease(t, 148.7, 149.2) * -120, y: (1 - ease(t, 132.6, 133.2)) * -60) {
        let edge = CGRect(x: 70, y: 60, width: 1150, height: 284)
        c.panel(edge, "Terminal")
        var lines: [Line] = []
        let run = { (at: Double, command: String) in if t >= at { lines.append(typed([("$ ", green), (command, white)], 2 + Int((t - at) * 50))) } }
        if t < 139.7 {
            run(133.1, "rk live tea")
            for (n, at) in (stages + [137.88]).enumerated() where t >= at { lines.append([("Built in \(n == 0 ? "3.1" : "0.4") s, and open", dim)]) }
        } else if t < again {
            run(139.85, "rk prove tea")
            if t >= 140.35 { lines.append([("Proving tea, which takes about half a minute", dim)]) }
            if t >= refused {
                lines.append([("tea/src/lib.rt:56: ", white), ("this could go below what its type holds", red)])
                lines.append([("    Event::Tick { .. } => self.left -= 1,", cream)])
                lines.append([("    needs: 1 ≤ self.left", gold)])
            }
        } else {
            run(again, "rk prove tea")
            if t >= again + 0.45 { lines.append([("Proving tea, which takes about half a minute", dim)]) }
            if t >= proved {
                lines.append([("PROVED: ", green), ("nothing in tea can panic, overflow or run forever,", white)])
                lines.append([("and its types' invariants always hold.", white)])
            }
        }
        for (n, line) in lines.enumerated() where !line.isEmpty { c.text(words(line, mono), 104, 266 - Double(n) * 41) }
        if t >= proved {
            let flash = exp(-(t - proved) * 2.5)
            c.addPath(CGPath(roundedRect: edge, cornerWidth: 20, cornerHeight: 20, transform: nil))
            c.setStrokeColor(green.fade(0.35 + 0.65 * flash).cg)
            c.setLineWidth(2 + 5 * flash)
            c.strokePath()
        }
    }
}

func pointer(_ c: CGContext, _ at: CGPoint, _ press: Double, alpha: Double) {
    guard alpha > 0.003 else { return }
    c.saveGState()
    c.setAlpha(alpha)
    c.translateBy(x: at.x, y: at.y)
    c.scaleBy(x: 2.1 - 0.4 * press, y: 2.1 - 0.4 * press)
    c.addLines(between: [(0, 0), (0, -17), (3.9, -13.4), (6.5, -19.4), (9.1, -18.2), (6.6, -12.3), (12, -12)].map { CGPoint(x: $0.0, y: $0.1) })
    c.closePath()
    let arrow = c.path!
    c.setShadow(offset: CGSize(width: 0, height: -2), blur: 5, color: Tint(0, 0.5).cg)
    c.setFillColor(Tint(0x101010).cg)
    c.fillPath()
    c.addPath(arrow)
    c.setStrokeColor(white.cg)
    c.setLineWidth(1.5)
    c.strokePath()
    c.restoreGState()
}

/// Where the button was that the checks clicked first, from the window's top left.
let button: CGPoint = {
    let log = try! String(contentsOf: shots.appendingPathComponent("tea/log"), encoding: .utf8)
    let n = log.split(separator: "\n").first { $0.hasPrefix("PLACE 0 ") }!.split(separator: " ").map { Double($0) ?? 0 }
    return CGPoint(x: n[2], y: n[3])
}()

func tea(_ c: CGContext, _ t: Double) {
    let stage = stages.lastIndex { $0 <= t }.map { $0 + 1 } ?? 0
    // One photograph a tick: the first shows 2:00, and the last 0:00.
    let ticks = Int(120 * min(1, max(0, (t - counting) / (zero - counting))))
    let image = t < clicked ? photo("stage\(stage)", "c", 0) : photo("tea", "c", 1 + ticks)
    let come = ease(t, 132.7, 133.3), go = ease(t, 148.7, 149.3)
    let new = ([clicked] + stages).filter { $0 <= t }.max().map { exp(-(t - $0) * 9) } ?? 0
    let shiver = t >= refused ? 14 * sin((t - refused) * 55) * exp(-(t - refused) * 7) : 0
    let scale = 1.92 * (0.9 + 0.1 * come) * (1 + 0.022 * new), at = CGPoint(x: 1556 + shiver + go * 200, y: 575 + 6 * sin(t * 0.9))
    c.window(image, at: at, scale: scale, alpha: come * (1 - go))
    let corner = CGPoint(x: at.x - Double(image.width) / 4 * scale, y: at.y + Double(image.height) / 4 * scale)
    let to = CGPoint(x: corner.x + button.x * scale, y: corner.y - button.y * scale), x = ease(t, 137.4, 138.2)
    pointer(c, CGPoint(x: 1720 + (to.x - 1720) * x, y: 240 + (to.y - 240) * x), t > clicked ? exp(-(t - clicked) * 9) : 0, alpha: min(ease(t, 137.3, 137.6), 1 - ease(t, 139.2, 139.6)))

    // What it comes to, under the window.
    let bad = between(t, refused, fixing + 0.9, 0.2), good = between(t, proved, 149.1, 0.2)
    func badge(_ text: String, _ color: Tint, _ alpha: Double, _ since: Double) {
        guard alpha > 0.003 else { return }
        let line = words([(text, night)], font(46, .heavy), spacing: 1), w = wide(line) + 72, s = 1 + 0.35 * exp(-(t - since) * 9)
        c.saveGState()
        c.translateBy(x: 1556, y: 210)
        c.scaleBy(x: s, y: s)
        c.group(alpha) {
            c.card(CGRect(x: -w / 2, y: -46, width: w, height: 92), 46, color, edge: white.fade(0.3))
            c.text(line, -wide(line) / 2, -16)
        }
        c.restoreGState()
    }
    if t >= proved && t < proved + 1.8 {
        let age = t - proved
        var dice = Dice(state: 5)
        for _ in 0..<130 {
            let a = dice.between(0, 6.283), v = dice.between(240, 1000), r = dice.between(3, 8), tone = dice.next()
            let far = v * (1 - exp(-age * 2.4)) / 1.6
            c.setFillColor(green.mix(tone > 0.6 ? gold : white, dice.next() * 0.7).fade(1 - ease(age, 0.5, 1.7)).cg)
            c.fillEllipse(in: CGRect(x: 1556 + cos(a) * far - r, y: 210 + sin(a) * far - 160 * age * age - r, width: r * 2, height: r * 2))
        }
    }
    badge("BUG FOUND", red, bad, refused)
    badge("PROVED", green, good, proved)
}

// MARK: Many apps

/// Each example, its middle on a wide wall, and its size.
let wall: [(String, Double, Double, Double)] = [
    ("diary", 930, 690, 0.78), ("todo", 330, 700, 0.74), ("sketch", 1520, 700, 0.72), ("spending", 210, 250, 0.7), ("weather", 1330, 262, 0.8), ("vale", 620, 262, 0.52),
    ("notes", 1010, 340, 0.44), ("countdown", 1010, 130, 0.76), ("water", 1690, 330, 0.8), ("counter", 1690, 110, 0.8),
]
let shakeStart = 149.142, shakeEnd = 153.716
func shaking(_ c: CGContext, _ t: Double) {
    guard t > shakeStart - 0.4, t < shakeEnd + 0.4 else { return }
    let go = ease(t, shakeEnd - 0.1, shakeEnd + 0.35)
    var steps = 0
    c.saveGState()
    let near = 0.94 + 0.05 * (t - shakeStart) / 7
    c.translateBy(x: W / 2, y: 480)
    c.scaleBy(x: near, y: near)
    c.translateBy(x: -W / 2, y: -480)
    for (n, (app, x, y, size)) in wall.enumerated() {
        let from = shakeStart - 0.25 + Double(n) * 0.12, come = ease(t, from, from + 0.45)
        let count = photos(app, "s").count, at = min(count - 1, max(0, Int((t - from) / (shakeEnd - from) * Double(count))))
        if t >= from { steps += at + 1 }
        let out = (1 - come) * 500 + go * 300, a = atan2(y - 480, x - 961)
        let step = (t - from) / (shakeEnd - from) * Double(count)
        let kick = exp(-(step - floor(step)) * 5) * 2.5
        var dice = Dice(state: UInt64(at * 7 + n))
        c.window(photo(app, "s", at), at: CGPoint(x: x + cos(a) * out + dice.between(-1, 1) * kick, y: y + sin(a) * out + dice.between(-1, 1) * kick), scale: size, alpha: come * (1 - go))
    }
    c.restoreGState()
    let line = words([("\(steps)", gold), (" random steps, and every control was right", white)], .monospacedDigitSystemFont(ofSize: 36, weight: .bold))
    c.group(between(t, shakeStart + 0.4, shakeEnd + 0.2, 0.3)) {
        let x = W - 72 - 40 - wide(line)
        c.card(CGRect(x: x - 40, y: 944, width: wide(line) + 80, height: 74), 37, night.fade(0.94), edge: white.fade(0.2))
        c.text(line, x, 968)
    }
}

struct Part { let from: Double, app: String, kind: String, first: Int, last: Int, scale: Double, big: String, small: [String] }
let parts: [Part] = [
    Part(from: 153.716, app: "spending", kind: "c", first: 0, last: 37, scale: 1.75, big: "Tables", small: ["A million rows, if you like.", "Fields that refuse a wrong number."]),
    Part(from: 154.97, app: "sketch", kind: "c", first: 0, last: 999, scale: 1.35, big: "Drawing", small: ["Lines, shapes and text.", "Mouse, trackpad and keys."]),
    Part(from: 156.224, app: "todo", kind: "c", first: 50, last: 72, scale: 1.5, big: "Drag and drop", small: ["Rows, files and pictures.", "Menus and questions, too."]),
    Part(from: 157.478, app: "water", kind: "c", first: 40, last: 49, scale: 1.6, big: "The menu bar", small: ["An app can live there.", "Tabs, sliders and charts."]),
    Part(from: 158.732, app: "weather", kind: "c", first: 0, last: 999, scale: 1.75, big: "The network", small: ["Ask any server. A broken answer", "can’t crash it: that’s proved."]),
    Part(from: 159.962, app: "diary", kind: "c", first: 0, last: 30, scale: 1.35, big: "Dates, pictures", small: ["Saved for you,", "and there again tomorrow."]),
    Part(from: 161.239, app: "vale", kind: "g", first: 0, last: 46, scale: 1.2, big: "Even a game", small: ["Pictures that can be clicked,", "and a clock that runs."]),
]
/// A piece of the menu bar, with what the app has there.
func menuBar(_ c: CGContext, _ count: String, _ x: Double, alpha: Double) {
    c.group(alpha) {
        c.card(CGRect(x: x - 400, y: 858, width: 840, height: 56), 16, night.fade(0.92), edge: white.fade(0.2))
        let symbol = NSImage(systemSymbolName: Int(count)! >= 8 ? "drop.fill" : "drop", accessibilityDescription: nil)!
            .withSymbolConfiguration(.init(pointSize: 26, weight: .semibold).applying(.init(paletteColors: [.white])))!
        c.draw(symbol.cgImage(forProposedRect: nil, context: nil, hints: [.interpolation: NSImageInterpolation.high.rawValue])!, in: CGRect(x: x + 96, y: 871, width: 30 * symbol.size.width / symbol.size.height, height: 30))
        c.text(words([(count, white)], .monospacedDigitSystemFont(ofSize: 28, weight: .semibold)), x + 128, 876)
        c.text(words([("Fri Jan 2   9:41 AM", cream)], font(26, .medium)), x + 184, 876)
    }
}
func built(_ c: CGContext, _ t: Double) {
    for (n, p) in parts.enumerated() {
        let to = n + 1 < parts.count ? parts[n + 1].from : 162.447
        guard t > p.from - 0.05, t < to + 0.2 else { continue }
        let a = min(ease(t, p.from - 0.05, p.from + 0.22), 1 - ease(t, to - 0.12, to + 0.12)), side = (1 - ease(t, p.from - 0.05, p.from + 0.5))
        let last = min(p.last, photos(p.app, p.kind).count - 1)
        let at = p.first + Int(Double(last - p.first + 1) * min(0.999, max(0, (t - p.from - 0.1) / (to - p.from - 0.35))))
        c.window(photo(p.app, p.kind, at), at: CGPoint(x: 1290 + side * 220, y: p.app == "water" ? 540 : 470), scale: p.scale * (1 + 0.03 * (t - p.from)), alpha: a)
        if p.app == "water" { menuBar(c, "\(at < 48 ? at - 39 : at - 40)", 1290 + side * 220, alpha: a) }
        c.text(words([(p.big, white)], font(84, .heavy), spacing: -2.5), 76 - side * 90, 540, alpha: a, shadow: 0.6)
        for (k, line) in p.small.enumerated() { c.text(words([(line, cream)], font(35, .medium)), 80 - side * 150, 470 - Double(k) * 48, alpha: a, shadow: 0.6) }
    }
}

// MARK: Agents, the commands, and the end

let guide: [(String, Double)] = [
    ("# For coding agents", 0), ("", 0),
    ("Read `rk reference` before you write code.", 0), ("It prints the whole API.", 0), ("", 0),
    ("## The loop", 0), ("", 0),
    ("1. Change `src/lib.rt`, and the steps in `checks`", 1), ("   along with it.", 1),
    ("2. `rk check` builds it, does the steps in its real", 2), ("   window, and prints PASS or FAIL for each.", 2),
    ("3. `rk shake . 300 1` uses it at random, and finds", 3), ("   what the steps don't.", 3),
    ("4. `rk prove` proves that nothing in it can panic,", 4), ("   overflow or run forever.", 4),
]
func agents(_ c: CGContext, _ t: Double) {
    let a = between(t, 162.5, 168.9, 0.45), slide = (1 - ease(t, 162.5, 163.3))
    c.group(a, x: slide * -60) {
        c.text(words([("Made for people.", white)], font(78, .heavy), spacing: -2.5), 90, 760, shadow: 0.6)
        c.text(words([("And their agents.", gold)], font(78, .heavy), spacing: -2.5), 90, 668, alpha: ease(t, 163.1, 163.6), shadow: 0.6)
        for (n, (big, small)) in [("Claude Code and Codex know the way", "rk new writes them an AGENTS.md and a CLAUDE.md"), ("The whole API on one page", "rk reference prints it"), ("Answers an agent can act on", "The file, the line, and what is needed")].enumerated() {
            let from = 163.724 + Double(n) * 0.836, b = ease(t, from, from + 0.35), y = 530 - Double(n) * 128
            c.setFillColor(gold.fade(b).cg)
            c.fill(CGRect(x: 92, y: y - 46, width: 5, height: 84 * b))
            c.text(words([(big, white)], font(36, .bold)), 122, y, alpha: b, shadow: 0.6)
            c.text(words([(small, cream)], font(28, .regular)), 122, y - 40, alpha: b, shadow: 0.6)
        }
    }
    c.group(a, x: slide * 90) {
        c.panel(CGRect(x: 930, y: 175, width: 910, height: 730), "tea/AGENTS.md")
        let now = Int((t - 164.14) / 0.836) + 1
        for (n, (line, part)) in guide.enumerated() {
            let y = 822 - Double(n) * 42
            if Double(now) == part, t > 164.14 {
                c.setFillColor(gold.fade(0.13).cg)
                c.fill(CGRect(x: 932, y: y - 13, width: 906, height: 42))
            }
            let pieces: Line = line.hasPrefix("#") ? [(line, pink)] : line.split(separator: "`", omittingEmptySubsequences: false).enumerated().map { (String($0.element), $0.offset % 2 == 1 ? green : cream) }
            c.text(words(pieces, mono), 968, y)
        }
    }
}

let commands = [
    ("rk new", "starts an app that already works"), ("rk live", "opens it again each time you save"), ("rk check", "clicks and types in its real window"), ("rk shake", "uses it at random, and watches every control"),
    ("rk prove", "proves that it can’t panic, overflow or run forever"), ("rk compare", "sends 100,000 random events to both builds"), ("rk ship", "signs and notarises it for other Macs"),
]
func tools(_ c: CGContext, _ t: Double) {
    let a = between(t, 168.9, 175.8, 0.4)
    c.group(a) {
        c.middle(words([("One tool, from first line to finished app", white)], font(62, .heavy), spacing: -1.5), 905, shadow: 0.6)
        for (n, (name, what)) in commands.enumerated() {
            let from = 169.552 + Double(n) * 0.836, b = ease(t, from - 0.1, from + 0.25), y = 762 - Double(n) * 104
            let r = CGRect(x: 280 - (1 - b) * 120, y: y - 34, width: 1360, height: 88), new = t >= from ? exp(-(t - from) * 3) : 0
            c.group(b) {
                c.card(r, 20, night.fade(0.9).mix(Tint(0x1f5f58, 0.95), new), edge: green.fade(0.16 + 0.8 * new))
                c.text(words([(name, green)], font(40, .bold, code: true)), r.minX + 44, y + 1)
                c.text(words([(what, white)], font(36, .medium)), r.minX + 370, y + 2)
            }
        }
    }
}

func ending(_ c: CGContext, _ t: Double) {
    let a = ease(t, 175.7, 176.5), rise = (1 - ease(t, 175.7, 177)) * -34
    c.middle(words([("RattleView", white)], font(190, .heavy), spacing: -6), 600 + rise, alpha: a, shadow: 0.6)
    c.middle(words([("Build native Mac apps. ", cream), ("Prove their logic.", gold)], font(52, .semibold)), 496 + rise * 1.5, alpha: a * ease(t, 176.2, 177), shadow: 0.7)
    c.group(ease(t, 177, 177.7)) {
        c.card(CGRect(x: W / 2 - 270, y: 330, width: 540, height: 96), 24, night.fade(0.94), edge: white.fade(0.2))
        c.middle(words(typed([("$ ", green), ("rk new my-app", white)], Int((t - 177.4) * 20)) + [("▏", gold.fade(sin(t * 8) > 0 ? 1 : 0))], font(42, .medium, code: true)), 364)
    }
    c.middle(words([("Real windows, code and results, speeded up. Proofs are about an app’s Rattle source.   Music: The Reaping Song", cream)], font(23, .medium)), 64, alpha: ease(t, 177.6, 178.4) * 0.8, shadow: 0.7)
}

// MARK: Frames

let c = CGContext(data: nil, width: Int(W), height: Int(H), bitsPerComponent: 8, bytesPerRow: Int(W) * 4, space: space,
                  bitmapInfo: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)!
for frame in stride(from: Int(CommandLine.arguments[3])!, to: Int(CommandLine.arguments[4])!, by: CommandLine.arguments.count > 5 ? Int(CommandLine.arguments[5])! : 1) {
    autoreleasepool {
        let t = songStart + Double(frame) / rate
        c.saveGState()
        backdrop(c, t)
        opening(c, t)
        heading(c, t, 132.4, 139.5, "Write it.", "Save, and it opens again, where it was.")
        heading(c, t, 139.7, 145.9, "Prove it.", "What happens one second after 0:00?")
        heading(c, t, 146.1, 149.0, "Proved.", "For every event, in any order.")
        heading(c, t, 149.2, 153.6, "Shake it.", "Ten apps, used at random.")
        heading(c, t, 153.8, 162.3, "Build with it.", "What Mac apps are made of.")
        editor(c, t)
        terminal(c, t)
        tea(c, t)
        shaking(c, t)
        built(c, t)
        agents(c, t)
        tools(c, t)
        ending(c, t)
        c.setFillColor(Tint(0, max(1 - ease(t, songStart, songStart + 0.5), ease(t, songEnd - 1.3, songEnd - 0.1))).cg)
        c.fill(CGRect(x: 0, y: 0, width: W, height: H))
        c.restoreGState()
        FileHandle.standardOutput.write(Data(bytesNoCopy: c.data!, count: Int(W * H) * 4, deallocator: .none))
    }
}
