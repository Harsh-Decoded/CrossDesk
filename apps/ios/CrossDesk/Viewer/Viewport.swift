import CoreGraphics

/// Zoom and pan of the remote picture. The picture is first fitted into the view (`picture`),
/// then scaled by `zoom` around the view's top-left corner and moved by `offset`.
struct Viewport: Equatable {
    static let minZoom: CGFloat = 1
    static let maxZoom: CGFloat = 5

    var viewSize: CGSize = .zero
    var picture: CGRect = .zero
    var zoom: CGFloat = 1
    var offset: CGPoint = .zero

    /// Where the zoomed picture is drawn, in view points.
    var shownPicture: CGRect {
        CGRect(
            x: picture.minX * zoom + offset.x, y: picture.minY * zoom + offset.y,
            width: picture.width * zoom, height: picture.height * zoom
        )
    }

    /// The zoom at which the picture leaves nothing of the view empty.
    var fillZoom: CGFloat {
        guard picture.width > 0, picture.height > 0 else { return Self.minZoom }
        return max(viewSize.width / picture.width, viewSize.height / picture.height)
    }

    func toContent(_ point: CGPoint) -> CGPoint {
        CGPoint(x: (point.x - offset.x) / zoom, y: (point.y - offset.y) / zoom)
    }

    func viewToRemote(_ point: CGPoint) -> CGPoint {
        let remote = RemoteGeometry.toRemote(toContent(point), in: picture)
        return CGPoint(x: CGFloat(remote.x), y: CGFloat(remote.y))
    }

    func remoteToView(_ remote: CGPoint) -> CGPoint {
        let shown = shownPicture
        return CGPoint(x: shown.minX + remote.x * shown.width, y: shown.minY + remote.y * shown.height)
    }

    func resized(view: CGSize, remote: CGSize) -> Viewport {
        var next = self
        next.viewSize = view
        next.picture = RemoteGeometry.fit(view: view, picture: remote)
        return next.clamped()
    }

    /// Zooms by `factor`, keeping the content under `focus` in place.
    func zoomed(by factor: CGFloat, around focus: CGPoint) -> Viewport {
        zoomed(to: zoom * factor, around: focus)
    }

    func zoomed(to wanted: CGFloat, around focus: CGPoint) -> Viewport {
        var next = self
        next.zoom = min(max(wanted, Self.minZoom), Self.maxZoom)
        let ratio = next.zoom / zoom
        next.offset = CGPoint(x: focus.x - (focus.x - offset.x) * ratio, y: focus.y - (focus.y - offset.y) * ratio)
        return next.clamped()
    }

    func panned(by delta: CGPoint) -> Viewport {
        var next = self
        next.offset = CGPoint(x: offset.x + delta.x, y: offset.y + delta.y)
        return next.clamped()
    }

    /// Pans just enough to keep `point` at least `margin` away from the edges.
    func following(_ point: CGPoint, margin: CGFloat) -> Viewport {
        let dx = Self.shift(point.x, low: margin, high: viewSize.width - margin)
        let dy = Self.shift(point.y, low: margin, high: viewSize.height - margin)
        return dx == 0 && dy == 0 ? self : panned(by: CGPoint(x: dx, y: dy))
    }

    /// Keeps the zoomed picture covering the view, or centred when it is smaller.
    private func clamped() -> Viewport {
        var next = self
        next.offset = CGPoint(
            x: Self.clampAxis(offset.x, start: picture.minX, length: picture.width, view: viewSize.width, zoom: zoom),
            y: Self.clampAxis(offset.y, start: picture.minY, length: picture.height, view: viewSize.height, zoom: zoom)
        )
        return next
    }

    private static func clampAxis(
        _ offset: CGFloat, start: CGFloat, length: CGFloat, view: CGFloat, zoom: CGFloat
    ) -> CGFloat {
        let shownStart = start * zoom
        let shownLength = length * zoom
        if shownLength <= view { return (view - shownLength) / 2 - shownStart }
        return min(max(offset, view - shownStart - shownLength), -shownStart)
    }

    private static func shift(_ value: CGFloat, low: CGFloat, high: CGFloat) -> CGFloat {
        if value < low { return low - value }
        if value > high { return high - value }
        return 0
    }
}
