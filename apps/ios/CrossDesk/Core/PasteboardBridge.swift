import UIKit

/// Lets the core read and write the iOS clipboard. UIPasteboard must be used on the main thread.
///
/// iOS asks the person each time an app reads a text of another app. The core looks every second,
/// so each text is read only once, and not at all if it was there before the session.
final class PasteboardBridge: ClipboardBridge, @unchecked Sendable {
    private var seenChange = UIPasteboard.general.changeCount
    private var text: String?

    /// What was copied before a session is not shared.
    func startSession() {
        onMain {
            seenChange = UIPasteboard.general.changeCount
            text = nil
        }
    }

    func readText() -> String? {
        onMain {
            let change = UIPasteboard.general.changeCount
            if change != seenChange {
                seenChange = change
                text = UIPasteboard.general.string
            }
            return text
        }
    }

    func writeText(text: String) {
        onMain { UIPasteboard.general.string = text }
    }

    private func onMain<T>(_ work: () -> T) -> T {
        Thread.isMainThread ? work() : DispatchQueue.main.sync(execute: work)
    }
}
