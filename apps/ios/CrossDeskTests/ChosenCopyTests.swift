import XCTest
@testable import CrossDesk

final class ChosenCopyTests: XCTestCase {
    private let phone = URL.newFolder()
    private var folder: URL { phone.appendingPathComponent("Chosen files") }

    override func tearDown() {
        try? FileManager.default.removeItem(at: phone)
    }

    /// What iOS gives to the app when the person has chosen a file.
    private func copy(_ name: String, _ text: String) throws -> URL {
        let copy = phone.appendingPathComponent(name)
        try Data(text.utf8).write(to: copy)
        return copy
    }

    func testTheCoreKnowsAChosenFile() throws {
        let copy = try copy("site-gate.jpg", "a gate")
        let made = Date(timeIntervalSince1970: 1_766_440_800)
        try FileManager.default.setAttributes([.modificationDate: made], ofItemAtPath: copy.path)
        let file = ChosenFile(copy: copy, folder: folder)
        XCTAssertEqual(file.name, "site-gate.jpg")
        XCTAssertEqual(file.size, 6)
        XCTAssertEqual(file.modified, 1_766_440_800)
    }

    func testAFileIsReadFromAnyPlaceToItsEnd() throws {
        let contents = ChosenCopy(try copy("site-gate.jpg", "a gate"), folder: folder)
        XCTAssertEqual(contents.read(start: 0, length: 3), Data("a g".utf8))
        XCTAssertEqual(contents.read(start: 3, length: 3), Data("ate".utf8))
        XCTAssertEqual(contents.read(start: 0, length: 3), Data("a g".utf8))
        XCTAssertEqual(contents.read(start: 4, length: 100), Data("te".utf8))
        XCTAssertEqual(contents.read(start: 6, length: 100), Data())
    }

    func testTwoCallsCanReadAtTheSameTime() throws {
        let text = String(repeating: "0123456789", count: 10_000)
        let contents = ChosenCopy(try copy("numbers.txt", text), folder: folder)
        DispatchQueue.concurrentPerform(iterations: 200) { turn in
            let piece = contents.read(start: UInt64(turn * 10), length: 10)
            XCTAssertEqual(piece, Data("0123456789".utf8))
        }
    }

    /// iOS deletes what it made after a while, also while the app is open.
    func testTheAppTakesTheCopyIntoItsOwnFolder() throws {
        let copy = try copy("site-gate.jpg", "a gate")
        let contents = ChosenCopy(copy, folder: folder)
        XCTAssertFalse(copy.isThere)
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path).count, 1)
        XCTAssertEqual(contents.read(start: 0, length: 6), Data("a gate".utf8))
    }

    func testTheCopyIsGoneWhenTheCoreNeedsItNoMore() throws {
        let gate = ChosenCopy(try copy("site.jpg", "a gate"), folder: folder)
        let roof = ChosenCopy(try copy("site.jpg", "a roof"), folder: folder)
        gate.letGo()
        XCTAssertNil(gate.read(start: 0, length: 6))
        XCTAssertEqual(roof.read(start: 0, length: 6), Data("a roof".utf8))
        roof.letGo()
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path), [])
    }

    /// Some documents are folders. With a size of zero, one would arrive as an empty file.
    func testAFolderCannotBeReadAndIsNotEmpty() throws {
        let package = phone.appendingPathComponent("notes.rtfd")
        try FileManager.default.createDirectory(at: package, withIntermediateDirectories: true)
        let file = ChosenFile(copy: package, folder: folder)
        XCTAssertGreaterThan(file.size, 0)
        XCTAssertNil(file.contents.read(start: 0, length: 1))
        file.contents.letGo()
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path), [])
    }

    func testAFileThatIsNotThereCannotBeRead() {
        let file = ChosenFile(copy: phone.appendingPathComponent("gone.jpg"), folder: folder)
        XCTAssertGreaterThan(file.size, 0)
        XCTAssertNil(file.contents.read(start: 0, length: 1))
    }
}
