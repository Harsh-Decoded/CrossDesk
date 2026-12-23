import SwiftUI

/// The one field to reach a device: by name, ID or address.
struct ConnectField: View {
    @Binding var text: String
    let onConnect: () -> Void

    @Environment(\.style) private var style
    private static let connectTo = "Connect to name, ID or address"

    private var isTyped: Bool { !text.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        SideBySide(spacing: 12) {
            HStack(spacing: 12) {
                Icon(name: .search, size: 21)
                    .foregroundColor(style.frameColor(\.fieldMuted))
                input
            }
            if isTyped { connectButton }
        }
        .padding(.leading, 16)
        .padding(.trailing, 4)
        .background(style.frameColor(\.field))
        .clipShape(RoundedRectangle(cornerRadius: style.round))
    }

    private var input: some View {
        TextField(
            Self.connectTo, text: $text,
            prompt: Text(Self.connectTo).foregroundColor(style.frameColor(\.fieldMuted))
        )
        .textStyle(.body)
        .foregroundColor(style.frameColor(\.fieldInk))
        // Names have spaces and addresses have dots. Nothing typed here is corrected.
        .keyboardType(.webSearch)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .submitLabel(.go)
        .onSubmit(onConnect)
        .frame(minHeight: 52)
    }

    private var connectButton: some View {
        Button(action: onConnect) {
            Text("Connect")
                .textStyle(.strong)
                .padding(.horizontal, 16)
                .padding(.vertical, 6)
                .frame(minHeight: 44)
                .foregroundColor(style.color(\.onFill))
                .background(style.color(\.fill))
                .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
        .buttonStyle(Pressable())
    }
}
