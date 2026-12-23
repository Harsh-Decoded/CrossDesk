import SwiftUI
import UIKit

/// The answer appears where the action was: "Copy" turns into "Copied".
struct CopyButton: View {
    let text: String
    /// What is copied, for VoiceOver: "its ID".
    let what: String

    @Environment(\.style) private var style
    @State private var isCopied = false

    private static let showCopied: UInt64 = 3_000_000_000 // 3 seconds

    var body: some View {
        Button(action: copy) {
            ZStack(alignment: .trailing) {
                // Keeps the place, so that nothing moves when the word changes.
                Text("Copied").hidden()
                Text(isCopied ? "Copied" : "Copy")
            }
            .textStyle(.strong)
            .foregroundColor(style.color(\.link))
            .padding(.horizontal, 4)
            .frame(minHeight: 48)
        }
        .buttonStyle(Pressable())
        .accessibilityLabel(isCopied ? "Copied" : "Copy \(what)")
        .task(id: isCopied) {
            guard isCopied else { return }
            try? await Task.sleep(nanoseconds: Self.showCopied)
            isCopied = false
        }
    }

    private func copy() {
        UIPasteboard.general.string = text
        isCopied = true
        announce("Copied")
    }
}
