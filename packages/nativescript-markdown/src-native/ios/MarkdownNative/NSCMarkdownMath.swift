import UIKit

/// TeX laid out by the core as paths, in em with y down from the top.
final class MathLayout {
  struct Item {
    let path: CGPath
    /// nil draws in the text color.
    let color: UIColor?
    /// 0 fills.
    let stroke: CGFloat
  }

  let width: CGFloat
  let height: CGFloat
  let depth: CGFloat
  let items: [Item]

  private final class Entry {
    let layout: MathLayout?
    init(_ layout: MathLayout?) { self.layout = layout }
  }

  private static let cache: NSCache<NSString, Entry> = {
    let c = NSCache<NSString, Entry>()
    c.countLimit = 512
    return c
  }()

  /// nil when the TeX doesn't parse.
  static func make(_ tex: String, display: Bool) -> MathLayout? {
    let key = (display ? "d" : "i") + tex as NSString
    if let e = cache.object(forKey: key) { return e.layout }
    var utf8 = Array(tex.utf8)
    let b = utf8.withUnsafeMutableBufferPointer { mdn_math_utf8($0.baseAddress, $0.count, display) }
    let layout = b.data.map { MathLayout(UnsafeRawPointer($0), b.len) }
    mdn_math_free(b)
    cache.setObject(Entry(layout), forKey: key)
    return layout
  }

  private init(_ p: UnsafeRawPointer, _ len: Int) {
    typealias L = NSCMarkdownLayout
    func f32(_ at: Int) -> CGFloat { CGFloat(p.loadUnaligned(fromByteOffset: at, as: Float32.self)) }
    func u32(_ at: Int) -> Int { Int(p.loadUnaligned(fromByteOffset: at, as: UInt32.self)) }
    width = f32(L.Math.width)
    height = f32(L.Math.height)
    depth = f32(L.Math.depth)
    var items: [Item] = []
    var at = L.Math.size
    for _ in 0..<u32(L.Math.items) {
      let argb = UInt32(u32(at + L.MathItem.color))
      let stroke = u32(at + L.MathItem.kind) == Int(NSCMarkdownMathPaint.stroke.rawValue) ? f32(at + L.MathItem.stroke) : 0
      let verbs = u32(at + L.MathItem.verbs)
      let points = u32(at + L.MathItem.points)
      let v = at + L.MathItem.size
      var pt = v + (verbs + 3) / 4 * 4
      func next() -> CGPoint {
        defer { pt += 8 }
        return CGPoint(x: f32(pt), y: f32(pt + 4))
      }
      let path = CGMutablePath()
      for i in 0..<verbs {
        switch Int32(p.load(fromByteOffset: v + i, as: UInt8.self)) {
        case NSCMarkdownMathVerb.move.rawValue: path.move(to: next())
        case NSCMarkdownMathVerb.line.rawValue: path.addLine(to: next())
        case NSCMarkdownMathVerb.quad.rawValue:
          let c = next()
          path.addQuadCurve(to: next(), control: c)
        case NSCMarkdownMathVerb.cubic.rawValue:
          let c1 = next(), c2 = next()
          path.addCurve(to: next(), control1: c1, control2: c2)
        default: path.closeSubpath()
        }
      }
      let color = argb == 0 ? nil : UIColor(
        red: CGFloat((argb >> 16) & 0xFF) / 255, green: CGFloat((argb >> 8) & 0xFF) / 255,
        blue: CGFloat(argb & 0xFF) / 255, alpha: CGFloat(argb >> 24) / 255)
      items.append(Item(path: path, color: color, stroke: stroke))
      at = v + (verbs + 3) / 4 * 4 + points * 8
    }
    self.items = items
  }

  func draw(in ctx: CGContext, at origin: CGPoint, scale: CGFloat, color: UIColor) {
    ctx.saveGState()
    ctx.translateBy(x: origin.x, y: origin.y)
    ctx.scaleBy(x: scale, y: scale)
    for item in items {
      let c = (item.color ?? color).cgColor
      ctx.addPath(item.path)
      if item.stroke > 0 {
        ctx.setStrokeColor(c)
        ctx.setLineWidth(item.stroke)
        ctx.strokePath()
      } else {
        ctx.setFillColor(c)
        ctx.fillPath()
      }
    }
    ctx.restoreGState()
  }
}

/// Math drawn in place of its TeX; shrinks to fit the line when wider.
final class MathAttachment: NSTextAttachment {
  let math: MathLayout
  let tex: String
  let size: CGFloat
  let color: UIColor
  private var drawn: (image: UIImage, bounds: CGSize, color: CGColor)?

  init(_ math: MathLayout, tex: String, size: CGFloat, color: UIColor) {
    self.math = math
    self.tex = tex
    self.size = size
    self.color = color
    super.init(data: nil, ofType: nil)
  }

  required init?(coder: NSCoder) { nil }

  private var natural: CGRect {
    CGRect(x: 0, y: -math.depth * size, width: math.width * size, height: (math.height + math.depth) * size)
  }

  override func attachmentBounds(for textContainer: NSTextContainer?, proposedLineFragment lineFrag: CGRect, glyphPosition position: CGPoint, characterIndex charIndex: Int) -> CGRect {
    let r = natural
    let room = lineFrag.width - (textContainer?.lineFragmentPadding ?? 0) * 2
    guard room > 0, r.width > room else { return r }
    let k = room / r.width
    return CGRect(x: 0, y: r.minY * k, width: room, height: r.height * k)
  }

  override func image(forBounds imageBounds: CGRect, textContainer: NSTextContainer?, characterIndex charIndex: Int) -> UIImage? {
    let c = color.cgColor
    if let d = drawn, d.bounds == imageBounds.size, d.color == c { return d.image }
    let k = imageBounds.width / max(natural.width, 1)
    let image = UIGraphicsImageRenderer(size: imageBounds.size).image { r in
      math.draw(in: r.cgContext, at: .zero, scale: size * k, color: color)
    }
    drawn = (image, imageBounds.size, c)
    return image
  }
}
