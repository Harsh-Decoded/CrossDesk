import XCTest
@testable import CrossDesk

@MainActor
final class LiveSessionTests: XCTestCase {
    private let core = FakeCore()

    private func live(_ session: FakeSession, rights: Rights? = nil) -> LiveSession {
        LiveSession(core: core, session: session, rights: rights, video: VideoRenderer())
    }

    func testAComputerHasEveryTool() {
        let live = live(FakeSession(.computer))
        XCTAssertEqual(live.tools, [.mode, .keyboard, .keys, .zoom, .more])
        XCTAssertEqual(live.codeText, "Code 418 902")
    }

    func testAPhoneHasNoPointerAndNoExtraKeys() {
        let live = live(FakeSession(.phone))
        XCTAssertEqual(live.tools, [.keyboard, .zoom, .more])
        XCTAssertEqual(live.input.mode, .touch)
    }

    func testWhoOnlyWatchesHasNoToolsToControl() {
        let live = live(FakeSession(.onlyWatched))
        XCTAssertEqual(live.tools, [.zoom, .more])
        XCTAssertEqual(live.codeText, "Only watching, code 418 902")
    }

    func testLosingControlPutsTheKeysAway() {
        let live = live(FakeSession(.computer))
        live.isTyping = true
        live.showsKeys = true
        live.change(.watching)
        XCTAssertFalse(live.isTyping)
        XCTAssertFalse(live.showsKeys)
        XCTAssertFalse(live.canControl)
    }

    func testMoreClosesTheKeyboard() {
        let live = live(FakeSession(.computer))
        live.isTyping = true
        live.openMore()
        XCTAssertTrue(live.showsMore)
        XCTAssertFalse(live.isTyping)
        live.closeMore()
        XCTAssertFalse(live.showsMore)
    }

    func testMouseAndTouchAreRemembered() {
        let before = InputMode.saved
        defer { InputMode.saved = before }
        InputMode.saved = .mouse
        let first = live(FakeSession(.computer))
        first.swapMode()
        XCTAssertEqual(first.input.mode, .touch)
        XCTAssertEqual(live(FakeSession(.computer)).input.mode, .touch)
    }

    func testTheChoicesOfMoreReachTheOtherDevice() {
        let session = FakeSession(.computer)
        let live = live(session)
        XCTAssertEqual(live.screenId, 7)
        live.press(KeyAction(id: "task", label: "Task Manager", keys: "", codes: [29, 42, 1]))
        live.pick(.sharp)
        live.pickScreen(8)
        live.shareClipboard(false)
        live.disconnect()
        XCTAssertEqual(session.pressed, [[29, 42, 1]])
        XCTAssertEqual(session.quality, .sharp)
        XCTAssertEqual(session.screenId, 8)
        XCTAssertEqual(session.sharesClipboard, false)
        XCTAssertTrue(session.isEnded)
    }

    func testAFileKeepsItsLineUntilItIsClosed() {
        let session = FakeSession(.computer)
        let live = live(session)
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
}
