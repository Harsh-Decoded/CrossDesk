import QuartzCore
import UIKit

/// The arrow that shows where the mouse of the other computer is. White with a dark line, so that
/// it can be seen on every picture.
final class PointerLayer: CAShapeLayer {
    private static let scale: CGFloat = 22 / 18
    /// Where the tip is in the drawing.
    private static let tip = CGPoint(x: 1.5, y: 1.5)

    override init() {
        super.init()
        let arrow = UIBezierPath()
        arrow.move(to: Self.tip)
        for corner in [(1.5, 20.5), (6.1, 16.2), (9.3, 23.8), (12.9, 22.3), (9.7, 14.8), (16.1, 14.8)] {
            arrow.addLine(to: CGPoint(x: corner.0, y: corner.1))
        }
        arrow.close()
        // The tip is at the position of the layer.
        arrow.apply(CGAffineTransform(translationX: -Self.tip.x, y: -Self.tip.y))
        arrow.apply(CGAffineTransform(scaleX: Self.scale, y: Self.scale))
        path = arrow.cgPath
        fillColor = UIColor.white.cgColor
        strokeColor = UIColor(red: 0x11 / 255, green: 0x11 / 255, blue: 0x11 / 255, alpha: 1).cgColor
        lineWidth = 1.4 * Self.scale
        lineJoin = .round
    }

    /// Core Animation copies a layer this way while it draws.
    override init(layer: Any) {
        super.init(layer: layer)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }
}
