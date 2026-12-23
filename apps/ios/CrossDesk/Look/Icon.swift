import SwiftUI

/// The line drawings of docs/design/src/parts.py, on a grid of 20 by 20.
enum IconName: CaseIterable {
    case back, close, down, full, help, home, keys, left, more, mouse, recent, right, search, sliders, small, special

    var path: String {
        switch self {
        case .back: return "M13.5 4.5L7 10l6.5 5.5z"
        case .close: return "M5 5l10 10M15 5L5 15"
        case .down: return "M5 8l5 5l5-5"
        case .full: return "M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4"
        case .help:
            return "M10 2.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 0 0 0-15z"
                + "M7.8 8a2.2 2.2 0 1 1 3.3 1.9c-.8.5-1.1.9-1.1 1.7M10 14h.01"
        case .home: return "M10 4a6 6 0 1 0 0 12a6 6 0 0 0 0-12z"
        case .keys: return "M2 5.5h16v9H2zM5.5 8.7h.01M8.5 8.7h.01M11.5 8.7h.01M14.5 8.7h.01M6.5 11.7h7"
        case .left: return "M12 5l-5 5l5 5"
        case .more: return "M4.5 10h.01M10 10h.01M15.5 10h.01"
        case .mouse: return "M5 3l10 6.5l-4.4 1l2.4 4.7l-2 1l-2.4-4.7L5 14.5z"
        case .recent: return "M4.5 4.5h11v11h-11z"
        case .right: return "M8 5l5 5l-5 5"
        case .search: return "M8.7 3.5a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 0 0 0-10.4zM12.6 12.6l4 4"
        case .sliders:
            return "M3 6h7M15.5 6h1.5M3 14h1.5M10 14h7"
                + "M13 3.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z"
                + "M7 11.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z"
        case .small: return "M7 3v4H3M17 7h-4V3M13 17v-4h4M3 13h4v4"
        case .special:
            return "M7 7h6v6H7zM7 7V5a2 2 0 1 0-2 2zM13 7h2a2 2 0 1 0-2-2z"
                + "M13 13v2a2 2 0 1 0 2-2zM7 13H5a2 2 0 1 0 2 2z"
        }
    }

    /// Read once, because the same icons are drawn again and again.
    fileprivate static let steps = Dictionary(
        uniqueKeysWithValues: allCases.map { ($0, pathSteps(data: $0.path)) }
    )
}

/// An icon in the colour of the text around it. It never stands without a name beside it or for
/// VoiceOver, so it is hidden there.
struct Icon: View {
    let name: IconName
    var size: CGFloat = 18
    var stroke: CGFloat = 1.5

    private static let grid: CGFloat = 20

    var body: some View {
        let line = StrokeStyle(lineWidth: stroke * size / Self.grid, lineCap: .round, lineJoin: .round)
        Drawing(steps: IconName.steps[name] ?? [], grid: CGSize(width: Self.grid, height: Self.grid))
            .stroke(style: line)
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}
