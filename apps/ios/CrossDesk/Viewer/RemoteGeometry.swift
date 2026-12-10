import CoreGraphics

/// Where the remote picture sits inside a view when its aspect ratio is kept.
enum RemoteGeometry {
    static func fit(view: CGSize, picture: CGSize) -> CGRect {
        guard view.width > 0, view.height > 0, picture.width > 0, picture.height > 0 else { return .zero }
        let scale = min(view.width / picture.width, view.height / picture.height)
        let size = CGSize(width: picture.width * scale, height: picture.height * scale)
        return CGRect(
            x: (view.width - size.width) / 2, y: (view.height - size.height) / 2,
            width: size.width, height: size.height
        )
    }

    /// View point to remote 0...1 coordinates, clamped to the picture.
    static func toRemote(_ point: CGPoint, in picture: CGRect) -> (x: Float, y: Float) {
        guard picture.width > 0, picture.height > 0 else { return (0, 0) }
        let x = min(max((point.x - picture.minX) / picture.width, 0), 1)
        let y = min(max((point.y - picture.minY) / picture.height, 0), 1)
        return (Float(x), Float(y))
    }
}
