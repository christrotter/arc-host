// Draws the pictures behind the boards in the theme "Thinking Machines supercomputer": a black cube of eight cubes with
// panels of small lights, three times, on a shiny floor and far out of focus. No photo is used.
//
//     swiftc -O tools/theme-art-thinking-machines.swift -o "$TMPDIR/art" && "$TMPDIR/art" themes/thinking-machines
//
// It writes two pictures that are only see-through or not, so that theme.css can give each a colour of the palette:
// machine.png (the shapes) and lights.png. It takes some seconds.
import CoreGraphics
import Foundation
import ImageIO

typealias V = SIMD3<Double>
func dot(_ a: V, _ b: V) -> Double { (a * b).sum() }
func unit(_ a: V) -> V { a / dot(a, a).squareRoot() }
func cross(_ a: V, _ b: V) -> V { V(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x) }

let (width, height, samples) = (1200, 880, 128)
let out = URL(fileURLWithPath: CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ".")

// where the middle of each machine stands, and how far it's turned: one in each lower corner, where no board covers it, and
// one far behind. Each is eight cubes of 1, with a gap between them
let machines = [(V(-2.45, 0, 0), 0.62), (V(2.5, 0, 0.1), -0.55), (V(0.1, 0, -7), 0.7)]
let half = 0.045
let cubes: [(V, V)] = (0..<8).map { i in
  let low = V(i & 1 == 0 ? -1 - half : half, i & 2 == 0 ? 0 : 1 + 2 * half, i & 4 == 0 ? -1 - half : half)
  return (low, low + V(1, 1, 1))
}
func turned(_ v: V, _ by: Double) -> V { V(v.x * cos(by) - v.z * sin(by), v.y, v.x * sin(by) + v.z * cos(by)) }

func random(_ a: Int, _ b: Int, _ c: Int) -> Double {
  var x = UInt64(truncatingIfNeeded: a &* 73_856_093 ^ b &* 19_349_663 ^ c &* 83_492_791) &+ 0x9E37_79B9_7F4A_7C15
  x = (x ^ (x >> 30)) &* 0xBF58_476D_1CE4_E5B9
  x = (x ^ (x >> 27)) &* 0x94D0_49BB_1331_11EB
  return Double((x ^ (x >> 31)) >> 11) / Double(1 << 53)
}

/// What a ray sees: how light the surface is, and how much light comes from the lamps on it.
func look(_ from: V, _ way: V, _ depth: Int = 0) -> (Double, Double) {
  var (near, cube, side, p) = (Double.infinity, -1, 0, V(0, 0, 0))
  for (m, machine) in machines.enumerated() {
    let (start, along) = (turned(from - machine.0, machine.1), turned(way, machine.1))
    for (i, c) in cubes.enumerated() {
      let (a, b) = ((c.0 - start) / along, (c.1 - start) / along)
      let (low, high) = (pointwiseMin(a, b), pointwiseMax(a, b))
      let t = low.max()
      if t > 1e-6, t < high.min(), t < near {
        (near, cube, side) = (t, m * 8 + i, t == low.x ? 0 : t == low.y ? 1 : 2)
        p = start + along * t - c.0
      }
    }
  }
  let floor = way.y < 0 ? -from.y / way.y : .infinity
  if floor < near {
    guard depth == 0 else { return (0, 0) }
    let r = look(from + way * floor + V(0, 1e-6, 0), way * V(1, -1, 1), 1)
    return (r.0 * 0.4, r.1 * 0.4)
  }
  guard cube >= 0 else { return (0, 0) }
  if side == 1 { return (0.95, 0) }
  let (u, v) = (side == 0 ? p.z : p.x, p.y)
  let edge = min(u, v, 1 - u, 1 - v) < 0.02
  // a panel of 10 by 14 lights in each cube's side
  let (x, y) = ((u - 0.1) / 0.8 * 10, (v - 0.1) / 0.8 * 14)
  var lamp = 0.0
  if x > 0, x < 10, y > 0, y < 14, abs(x - x.rounded(.down) - 0.5) < 0.24, abs(y - y.rounded(.down) - 0.5) < 0.24,
    random(cube * 3 + side, Int(x), Int(y)) < 0.4 { lamp = 1 }
  return ((side == 0 ? 0.34 : 0.62) * (0.55 + 0.45 * v) + (edge ? 0.3 : 0), lamp)
}

let eye = V(0, 1.7, 8), target = V(0, 1.2, 0)
let ahead = unit(target - eye), right = unit(cross(ahead, V(0, 1, 0))), up = cross(right, ahead)
let (zoom, lens, sharpAt) = (0.29, 0.12, 4.6)

var shapes = [Double](repeating: 0, count: width * height), lamps = shapes
shapes.withUnsafeMutableBufferPointer { shapes in
  lamps.withUnsafeMutableBufferPointer { lamps in
    nonisolated(unsafe) let (shapes, lamps) = (shapes, lamps)
    DispatchQueue.concurrentPerform(iterations: height) { y in
      for x in 0..<width {
        var sum = (0.0, 0.0)
        let turn = random(x, y, 7) * 2 * .pi
        for s in 0..<samples {
          // evenly over the lens, turned a little for each pixel
          let r = ((Double(s) + 0.5) / Double(samples)).squareRoot() * lens, a = Double(s) * 2.399963 + turn
          let sx = (Double(x) + random(x, y, s) - Double(width) / 2) / Double(height) * 2 * zoom
          let sy = (Double(height) / 2 - Double(y) - random(y, x, s)) / Double(height) * 2 * zoom
          let start = eye + right * (r * cos(a)) + up * (r * sin(a))
          let seen = look(start, unit(eye + (ahead + right * sx + up * sy) * sharpAt - start))
          sum = (sum.0 + seen.0, sum.1 + seen.1)
        }
        shapes[y * width + x] = sum.0 / Double(samples)
        lamps[y * width + x] = sum.1 / Double(samples)
      }
    }
  }
}

func save(_ values: [Double], _ name: String) {
  let top = values.max()!
  var bytes = [UInt8](repeating: 0, count: values.count * 4)
  for (i, v) in values.enumerated() { bytes[i * 4 + 3] = UInt8((v / top * 255).rounded()) }
  let context = CGContext(data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  let file = CGImageDestinationCreateWithURL(out.appendingPathComponent(name) as CFURL, "public.png" as CFString, 1, nil)!
  CGImageDestinationAddImage(file, context.makeImage()!, nil)
  guard CGImageDestinationFinalize(file) else { fatalError("couldn't write \(name)") }
}
save(shapes, "machine.png")
save(lamps, "lights.png")
