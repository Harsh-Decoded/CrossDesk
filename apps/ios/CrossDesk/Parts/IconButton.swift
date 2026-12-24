import SwiftUI

/// A square button with only an icon. Its name is for VoiceOver and for very large text.
struct IconButton: View {
    let icon: IconName
    let name: String
    var stroke: CGFloat = 1.5
    /// It stands in a row with other things, where there is less room.
    var isSlim = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(name: icon, size: isSlim ? 20 : 24, stroke: stroke)
                .frame(width: isSlim ? 44 : 48, height: isSlim ? 44 : 48)
        }
        .buttonStyle(Pressable())
        .accessibilityLabel(name)
        .accessibilityShowsLargeContentViewer {
            Text(name)
        }
    }
}
