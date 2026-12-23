import SwiftUI

/// The small screen that stands for a device. The sign on it says the system. Its colour says if
/// the device is there: grey means "not seen now".
struct DevicePicture: View {
    /// "windows", "linux", "android", "ios" or "unknown", as the core writes it.
    let platform: String
    let isLit: Bool
    let size: CGFloat
    /// It stands on the page itself and not on a card.
    var isOnPage = false

    @Environment(\.style) private var style

    var body: some View {
        let shapes = DeviceShapes.of(platform)
        ZStack {
            shapes.lamp.fill(lamp)
            shapes.sign.fill(glow)
            shapes.lines.stroke(glow, lineWidth: shapes.lineWidth * size / DeviceShapes.grid)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// A pale frame has the colours that also stand out on the page.
    private var usesFrame: Bool { isOnPage && style.roles.frame.pale }

    private var lamp: Color {
        usesFrame
            ? style.frameColor(isLit ? \.lit : \.unlit)
            : style.color(isLit ? \.lit : \.unlit)
    }

    private var glow: Color {
        usesFrame
            ? style.frameColor(isLit ? \.onLit : \.onUnlit)
            : style.color(isLit ? \.onLit : \.onUnlit)
    }
}

/// The parts of a device picture, on a grid of 32 by 32 as in docs/design/src/parts.py.
private struct DeviceShapes {
    static let grid: CGFloat = 32

    let lamp: Drawing
    let sign: Drawing
    let lines: Drawing
    let lineWidth: CGFloat

    private init(lamp: String, sign: String = "", lines: String = "", lineWidth: CGFloat = 0) {
        let drawing = { (path: String) in
            Drawing(steps: pathSteps(data: path), grid: CGSize(width: Self.grid, height: Self.grid))
        }
        self.lamp = drawing(lamp)
        self.sign = drawing(sign)
        self.lines = drawing(lines)
        self.lineWidth = lineWidth
    }

    static func of(_ platform: String) -> DeviceShapes {
        known[platform] ?? unknown
    }

    /// A screen with its stand.
    private static let monitor = "M4 4h24a3 3 0 0 1 3 3v14a3 3 0 0 1-3 3H4a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z"
        + "M10.25 26h11.5a1.25 1.25 0 0 1 0 2.5h-11.5a1.25 1.25 0 0 1 0-2.5z"

    private static let unknown = DeviceShapes(lamp: monitor)

    private static let known = [
        "windows": DeviceShapes(
            lamp: monitor,
            sign: "M11.5 9.5h4v4h-4zM16.5 9.5h4v4h-4zM11.5 14.5h4v4h-4zM16.5 14.5h4v4h-4z"
        ),
        "linux": DeviceShapes(lamp: monitor, lines: "M10.5 10l4.5 4l-4.5 4M16.5 18h5", lineWidth: 2),
        "android": DeviceShapes(
            lamp: "M11 1.5h10a3.5 3.5 0 0 1 3.5 3.5v22a3.5 3.5 0 0 1-3.5 3.5h-10a3.5 3.5 0 0 1-3.5-3.5"
                + "v-22a3.5 3.5 0 0 1 3.5-3.5z",
            sign: "M11 18.5a5 5 0 0 1 10 0z",
            lines: "M12.2 12l1.5 2.2M19.8 12l-1.5 2.2", lineWidth: 1.2
        ),
        "ios": DeviceShapes(
            lamp: "M12 1.5h8a4.5 4.5 0 0 1 4.5 4.5v20a4.5 4.5 0 0 1-4.5 4.5h-8a4.5 4.5 0 0 1-4.5-4.5"
                + "v-20a4.5 4.5 0 0 1 4.5-4.5z",
            sign: "M13.6 4h4.8a1.1 1.1 0 0 1 0 2.2h-4.8a1.1 1.1 0 0 1 0-2.2z"
        )
    ]
}
