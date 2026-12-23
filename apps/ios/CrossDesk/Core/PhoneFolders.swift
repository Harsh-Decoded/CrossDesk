import Foundation

/// The two folders of the app on this phone. Neither goes into a backup.
struct PhoneFolders {
    /// Settings, the key of this phone and the devices it knows. Nobody sees this folder.
    let data: URL
    /// Files that others sent. The app Files shows this folder, so nothing else may lie in it.
    let received: URL

    /// The parameters are the folders that iOS gives to the app.
    init(applicationSupport: URL, documents: URL) throws {
        data = applicationSupport.appendingPathComponent("CrossDesk", isDirectory: true)
        received = documents
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
        // Restored from a backup, a second phone would be the same device to everybody.
        try Self.leaveOutOfBackups(data)
        // Nobody could take the place of this phone with these files, so the app starts anyway.
        try? Self.leaveOutOfBackups(received)
    }

    static func ofThisApp() throws -> PhoneFolders {
        try PhoneFolders(applicationSupport: find(.applicationSupportDirectory), documents: find(.documentDirectory))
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
