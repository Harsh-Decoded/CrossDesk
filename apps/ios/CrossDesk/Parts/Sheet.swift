import SwiftUI
import UIKit

/// A panel that slides up from below. It is as wide as a phone, and lies at the right side of a
/// wider window.
struct Sheet<Content: View>: View {
    let onClose: () -> Void
    @ViewBuilder let content: Content
    @Environment(\.style) private var style
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isUp = false

    private static var widest: CGFloat { 390 }
    /// A phone that is not held sideways is never as wide as this.
    private static var wideWindow: CGFloat { 600 }
    /// A part of the height of the screen.
    private static var highest: CGFloat { 0.92 }
    /// The space below the last button. The bar of the system at the lower end is a part of it.
    private static var bottom: CGFloat { 28 }
    private static var leastBottom: CGFloat { 8 }

    var body: some View {
        GeometryReader { window in
            let system = window.safeAreaInsets
            let screen = window.size.height + system.top + system.bottom
            ZStack(alignment: .bottomTrailing) {
                Color(argb: 0x8014_1617)
                    .ignoresSafeArea()
                    .opacity(isUp ? 1 : 0)
                    .accessibilityHidden(true)
                panel(bottom: max(Self.leastBottom, Self.bottom - system.bottom))
                    .frame(maxWidth: window.size.width > Self.wideWindow ? Self.widest : .infinity)
                    .frame(maxHeight: screen * Self.highest - system.bottom, alignment: .bottom)
                    .offset(y: isUp ? 0 : window.size.height)
            }
            .frame(width: window.size.width, height: window.size.height, alignment: .bottomTrailing)
        }
        .environment(\.rowGround, \.group)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, onClose)
        .onAppear {
            withAnimation(reduceMotion ? nil : .easeOut(duration: 0.2)) { isUp = true }
            UIAccessibility.post(notification: .screenChanged, argument: nil)
        }
    }

    /// It scrolls only if it is higher than the screen.
    private func panel(bottom: CGFloat) -> some View {
        ViewThatFits(in: .vertical) {
            inside(bottom)
            ScrollView { inside(bottom) }
        }
        .foregroundColor(style.color(\.ink))
        .background {
            UnevenRoundedRectangle(topLeadingRadius: style.sheetRound, topTrailingRadius: style.sheetRound)
                .fill(style.color(\.sheet))
                .ignoresSafeArea(edges: [.bottom, .trailing])
        }
    }

    private func inside(_ bottom: CGFloat) -> some View {
        VStack(alignment: .leading, spacing: 16) { content }
            .padding(.horizontal, 20)
            .padding(.top, 24)
            .padding(.bottom, bottom)
    }
}

/// The question or the name at the top of a sheet.
struct SheetTitle: View {
    let title: String
    let text: String
    @Environment(\.style) private var style

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title).textStyle(.title).accessibilityAddTraits(.isHeader)
            Text(text).textStyle(.small).foregroundColor(style.color(\.muted))
        }
    }
}
