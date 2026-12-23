import SwiftUI

/// Ctrl, Alt, Shift and Win, which stay down until the next key, and keys a phone does not have.
struct ExtraKeysBar: View {
    @ObservedObject var keys: SpecialKeys

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(HoldKey.allCases, id: \.self) { key in
                    KeyButton(label: key.rawValue, isHeld: keys.held.contains(key)) { keys.toggle(key) }
                }
                ForEach(ExtraKey.all, id: \.self) { key in
                    KeyButton(label: key.label, spoken: key.spoken) { keys.press(key.evdev) }
                }
            }
            .padding(.horizontal, 12)
            .padding(.top, 8)
            .padding(.bottom, 2)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Extra keys")
    }
}

private struct KeyButton: View {
    let label: String
    var spoken: String?
    var isHeld = false
    let action: () -> Void
    @Environment(\.style) private var style

    var body: some View {
        Button(action: action) {
            Text(label)
                .textStyle(.body)
                .padding(.horizontal, 12)
                .padding(.vertical, 4)
                .frame(minWidth: 48, minHeight: 44)
                .foregroundColor(style.frameColor(isHeld ? \.onMain : \.ink))
                .background(style.frameColor(isHeld ? \.main : \.picked))
                .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
        .buttonStyle(Pressable())
        .accessibilityLabel(spoken ?? label)
        .accessibilityAddTraits(isHeld ? .isSelected : [])
    }
}
