import XCTest
@testable import CrossDesk

final class PhoneFoldersTests: XCTestCase {
    /// The person sees the Documents folder in the app Files. Files of earlier versions move there.
    func testOnlyReceivedFilesLieWhereThePersonSeesThem() throws {
        let phone = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let documents = phone.appendingPathComponent("Documents", isDirectory: true)
        try FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: phone) }
        let folders = try PhoneFolders(
            applicationSupport: phone.appendingPathComponent("Application Support"), documents: documents
        )
        let old = folders.data.appendingPathComponent("Downloads")
        try FileManager.default.createDirectory(at: old, withIntermediateDirectories: true)
        try Data("plan".utf8).write(to: old.appendingPathComponent("plan.pdf"))

        let core = try CrossDeskCore(
            dataDir: folders.data.path, deviceName: "iPhone", clipboard: nil, soundOutput: nil,
            appearance: Appearance(files: BrandFolder(folder: nil), clock: SystemClock()), listener: CoreEvents(),
            downloadFolder: folders.received.path
        )
        try core.useTheme(theme: .dark)
        XCTAssertEqual(core.overview(addresses: []).settings.downloadFolder, folders.received.path)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: documents.path), ["plan.pdf"])
        XCTAssertFalse(FileManager.default.fileExists(atPath: old.path))
    }
}
