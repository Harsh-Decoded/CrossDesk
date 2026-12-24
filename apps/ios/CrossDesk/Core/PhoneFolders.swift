import Foundation

/// The folders of the app on this phone. None of them goes into a backup.
struct PhoneFolders {
    /// Settings, the key of this phone and the devices it knows. Nobody sees this folder.
    let data: URL
    /// Files that others sent. The app Files shows this folder, so nothing else may lie in it.
    let received: URL
    /// Copies of the files that the person chose, until the core has closed them.
    let chosen: URL
    /// The room for received files, or nil if iOS does not say. It takes iOS a moment to find out,
    /// so do not ask on the main thread. A test cannot fill a phone, so it has an answer of its own.
    var freeBytes: @Sendable () -> UInt64?

    /// The parameters are the folders that iOS gives to the app.
    init(applicationSupport: URL, documents: URL, caches: URL) throws {
        data = applicationSupport.appendingPathComponent("CrossDesk", isDirectory: true)
        received = documents
        chosen = caches.appendingPathComponent("Chosen files", isDirectory: true)
        freeBytes = { documents.freeBytes }
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
        // Restored from a backup, a second phone would be the same device to everybody.
        try Self.leaveOutOfBackups(data)
        // Nobody could take the place of this phone with these files, so the app starts anyway.
        try? Self.leaveOutOfBackups(received)
        // The app was ended while copies were still needed. Nobody can ask for them any more.
        try? FileManager.default.removeItem(at: chosen)
    }

    static func ofThisApp() throws -> PhoneFolders {
        try PhoneFolders(
            applicationSupport: find(.applicationSupportDirectory), documents: find(.documentDirectory),
            caches: find(.cachesDirectory)
        )
    }

    private static func find(_ folder: FileManager.SearchPathDirectory) throws -> URL {
        try FileManager.default.url(for: folder, in: .userDomainMask, appropriateFor: nil, create: true)
    }

    /// iOS can forget this when files change, so the app says it again at every start.
    private static func leaveOutOfBackups(_ place: URL) throws {
        var folder = place
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try folder.setResourceValues(values)
    }
}

extension URL {
    fileprivate var freeBytes: UInt64? {
        // Asked for this value, iOS also counts what it would delete to make room.
        let values = try? currentValues([.volumeAvailableCapacityForImportantUsageKey])
        // Zero also stands for "not known". Then saving goes on, and the core says if there is no room.
        guard let bytes = values?.volumeAvailableCapacityForImportantUsage, bytes > 0 else { return nil }
        return UInt64(bytes)
    }

    /// What is true now. A URL keeps the answers it got before, and away from the main thread it never
    /// forgets them by itself.
    func currentValues(_ keys: Set<URLResourceKey>) throws -> URLResourceValues {
        var url = self
        url.removeAllCachedResourceValues()
        return try url.resourceValues(forKeys: keys)
    }
}
