import SwiftUI

/// Asks before a device leaves the saved ones.
struct ForgetSheet: View {
    let name: String
    let onForget: () throws -> Void
    let onForgotten: () -> Void
    let onCancel: () -> Void
    @State private var problem: String?

    var body: some View {
        Sheet(onClose: onCancel) {
            SheetTitle(
                title: "Forget \(name)?",
                text: "It leaves your saved devices. To connect again you need its ID or address."
            )
            if let problem { ProblemLine(text: problem) }
            SideBySide(spacing: 10) {
                ActionButton(title: "Cancel", action: onCancel)
                    .keyboardShortcut(.cancelAction)
                ActionButton(title: "Forget", kind: .remove, action: forget)
            }
        }
    }

    private func forget() {
        do {
            try onForget()
            onForgotten()
        } catch {
            problem = problemText(error)
        }
    }
}
