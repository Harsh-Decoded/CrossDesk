import SwiftUI

/// A square button with only an icon. Its name is for VoiceOver and for very large text.
struct IconButton: View {
    let icon: IconName
    let name: String
    var stroke: CGFloat = 1.5
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(name: icon, size: 24, stroke: stroke)
                .frame(width: 48, height: 48)
        }
        .buttonStyle(Pressable())
        .accessibilityLabel(name)
        .accessibilityShowsLargeContentViewer {
            Text(name)
        }
    }
}
