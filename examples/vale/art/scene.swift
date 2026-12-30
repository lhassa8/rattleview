// The vale in any season, drawn from nothing but numbers. The app's pictures use it, and the film's backdrop.
import CoreGraphics
import Foundation

let space = CGColorSpace(name: CGColorSpace.sRGB)!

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

struct Look {
    var top, middle, low: Tint
    var sun, glow: Tint
    var sunHeight: Double
    var far, hills, near: Tint
    var fieldA, fieldB: Tint
    var leaves: Tint
    var snow: Double

    func mix(_ o: Look, _ t: Double) -> Look {
        func m(_ k: KeyPath<Look, Tint>) -> Tint { self[keyPath: k].mix(o[keyPath: k], t) }
        return Look(top: m(\.top), middle: m(\.middle), low: m(\.low), sun: m(\.sun), glow: m(\.glow), sunHeight: sunHeight + (o.sunHeight - sunHeight) * t,
                    far: m(\.far), hills: m(\.hills), near: m(\.near), fieldA: m(\.fieldA), fieldB: m(\.fieldB), leaves: m(\.leaves), snow: snow + (o.snow - snow) * t)
    }
}

let seasons: [Look] = [
    // Spring, summer, autumn, winter.
    Look(top: Tint(0x5fb4e6), middle: Tint(0xb9e2f0), low: Tint(0xffe9d2), sun: Tint(0xfffbe8), glow: Tint(0xfff0c0), sunHeight: 0.62,
         far: Tint(0x9cc4cf), hills: Tint(0x7fb98a), near: Tint(0x4f9a5b), fieldA: Tint(0x8fc65e), fieldB: Tint(0x7a5a3c), leaves: Tint(0xf5b5cb), snow: 0),
    Look(top: Tint(0x2f8fdc), middle: Tint(0x8fd0f2), low: Tint(0xffefb8), sun: Tint(0xffffff), glow: Tint(0xffe680), sunHeight: 0.80,
         far: Tint(0x7fb0c4), hills: Tint(0x5ea668), near: Tint(0x2f7d45), fieldA: Tint(0xd9c74e), fieldB: Tint(0x86ad42), leaves: Tint(0x3f9150), snow: 0),
    Look(top: Tint(0x3a2857), middle: Tint(0xc9553f), low: Tint(0xffc766), sun: Tint(0xffe9b0), glow: Tint(0xff9a3c), sunHeight: 0.42,
         far: Tint(0x8a4a5c), hills: Tint(0x8c4a3a), near: Tint(0x5b3226), fieldA: Tint(0xf0b03c), fieldB: Tint(0xc4762a), leaves: Tint(0xe0632a), snow: 0),
    Look(top: Tint(0x16233f), middle: Tint(0x5f83b5), low: Tint(0xf0d9e2), sun: Tint(0xfff6f2), glow: Tint(0xf7c9d2), sunHeight: 0.40,
         far: Tint(0x8ba3c7), hills: Tint(0xb9cbe2), near: Tint(0xdfe9f5), fieldA: Tint(0xf4f8fd), fieldB: Tint(0xc9d8ea), leaves: Tint(0xe9f1fa), snow: 1),
]

/// 0 is the middle of spring, 1 of summer, and so on; 4 is spring again.
func look(_ season: Double) -> Look {
    let at = season.truncatingRemainder(dividingBy: 4), first = Int(at)
    let t = at - Double(first)
    return seasons[first].mix(seasons[(first + 1) % 4], t * t * (3 - 2 * t))
}

func gradient(_ c: CGContext, _ stops: [(Double, Tint)], from: CGPoint, to: CGPoint) {
    let g = CGGradient(colorsSpace: space, colors: stops.map { $0.1.cg } as CFArray, locations: stops.map { CGFloat($0.0) })!
    c.drawLinearGradient(g, start: from, end: to, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
}

func glow(_ c: CGContext, _ at: CGPoint, _ radius: Double, _ stops: [(Double, Tint)]) {
    let g = CGGradient(colorsSpace: space, colors: stops.map { $0.1.cg } as CFArray, locations: stops.map { CGFloat($0.0) })!
    c.drawRadialGradient(g, startCenter: at, startRadius: 0, endCenter: at, endRadius: radius, options: [])
}

/// A line of hills: `x` in heights of the picture, so that wider pictures show more of them.
func ridge(_ x: Double, _ seed: Double, _ rough: Double) -> Double {
    sin(x * 1.7 + seed) * 0.5 + sin(x * 3.1 + seed * 2.3) * 0.28 + sin(x * 6.7 + seed * 0.7) * 0.13 * rough + sin(x * 14.3 + seed * 3.1) * 0.06 * rough
}

/// Fills `c`, whose origin is at the bottom left. `drift` moves the near things more than the far ones. `time` is in seconds.
func scene(_ c: CGContext, _ w: Double, _ h: Double, season: Double, drift: Double = 0, time: Double = 0, horizon: Double = 0.42, figure: Double? = nil) {
    let l = look(season)
    gradient(c, [(0, l.low), (0.45, l.middle), (1, l.top)], from: CGPoint(x: 0, y: h * horizon * 0.9), to: CGPoint(x: 0, y: h))
    let sun = CGPoint(x: w * 0.70 - drift * h * 0.05, y: h * (horizon + (1 - horizon) * l.sunHeight * 0.82))
    glow(c, sun, h * 0.95, [(0, l.glow.fade(0.75)), (0.25, l.glow.fade(0.35)), (1, l.glow.fade(0))])
    glow(c, sun, h * 0.085, [(0, l.sun), (0.86, l.sun), (1, l.sun.fade(0))])

    // Clouds, each some soft ovals with a flat foot.
    var dice = Dice(state: 7)
    for i in 0..<9 {
        let x = (dice.next() * (w / h + 1) + time * 0.006 * (1 + Double(i % 3)) - drift * 0.08).truncatingRemainder(dividingBy: w / h + 1) - 0.5
        let y = horizon + (1 - horizon) * dice.between(0.45, 0.95), size = dice.between(0.05, 0.12)
        let tint = l.low.mix(Tint(0xffffff), 0.55 - 0.35 * abs(season - 2 < 1 && season > 1.2 ? 1 : 0)).fade(0.20)
        for _ in 0..<9 {
            let dx = dice.between(-1.5, 1.5) * size, r = size * dice.between(0.35, 0.75) * (1.2 - abs(dx) / size * 0.5)
            c.saveGState()
            c.translateBy(x: (x + dx) * h, y: (y + r * 0.25) * h)
            c.scaleBy(x: 1.5, y: 0.55)
            glow(c, .zero, r * h, [(0, tint), (0.6, tint.fade(0.6)), (1, tint.fade(0))])
            c.restoreGState()
        }
    }

    func hill(_ base: Double, _ high: Double, _ seed: Double, _ rough: Double, _ speed: Double, _ color: Tint, _ foot: Tint) -> (Double) -> Double {
        let y = { (px: Double) in (base + high * ridge(px / h + drift * speed, seed, rough)) * h }
        c.saveGState()
        c.beginPath()
        c.move(to: CGPoint(x: 0, y: 0))
        for px in stride(from: 0, through: w + 3, by: 3) { c.addLine(to: CGPoint(x: px, y: y(px))) }
        c.addLine(to: CGPoint(x: w + 3, y: 0))
        c.clip()
        gradient(c, [(0, color), (1, foot)], from: CGPoint(x: 0, y: (base + high) * h), to: CGPoint(x: 0, y: (base - high * 1.6) * h))
        c.restoreGState()
        return y
    }
    let haze = l.low
    _ = hill(horizon + 0.16, 0.10, 1.0, 1.0, 0.10, l.far.mix(haze, 0.35), haze.mix(l.far, 0.35))
    _ = hill(horizon + 0.07, 0.07, 4.2, 0.8, 0.20, l.far.mix(l.hills, 0.4), haze.mix(l.hills, 0.55))
    let mid = hill(horizon - 0.01, 0.05, 2.6, 0.4, 0.38, l.hills, l.hills.mix(l.near, 0.6))

    // Trees along the middle hills.
    dice = Dice(state: 21)
    for _ in 0..<Int(26 * max(1, w / h / 2)) {
        let px = (dice.next() * (w / h + 0.6) - drift * 0.38).truncatingRemainder(dividingBy: w / h + 0.6) * h
        let x = px < -0.1 * h ? px + (w / h + 0.6) * h : px
        tree(c, CGPoint(x: x, y: mid(x) - 0.004 * h), dice.between(0.022, 0.05) * h, l, pine: dice.next() < 0.4, &dice)
    }

    // The field: strips that run to one point on the hills.
    let ground = horizon - 0.045
    let front = { (px: Double) in (ground + 0.022 * ridge(px / h + drift * 0.6, 5.5, 0)) * h }
    c.saveGState()
    c.beginPath()
    c.move(to: .zero)
    for px in stride(from: 0, through: w + 3, by: 3) { c.addLine(to: CGPoint(x: px, y: front(px))) }
    c.addLine(to: CGPoint(x: w + 3, y: 0))
    c.clip()
    gradient(c, [(0, l.fieldA.mix(haze, 0.35)), (1, l.fieldA.mix(l.near, 0.35))], from: CGPoint(x: 0, y: ground * h), to: .zero)
    let away = CGPoint(x: w * 0.5 - drift * 0.2 * h, y: (ground + 0.05) * h)
    for i in -40...40 where i % 2 == 0 {
        let x = Double(i) - (drift * 6).truncatingRemainder(dividingBy: 2)
        c.beginPath()
        c.move(to: away)
        c.addLine(to: CGPoint(x: w / 2 + x * h * 0.16, y: -h * 0.02))
        c.addLine(to: CGPoint(x: w / 2 + (x + 1) * h * 0.16, y: -h * 0.02))
        c.setFillColor(l.fieldB.fade(0.42).cg)
        c.fillPath()
    }
    glow(c, CGPoint(x: sun.x, y: ground * h), h * 0.8, [(0, l.glow.fade(0.35)), (1, l.glow.fade(0))])
    c.restoreGState()

    house(c, CGPoint(x: w * 0.23 - drift * 0.5 * h, y: front(w * 0.23) - 0.012 * h), h * 0.10, l)
    // The one with the scythe goes by with the field, unless there is a place to stand.
    let x = figure.map { $0 * w } ?? w * 0.60 - drift * 0.6 * h
    reaper(c, CGPoint(x: x, y: front(x) - 0.02 * h), h * 0.105, l, time)
}

func tree(_ c: CGContext, _ at: CGPoint, _ size: Double, _ l: Look, pine: Bool, _ dice: inout Dice) {
    let shade = l.near.mix(Tint(0x10201c), 0.35 - 0.15 * l.snow)
    c.setFillColor(Tint(0x3a2a22).mix(shade, 0.3).cg)
    c.fill(CGRect(x: at.x - size * 0.05, y: at.y, width: size * 0.1, height: size * 0.5))
    if pine {
        for i in 0..<3 {
            let y = at.y + size * (0.25 + 0.3 * Double(i)), half = size * (0.38 - 0.09 * Double(i))
            for (color, up) in [(Tint(0x24503c).mix(shade, 0.4), 0.0), (Tint(0xffffff).fade(l.snow * 0.85), size * 0.14)] {
                c.beginPath()
                c.move(to: CGPoint(x: at.x, y: y + size * 0.55))
                c.addLine(to: CGPoint(x: at.x - half * (1 - up / size * 2.2), y: y + up))
                c.addLine(to: CGPoint(x: at.x + half * (1 - up / size * 2.2), y: y + up))
                c.setFillColor(color.cg)
                c.fillPath()
            }
        }
        return
    }
    for i in 0..<6 {
        let a = Double(i) * 1.05, r = size * dice.between(0.22, 0.32)
        let p = CGPoint(x: at.x + cos(a) * size * 0.22, y: at.y + size * 0.75 + sin(a) * size * 0.18)
        let color = l.leaves.mix(shade, i > 2 ? 0.35 : 0.1)
        c.setFillColor(color.fade(1 - l.snow * 0.45).cg)
        c.fillEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: r * 2, height: r * 2))
    }
}

func house(_ c: CGContext, _ at: CGPoint, _ s: Double, _ l: Look) {
    let wall = Tint(0xb8483a).mix(l.near, 0.25), dark = wall.mix(Tint(0x1a1020), 0.35)
    func shape(_ points: [(Double, Double)], _ color: Tint) {
        c.beginPath()
        c.addLines(between: points.map { CGPoint(x: at.x + $0.0 * s, y: at.y + $0.1 * s) })
        c.setFillColor(color.cg)
        c.fillPath()
    }
    shape([(-0.5, 0), (0.35, 0), (0.35, 0.55), (-0.07, 0.95), (-0.5, 0.55)], wall)
    shape([(0.35, 0), (1.25, 0), (1.25, 0.5), (0.35, 0.55)], dark)
    let roof = Tint(0x4a3440).mix(Tint(0xf4f8fd), l.snow * 0.92)
    shape([(-0.07, 1.02), (0.90, 0.95), (1.33, 0.46), (0.36, 0.50)], roof)
    shape([(-0.60, 0.48), (-0.07, 1.02), (0.0, 0.95), (-0.52, 0.42)], roof)
    shape([(-0.24, 0), (0.09, 0), (0.09, 0.34), (-0.24, 0.34)], Tint(0xf3e6d8).mix(wall, 0.2))
    let lamp = Tint(0xffd98a)
    for x in [0.55, 0.88] { shape([(x, 0.18), (x + 0.16, 0.18), (x + 0.16, 0.36), (x, 0.36)], lamp) }
    glow(c, CGPoint(x: at.x + 0.8 * s, y: at.y + 0.27 * s), s * 0.7, [(0, lamp.fade(0.35)), (1, lamp.fade(0))])
}

/// Someone with a scythe, who swings it.
func reaper(_ c: CGContext, _ at: CGPoint, _ s: Double, _ l: Look, _ time: Double) {
    let ink = Tint(0x1c1420)
    let swing = sin(time * 3.75) * 0.32
    c.saveGState()
    c.translateBy(x: at.x, y: at.y)
    c.setStrokeColor(ink.cg)
    c.setFillColor(ink.cg)
    c.setLineCap(.round)
    c.setLineJoin(.round)
    func line(_ points: [(Double, Double)], _ width: Double) {
        c.setLineWidth(width * s)
        c.beginPath()
        c.addLines(between: points.map { CGPoint(x: $0.0 * s, y: $0.1 * s) })
        c.strokePath()
    }
    line([(-0.14, 0), (-0.07, 0.42)], 0.10)
    line([(0.16, 0), (0.03, 0.42)], 0.10)
    c.beginPath()
    c.addLines(between: [(-0.15, 0.36), (0.13, 0.36), (0.13 + swing * 0.12, 0.86), (-0.09 + swing * 0.12, 0.86)].map { CGPoint(x: $0.0 * s, y: $0.1 * s) })
    c.fillPath()
    let head = CGPoint(x: (0.03 + swing * 0.14) * s, y: 0.97 * s)
    c.fillEllipse(in: CGRect(x: head.x - 0.09 * s, y: head.y - 0.09 * s, width: 0.18 * s, height: 0.18 * s))
    line([(head.x / s - 0.19, 1.02), (head.x / s + 0.19, 1.02)], 0.05)
    line([(head.x / s - 0.08, 1.08), (head.x / s + 0.08, 1.08)], 0.09)
    c.translateBy(x: 0.05 * s, y: 0.72 * s)
    c.rotate(by: swing - 0.35)
    line([(0, 0), (0.28, -0.16)], 0.065)
    line([(-0.32, 0.24), (0.72, -0.52)], 0.035)
    c.beginPath()
    c.move(to: CGPoint(x: 0.72 * s, y: -0.52 * s))
    c.addQuadCurve(to: CGPoint(x: 0.10 * s, y: -0.66 * s), control: CGPoint(x: 0.46 * s, y: -0.80 * s))
    c.addQuadCurve(to: CGPoint(x: 0.72 * s, y: -0.52 * s), control: CGPoint(x: 0.44 * s, y: -0.66 * s))
    c.setFillColor(Tint(0xe8eef5).mix(l.glow, 0.3).cg)
    c.fillPath()
    c.restoreGState()
}
