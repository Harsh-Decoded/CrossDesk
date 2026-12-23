import Foundation

/// Brings the news of the core, which can come from any thread, to the main thread in order.
final class CoreEvents: AppListener, @unchecked Sendable {
    @MainActor var onChange: () -> Void = {}
    @MainActor var onFile: (FileRow) -> Void = { _ in }

    func changed() {
        DispatchQueue.main.async { self.onChange() }
    }

    func file(row: FileRow) {
        DispatchQueue.main.async { self.onFile(row) }
    }
}
