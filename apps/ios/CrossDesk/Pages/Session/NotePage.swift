import SwiftUI

/// Before and after a session: one calm message, and what to do next.
struct NotePage: View {
    let note: Note
    let target: SessionTarget
    let onConnect: (_ password: String?) -> Void
    let onForget: (String) throws -> Void
    let onClose: () -> Void

    @Environment(\.style) private var style
    @State private var isForgetting = false

    var body: some View {
        GeometryReader { window in
            ScrollView {
                message
                    .frame(maxWidth: 420)
                    .padding(.horizontal, 28)
                    .padding(.vertical, 24)
                    .frame(maxWidth: .infinity, minHeight: window.size.height)
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            Color.clear
                .frame(height: 0)
                .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
        }
        .background(style.color(\.page), ignoresSafeAreaEdges: .all)
        .foregroundColor(style.color(\.ink))
        .disabled(isForgetting)
        .overlay {
            if isForgetting {
                ForgetSheet(
                    name: target.name, onForget: { try onForget(target.id) }, onForgotten: onClose,
                    onCancel: { isForgetting = false }
                )
            }
        }
        .onAppear { say(note) }
        .onChange(of: note, perform: say)
        .accessibilityElement(children: .contain)
        .accessibilityAction(.escape, onClose)
    }

    private func say(_ note: Note) {
        announce("\(note.title). \(note.text)")
    }

    private var message: some View {
        VStack(spacing: 22) {
            DevicePicture(platform: target.platform, isLit: note.isThere, size: 64, isOnPage: true)
            VStack(spacing: 8) {
                Text(note.title).textStyle(.title).accessibilityAddTraits(.isHeader)
                Text(note.text).textStyle(.body).foregroundColor(style.color(\.pageMuted))
            }
            .multilineTextAlignment(.center)
            if note.busy { BusyBar() }
            if let code = note.code { NoteCode(code: code, hint: note.codeHint) }
            if let label = note.password {
                // Asking again is the first thing to do then, so it has the strong button.
                PasswordField(label: label, device: target.name, isMain: note.again == nil) { onConnect($0) }
            }
            buttons
        }
    }

    private var buttons: some View {
        VStack(spacing: 10) {
            if let again = note.again {
                ActionButton(title: again, kind: .main) { onConnect(nil) }
            }
            if note.canForget {
                ActionButton(title: "Forget this device…", kind: .danger) { isForgetting = true }
            }
            ActionButton(title: note.close, kind: .page, action: onClose)
                .keyboardShortcut(.cancelAction)
        }
    }
}

/// The code that both people must see.
private struct NoteCode: View {
    let code: String
    let hint: String
    @Environment(\.style) private var style

    var body: some View {
        VStack(spacing: 2) {
            Text(code).monospacedDigit().textStyle(.code)
            Text(hint).textStyle(.small).foregroundColor(style.color(\.muted))
        }
        .multilineTextAlignment(.center)
        .padding(16)
        .frame(maxWidth: .infinity)
        .background(style.color(\.card))
        .clipShape(RoundedRectangle(cornerRadius: style.round))
        .accessibilityElement(children: .combine)
    }
}

private struct PasswordField: View {
    let label: String
    let device: String
    let isMain: Bool
    let onConnect: (String) -> Void

    @Environment(\.style) private var style
    @State private var password = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label)
                .textStyle(.body)
                .foregroundColor(style.color(\.pageMuted))
                .accessibilityHidden(true)
            SideBySide(spacing: 8) {
                SecureField("", text: $password)
                    .textStyle(.body)
                    .submitLabel(.go)
                    .onSubmit(connect)
                    .padding(.horizontal, 16)
                    .frame(minHeight: 48)
                    .background(style.color(\.card))
                    .clipShape(RoundedRectangle(cornerRadius: style.round))
                    .accessibilityLabel("Password of \(device)")
                ActionButton(title: "Connect", kind: isMain ? .main : .page, isWide: false, action: connect)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func connect() {
        guard !password.isEmpty else { return }
        let typed = password
        password = ""
        onConnect(typed)
    }
}

/// A bar that moves as long as nobody knows how long it takes. It stands still if the person asked
/// for less movement.
private struct BusyBar: View {
    @Environment(\.style) private var style
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isAtEnd = false

    private static let width: CGFloat = 200
    private static let part: CGFloat = 40

    var body: some View {
        Capsule()
            .fill(style.color(\.rest))
            .frame(width: Self.width, height: 6)
            .overlay(alignment: .leading) {
                Capsule()
                    .fill(style.color(\.lit))
                    .frame(width: Self.part)
                    .offset(x: isAtEnd ? Self.width - Self.part : 0)
            }
            .onAppear {
                guard !reduceMotion else { return }
                withAnimation(.easeInOut(duration: 1.2).repeatForever(autoreverses: true)) { isAtEnd = true }
            }
            .accessibilityElement()
            .accessibilityLabel("Connecting")
    }
}
