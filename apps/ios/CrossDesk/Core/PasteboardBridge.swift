import UIKit

/// Lets the core read and write the clipboard of the phone.
///
/// The core looks twice a second as soon as a session runs, which is before its page is there. iOS
/// asks the person each time an app reads a text of another app. So a text is read only if it was
/// copied while the page shares it, and only once.
final class PasteboardBridge: ClipboardBridge, @unchecked Sendable {
    // Both are used on the main thread only.
    private var isShared = false
    private var seenChange = 0

    /// What was copied before is not shared.
    @MainActor
    func share(_ isOn: Bool) {
        guard isOn != isShared else { return }
        isShared = isOn
        seenChange = UIPasteboard.general.changeCount
    }

    /// The text that was copied since the last time, or nil.
    func readText() -> String? {
        guard onMain(isNew) else { return nil }
        // Not on the main thread: iOS may wait for the person's answer, or get the text from a Mac.
        return UIPasteboard.general.string
    }

    func writeText(text: String) {
        onMain { UIPasteboard.general.string = text }
    }

    private func isNew() -> Bool {
        let change = UIPasteboard.general.changeCount
        guard isShared, change != seenChange else { return false }
        seenChange = change
        return true
    }

    private func onMain<T>(_ work: () -> T) -> T {
        Thread.isMainThread ? work() : DispatchQueue.main.sync(execute: work)
    }
}
