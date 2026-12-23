import AppKit
import CoreGraphics
import Foundation

// Zippix (疾压) icon: four progressively slimming rounded bars on a blue-violet squircle.
// Inspired by MACDancer's crisp CoreGraphics vector icon system.
let outPath = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "icon-1024.png"
let size: CGFloat = 1024
// sRGB keeps asset catalog sizes compact without dual P3 copies.
let cs = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(
    data: nil,
    width: Int(size),
    height: Int(size),
    bitsPerComponent: 8,
    bytesPerRow: 0,
    space: cs,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
)!

func color(_ hex: UInt32, _ a: CGFloat = 1.0) -> CGColor {
    CGColor(
        colorSpace: cs,
        components: [
            CGFloat((hex >> 16) & 0xFF) / 255.0,
            CGFloat((hex >> 8) & 0xFF) / 255.0,
            CGFloat(hex & 0xFF) / 255.0,
            a,
        ]
    )!
}

/// Apple-style continuous corner (superellipse) inside rect.
func squircle(_ rect: CGRect, n: CGFloat = 5.0) -> CGPath {
    let path = CGMutablePath()
    let a = rect.width / 2
    let b = rect.height / 2
    let cx = rect.midX
    let cy = rect.midY
    for i in 0...720 {
        let t = CGFloat(i) / 720.0 * 2.0 * .pi
        let c = cos(t)
        let s = sin(t)
        let x = cx + a * (c >= 0 ? 1 : -1) * pow(abs(c), 2.0 / n)
        let y = cy + b * (s >= 0 ? 1 : -1) * pow(abs(s), 2.0 / n)
        if i == 0 {
            path.move(to: CGPoint(x: x, y: y))
        } else {
            path.addLine(to: CGPoint(x: x, y: y))
        }
    }
    path.closeSubpath()
    return path
}

func fillShadedCapsule(
    _ ctx: CGContext,
    path: CGPath,
    base: CGColor,
    gradTop: CGColor,
    gradBot: CGColor,
    shadowColor: CGColor,
    topPt: CGPoint,
    botPt: CGPoint
) {
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -10), blur: 20, color: shadowColor)
    ctx.addPath(path)
    ctx.setFillColor(base)
    ctx.fillPath()
    ctx.restoreGState()

    ctx.saveGState()
    ctx.addPath(path)
    ctx.clip()
    let g = CGGradient(colorsSpace: cs, colors: [gradTop, gradBot] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(g, start: topPt, end: botPt, options: [])
    ctx.restoreGState()
}

// macOS icon grid: 824 pt body centred in 1024, room for the drop shadow.
let body = CGRect(x: 100, y: 100, width: 824, height: 824)
let shape = squircle(body)

// Outer drop shadow.
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -12), blur: 24, color: color(0x0A0A2A, 0.30))
ctx.addPath(shape)
ctx.setFillColor(color(0x4F5FF6))
ctx.fillPath()
ctx.restoreGState()

// Background gradient: bright sky blue (top-left) to violet (bottom-right).
ctx.saveGState()
ctx.addPath(shape)
ctx.clip()
let bg = CGGradient(
    colorsSpace: cs,
    colors: [color(0x3695FF), color(0x4F5FF6), color(0x7E42EA)] as CFArray,
    locations: [0, 0.52, 1]
)!
ctx.drawLinearGradient(bg, start: CGPoint(x: 140, y: 924), end: CGPoint(x: 884, y: 100), options: [])

// Soft overhead sheen.
let sheen = CGGradient(
    colorsSpace: cs,
    colors: [color(0xFFFFFF, 0.22), color(0xFFFFFF, 0.0)] as CFArray,
    locations: [0, 1]
)!
ctx.drawRadialGradient(
    sheen,
    startCenter: CGPoint(x: 370, y: 890),
    startRadius: 0,
    endCenter: CGPoint(x: 370, y: 890),
    endRadius: 620,
    options: []
)

// Subtle deeper floor for vertical depth.
let floor = CGGradient(
    colorsSpace: cs,
    colors: [color(0x0B1045, 0.0), color(0x0B1045, 0.24)] as CFArray,
    locations: [0, 1]
)!
ctx.drawLinearGradient(floor, start: CGPoint(x: 512, y: 500), end: CGPoint(x: 512, y: 100), options: [])
ctx.restoreGState()

// Hairline inner border for definition on dark docks.
ctx.saveGState()
ctx.addPath(shape)
ctx.clip()
ctx.addPath(shape)
ctx.setStrokeColor(color(0xFFFFFF, 0.20))
ctx.setLineWidth(4)
ctx.strokePath()
ctx.restoreGState()

// Four angled capsules compressing progressively from wide/tall to slim mint bar.
let widths: [CGFloat] = [148, 110, 78, 54]
let heights: [CGFloat] = [480, 420, 360, 296]
let radii: [CGFloat] = [56, 46, 39, 27]
let gap: CGFloat = 38
let totalW = widths.reduce(0, +) + gap * CGFloat(widths.count - 1)
var x = 512 - totalW / 2

for i in 0..<widths.count {
    let w = widths[i]
    let h = heights[i]
    let r = radii[i]
    let cx = x + w / 2
    let cy: CGFloat = 512 + CGFloat(1 - i) * 4
    let isMint = (i == widths.count - 1)

    ctx.saveGState()
    ctx.translateBy(x: cx, y: cy)
    ctx.rotate(by: -7.5 * .pi / 180.0)
    let rect = CGRect(x: -w / 2, y: -h / 2, width: w, height: h)
    let path = CGPath(roundedRect: rect, cornerWidth: r, cornerHeight: r, transform: nil)
    if isMint {
        fillShadedCapsule(
            ctx,
            path: path,
            base: color(0x5FF5C8),
            gradTop: color(0xB4FFE9, 0.55),
            gradBot: color(0x1FC9A0, 0.38),
            shadowColor: color(0x160A50, 0.30),
            topPt: CGPoint(x: 0, y: h / 2),
            botPt: CGPoint(x: 0, y: -h / 2)
        )
    } else {
        fillShadedCapsule(
            ctx,
            path: path,
            base: color(0xFFFFFF),
            gradTop: color(0xFFFFFF, 0.0),
            gradBot: color(0xC9D2FF, 0.55),
            shadowColor: color(0x160A50, 0.28),
            topPt: CGPoint(x: 0, y: h / 2),
            botPt: CGPoint(x: 0, y: -h / 2)
        )
    }
    ctx.restoreGState()
    x += w + gap
}

let image = ctx.makeImage()!
let rep = NSBitmapImageRep(cgImage: image)
let data = rep.representation(using: .png, properties: [:])!
try! data.write(to: URL(fileURLWithPath: outPath))
print("Wrote \(outPath)")
