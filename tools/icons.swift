// Draws the app's icons into app/icons: the ring and the ball of the keyboard's thumb cluster. Run it after a change:
//
//     swift tools/icons.swift

import AppKit

let out = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../app/icons").standardized

func save(_ name: String, _ side: Int, _ draw: (CGContext) -> Void) {
    let context = CGContext(
        data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    // y goes down from the top, and the drawing is 18 wide
    context.translateBy(x: 0, y: CGFloat(side))
    context.scaleBy(x: CGFloat(side) / 18, y: -CGFloat(side) / 18)
    draw(context)
    let png = NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!
    try! png.write(to: out.appendingPathComponent(name))
}

func colour(_ hex: UInt32) -> CGColor {
    let part = { (shift: UInt32) in CGFloat(hex >> shift & 255) / 255 }
    return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}

/// Three quarters of a ring, open at the top right.
func ring(_ radius: CGFloat, _ width: CGFloat) -> CGPath {
    let line = CGMutablePath()
    line.addArc(center: CGPoint(x: 9, y: 9), radius: radius, startAngle: 0.1, endAngle: 1.5 * .pi - 0.1, clockwise: false)
    return line.copy(strokingWithWidth: width, lineCap: .round, lineJoin: .round, miterLimit: 1)
}

func ball(_ radius: CGFloat) -> CGPath {
    CGPath(ellipseIn: CGRect(x: 9 - radius, y: 9 - radius, width: 2 * radius, height: 2 * radius), transform: nil)
}

// In the menu bar macOS gives them their colour, and what's in the middle says how the keyboard is.
save("menu.png", 36) { context in
    context.addPath(ring(6.7, 2.2))
    context.addPath(ball(2.7))
    context.fillPath()
}
save("menu-empty.png", 36) { context in
    context.setAlpha(0.45)
    context.addPath(ring(6.7, 2.2))
    context.fillPath()
}
save("menu-trouble.png", 36) { context in
    context.addPath(ring(6.7, 2.2))
    context.addPath(CGPath(roundedRect: CGRect(x: 8, y: 4.9, width: 2, height: 5), cornerWidth: 1, cornerHeight: 1, transform: nil))
    context.addPath(CGPath(ellipseIn: CGRect(x: 7.9, y: 11, width: 2.2, height: 2.2), transform: nil))
    context.fillPath()
}

/// The app's, in the shape that macOS's have.
func app(_ context: CGContext) {
    let edge: CGFloat = 18 * 100 / 1024
    let square = CGRect(x: edge, y: edge, width: 18 - 2 * edge, height: 18 - 2 * edge)
    let shape = CGPath(roundedRect: square, cornerWidth: 3.25, cornerHeight: 3.25, transform: nil)
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let fill = { (path: CGPath, colours: [UInt32]) in
        context.saveGState()
        context.addPath(path)
        context.clip()
        let gradient = CGGradient(colorsSpace: space, colors: colours.map(colour) as CFArray, locations: nil)!
        context.drawLinearGradient(gradient, start: CGPoint(x: 5, y: 2), end: CGPoint(x: 13, y: 16), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        context.restoreGState()
    }
    fill(shape, [0x3a3f4d, 0x14161c])
    fill(ring(4.6, 1.5), [0x39e6d0, 0x3f7bff, 0xb35cff])
    fill(ball(1.9), [0xffffff, 0xc9d2e3])
}
save("app.png", 512, app)
save("icon.png", 128, app)
