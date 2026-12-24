import XCTest
@testable import CrossDesk

final class PhoneFoldersTests: XCTestCase {
    /// The person sees the Documents folder in the app Files. Files of earlier versions move there.
    func testOnlyReceivedFilesLieWhereThePersonSeesThem() throws {
        let phone = URL.newFolder()
        let documents = phone.appendingPathComponent("Documents", isDirectory: true)
        try FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: phone) }
        let folders = PhoneFolders.sample(in: phone)
        let old = folders.data.appendingPathComponent("Downloads")
        try FileManager.default.createDirectory(at: old, withIntermediateDirectories: true)
        try Data("plan".utf8).write(to: old.appendingPathComponent("plan.pdf"))

        let core = try CrossDeskCore(
            dataDir: folders.data.path, deviceName: "iPhone", clipboard: nil, soundOutput: nil,
            appearance: Appearance(files: BrandFolder(folder: nil), clock: SystemClock()), listener: CoreEvents(),
            downloadPlace: .folder(path: folders.received.path)
        )
        try core.useTheme(theme: .dark)
        XCTAssertEqual(core.overview(addresses: []).settings.downloadFolder, folders.received.path)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: documents.path), ["plan.pdf"])
        XCTAssertFalse(old.isThere)
    }

    /// Copies that were still needed when the app was ended. Nothing else is deleted.
    func testOldCopiesOfChosenFilesAreDeletedAtTheStart() throws {
        let phone = URL.newFolder()
        defer { try? FileManager.default.removeItem(at: phone) }
        let copy = PhoneFolders.sample(in: phone).chosen.appendingPathComponent("copy")
        let other = phone.appendingPathComponent("Caches/other")
        try FileManager.default.createDirectory(
            at: copy.deletingLastPathComponent(), withIntermediateDirectories: true
        )
        try Data("gate".utf8).write(to: copy)
        try Data("other".utf8).write(to: other)

        _ = PhoneFolders.sample(in: phone)
        XCTAssertFalse(copy.isThere)
        XCTAssertTrue(other.isThere)
    }

    /// Otherwise "Make room first" would come again after the person has made room. A file stands for
    /// the phone here: its size can be changed.
    func testAFolderSaysWhatIsTrueNow() throws {
        let folder = URL.newFolder()
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = folder.appendingPathComponent("film.mkv")
        for size in [10, 2000] {
            // By its path, so that the URL does not hear of the change.
            FileManager.default.createFile(atPath: file.path, contents: Data(count: size))
            XCTAssertEqual(try file.currentValues([.fileSizeKey]).fileSize, size)
        }
    }
}
