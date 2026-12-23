import SwiftUI

/// The widest a page gets on tablets and sideways, and the space at its sides.
private enum PageSize {
    static let widest: CGFloat = 600
    static let side: CGFloat = 12
}

extension View {
    /// In the middle, not wider than a page may be.
    func pageWidth() -> some View {
        frame(maxWidth: PageSize.widest)
            .padding(.horizontal, PageSize.side)
            .frame(maxWidth: .infinity)
    }
}

/// A page with its title and a button back.
struct PageLayout<Content: View>: View {
    let title: String
    let onBack: () -> Void
    @ViewBuilder let content: Content
    @Environment(\.style) private var style

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                IconButton(icon: .left, name: "Back", stroke: 1.6, action: onBack)
                    .keyboardShortcut(.cancelAction)
                    .padding(.leading, -4)
                Text(title)
                    .lineLimit(1)
                    .textStyle(.title)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
            }
            .padding(.bottom, 4)
            .pageWidth()
            .foregroundColor(style.frameColor(\.ink))
            .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
            PageScroll { content }
        }
        .background(style.color(\.page), ignoresSafeAreaEdges: .all)
        .simultaneousGesture(swipeBack)
        .accessibilityElement(children: .contain)
        .accessibilityAction(.escape, onBack)
    }

    /// From the left edge, as in every app of iOS.
    private var swipeBack: some Gesture {
        DragGesture().onEnded { drag in
            let isFromEdge = drag.startLocation.x < 24
            let isSideways = drag.translation.width > 80 && abs(drag.translation.height) < 60
            if isFromEdge && isSideways { onBack() }
        }
    }
}

/// The part of a page that scrolls.
struct PageScroll<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.style) private var style

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) { content }
                .padding(.top, 12)
                .padding(.bottom, 24)
                .pageWidth()
        }
        .foregroundColor(style.color(\.ink))
    }
}

/// Rows with a small title above them.
struct PageSection<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content
    @Environment(\.style) private var style

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .textStyle(.caption)
                .foregroundColor(style.color(\.pageMuted))
                .padding(.horizontal, 16)
                .accessibilityAddTraits(.isHeader)
            content
        }
    }
}

/// A sentence on the page itself.
struct PageNote: View {
    let text: String
    @Environment(\.style) private var style

    var body: some View {
        Text(text)
            .textStyle(.body)
            .foregroundColor(style.color(\.pageMuted))
            .padding(.horizontal, 16)
    }
}
