import SwiftUI

/// The text sizes of the design. All of them grow with the text size of the system.
struct TextStyle {
    let size: CGFloat
    let line: CGFloat
    var isBold = false
    var isHeading = false
    /// The space between letters, as a part of the size.
    var spacing: CGFloat = 0
    /// Large text grows less than small text.
    var growsLike: Font.TextStyle = .body

    static let body = TextStyle(size: 16, line: 22)
    static let strong = TextStyle(size: 16, line: 22, isBold: true)
    static let name = TextStyle(size: 16, line: 22, isBold: true, isHeading: true)
    static let small = TextStyle(size: 14, line: 20, growsLike: .subheadline)
    static let caption = TextStyle(size: 14, line: 20, isBold: true, isHeading: true, growsLike: .subheadline)
    static let tiny = TextStyle(size: 12, line: 16, growsLike: .caption)
    static let title = TextStyle(size: 20, line: 26, isBold: true, isHeading: true, growsLike: .title3)
    static let company = TextStyle(size: 20, line: 24, isBold: true, isHeading: true, growsLike: .title3)
    static let code = TextStyle(
        size: 28, line: 36, isBold: true, isHeading: true, spacing: 0.03, growsLike: .title
    )
}

extension View {
    func textStyle(_ style: TextStyle) -> some View {
        modifier(StyledText(style))
    }
}

/// Sets the font and gives every line the height that the design asks for.
private struct StyledText: ViewModifier {
    @Environment(\.style) private var style
    @ScaledMetric private var size: CGFloat
    private let text: TextStyle

    init(_ text: TextStyle) {
        self.text = text
        _size = ScaledMetric(wrappedValue: text.size, relativeTo: text.growsLike)
    }

    func body(content: Content) -> some View {
        let ready = style.design.fonts.font(for: text, size: size)
        let gap = max(0, text.line * size / text.size - ready.lineHeight)
        content
            .font(ready.font)
            .tracking(text.spacing * size)
            .lineSpacing(gap)
            .padding(.vertical, gap / 2)
    }
}
