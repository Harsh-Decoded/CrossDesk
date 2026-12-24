import Combine
import XCTest
@testable import CrossDesk

/// Copy and paste of files, as the page of a session shows it.
@MainActor
final class SessionFilesTests: XCTestCase {
    private let core = FakeCore()
    private let session = FakeSession(.computer)
    private var folders = PhoneFolders.sample()

    private func live(_ session: FakeSession? = nil) -> LiveSession {
        LiveSession(
            core: core, session: session ?? self.session, rights: nil, video: VideoRenderer(),
            pasteboard: PasteboardBridge(), folders: folders, speaker: Speaker()
        )
    }

    func testAFileKeepsItsLineUntilItIsClosed() {
        let live = live()
        live.show(.sample(id: "a", percent: 10))
        live.show(.sample(id: "b", percent: 0))
        live.show(.sample(id: "a", percent: 100))
        XCTAssertEqual(live.files.map(\.percent), [100, 0])
        live.stop(live.files[1])
        XCTAssertEqual(session.stoppedFiles, ["b"])
        live.close(live.files[0])
        XCTAssertEqual(live.files.map(\.id), ["b"])
        XCTAssertEqual(core.closedFiles, ["a"])
    }

    func testALineThatIsOverGoesAway() {
        let live = live()
        let ready = FileRow.waiting("3 files are ready", action: .paste)
        live.show(ready)
        live.show(.sample(id: "a", percent: 10))
        live.show(ready.gone)
        live.show(ready.gone)
        XCTAssertEqual(live.files.map(\.id), ["a"])
        XCTAssertEqual(core.closedFiles, [], "the core knows that already")
    }

    func testLinesOfAnotherSessionDoNotBelongHere() {
        let live = live()
        var other = FileRow.sample(id: "a", percent: 10)
        other.sessionId = "2"
        live.show(other)
        XCTAssertEqual(live.files, [])
    }

    func testLinesThatCameBeforeThePageAreShown() {
        core.files = [.waiting("3 files copied", action: .save)]
        XCTAssertEqual(live().files.map(\.name), ["3 files copied"])
    }

    func testFilesCanBePastedOnAComputerThatIsControlled() {
        XCTAssertTrue(live().canPasteFiles)
        XCTAssertFalse(live(FakeSession(.phone)).canPasteFiles)
        XCTAssertFalse(live(FakeSession(.onlyWatched)).canPasteFiles)
    }

    func testTheListOfFilesOpensInsteadOfMore() {
        let live = live()
        live.openMore()
        live.chooseFiles()
        XCTAssertFalse(live.showsMore)
        XCTAssertEqual(live.systemPage, .chooseFiles)
    }

    /// Then a line says why, before anybody chooses files.
    func testNobodyChoosesFilesThatCannotBePasted() {
        session.canOffer = false
        let live = live()
        live.openMore()
        live.chooseFiles()
        XCTAssertFalse(live.showsMore)
        XCTAssertNil(live.systemPage)
    }

    func testTheCoreGetsTheChosenFilesAndDeletesTheCopies() async throws {
        let inbox = URL.newFolder()
        let copies = ["gate.jpg", "roof.jpg"].map(inbox.appendingPathComponent)
        for copy in copies { try Data(copy.lastPathComponent.utf8).write(to: copy) }
        live().offer(copies)
        await wait(until: { session.offered.count == 2 })
        XCTAssertEqual(session.offered.map(\.name), ["gate.jpg", "roof.jpg"])
        XCTAssertEqual(session.offered[1].contents.read(start: 0, length: 100), Data("roof.jpg".utf8))
        session.offered.forEach { $0.contents.letGo() }
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folders.chosen.path), [])
    }

    func testPasteReachesTheCore() {
        live().pasteFiles()
        XCTAssertEqual(session.pastes, 1)
    }

    /// The core says "Make room first" before anything is sent.
    func testTheCoreHearsHowMuchRoomThereIsForWhatItSaves() async {
        folders.freeBytes = { 620_000_000 }
        live().saveFiles()
        await wait(until: { !session.saves.isEmpty })
        XCTAssertEqual(session.saves, [620_000_000])
    }

    func testVoiceOverSaysTheStartTheEndAndEveryProblem() {
        let live = live()
        var heard: [String] = []
        let hearing = live.fileNews.sink { heard.append($0) }
        defer { hearing.cancel() }

        for percent: UInt8 in [0, 10, 99, 100, 100] { live.show(.sample(id: "a", percent: percent)) }
        XCTAssertEqual(heard, ["plan.pdf. 0 of 100 MB", "plan.pdf. saved"])

        heard = []
        let copied = FileRow.waiting("3 files copied", action: .save)
        live.show(copied)
        live.show(copied)
        live.show(.waiting("Files were not saved", action: .close, problem: true))
        live.show(copied.gone)
        XCTAssertEqual(heard, ["3 files copied. ", "Files were not saved. "])

        heard = []
        live.show(.waiting("plan.pdf is ready", action: .paste))
        live.show(.sample(id: "copied-1", percent: 0))
        XCTAssertEqual(heard, ["plan.pdf is ready. ", "plan.pdf. 0 of 100 MB"])
    }

    /// "More" closes and the line stays as it is, so nobody would know that the second touch was heard.
    func testVoiceOverSaysAProblemAgainWhenThePersonTriesAgain() {
        let live = live()
        var heard: [String] = []
        let hearing = live.fileNews.sink { heard.append($0) }
        defer { hearing.cancel() }

        let problem = FileRow.waiting("Files were not pasted", action: .save, problem: true)
        live.show(problem)
        live.show(problem)
        XCTAssertEqual(heard, ["Files were not pasted. ", "Files were not pasted. "])

        // Only its button goes, which is no news.
        var last = problem
        last.action = .close
        live.show(last)
        XCTAssertEqual(heard.count, 2)
    }

    /// Files that were pasted: their line goes away when all have arrived.
    func testVoiceOverDoesNotSayAtTheEndThatFilesAreOnTheirWay() {
        let live = live()
        live.show(.sample(id: "a", percent: 90))
        live.show(.sample(id: "b", percent: 90))
        var heard: [String] = []
        let hearing = live.fileNews.sink { heard.append($0) }
        defer { hearing.cancel() }

        live.show(FileRow.sample(id: "a", percent: 90).gone)
        var sent = FileRow.sample(id: "b", percent: 90).gone
        sent.note = "100 MB, sent"
        live.show(sent)
        XCTAssertEqual(heard, ["plan.pdf", "plan.pdf. 100 MB, sent"])
    }
}
