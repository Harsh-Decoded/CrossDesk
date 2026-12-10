import UIKit

/// Lets the core read and write the iOS clipboard. UIPasteboard must be used on the main thread.
final class PasteboardBridge: ClipboardBridge, @unchecked Sendable {
    func readText() -> String? {
        onMain { UIPasteboard.general.string }
    }

    func writeText(text: String) {
        onMain { UIPasteboard.general.string = text }
    }

    private func onMain<T>(_ work: () -> T) -> T {
        Thread.isMainThread ? work() : DispatchQueue.main.sync(execute: work)
    }
}
