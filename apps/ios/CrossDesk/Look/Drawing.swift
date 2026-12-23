import SwiftUI

/// A drawing on a small grid, such as an icon or the logo, as large as the place it is shown in.
struct Drawing: Shape {
    let steps: [LogoStep]
    let grid: CGSize

    func path(in place: CGRect) -> Path {
        let scale = min(place.width / grid.width, place.height / grid.height)
        let left = place.midX - grid.width * scale / 2
        let top = place.midY - grid.height * scale / 2
        let placed = { (point: Point) in CGPoint(x: left + point.x * scale, y: top + point.y * scale) }
        var path = Path()
        for step in steps {
            switch step {
            case .move(let end): path.move(to: placed(end))
            case .line(let end): path.addLine(to: placed(end))
            case .curve(let first, let second, let end):
                path.addCurve(to: placed(end), control1: placed(first), control2: placed(second))
            case .close: path.closeSubpath()
            }
        }
        return path
    }
}
