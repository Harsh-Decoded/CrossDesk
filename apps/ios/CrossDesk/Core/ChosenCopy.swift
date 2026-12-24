import Foundation

/// The contents of a file that the person chose: a copy that iOS made for this app. It is gone as
/// soon as the core does not need it any more.
final class ChosenCopy: ChosenContents {
    fileprivate let place: URL

    /// Takes the copy into a folder of the app. Where iOS puts it, it can be gone after a minute, also
    /// while the app is open.
    init(_ copy: URL, folder: URL) {
        let own = folder.appendingPathComponent(UUID().uuidString)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try FileManager.default.moveItem(at: copy, to: own)
            place = own
        } catch {
            place = copy
        }
    }

    func read(start: UInt64, length: UInt32) -> Data? {
        // The core calls from a thread of its own. Without a pool, every piece of a large file would
        // stay in memory until that thread ends.
        autoreleasepool { try? piece(from: start, length: Int(length)) }
    }

    /// Opens the file each time: an open one has only one position, and two calls can overlap.
    private func piece(from start: UInt64, length: Int) throws -> Data {
        let file = try FileHandle(forReadingFrom: place)
        defer { try? file.close() }
        try file.seek(toOffset: start)
        // Nothing is left at the end of the file.
        return try file.read(upToCount: length) ?? Data()
    }

    func letGo() {
        try? FileManager.default.removeItem(at: place)
    }
}

extension ChosenFile {
    /// `copy` is what iOS made for this app when the person chose the file.
    init(copy: URL, folder: URL) {
        let contents = ChosenCopy(copy, folder: folder)
        let facts = try? contents.place.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey])
        let modified = facts?.contentModificationDate?.timeIntervalSince1970.rounded(.down)
        self.init(
            name: copy.lastPathComponent,
            // Some documents are folders, which have no size and cannot be read as one file. With zero
            // bytes they would arrive as empty files. With one, the core tries to read them and says
            // that it cannot.
            size: UInt64(facts?.fileSize ?? 1),
            modified: modified.flatMap { UInt64(exactly: $0) },
            contents: contents
        )
    }
}
