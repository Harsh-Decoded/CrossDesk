import UIKit
import XCTest
@testable import CrossDesk

@MainActor
final class LiveSessionTests: XCTestCase {
    private let core = FakeCore()
    private let pasteboard = PasteboardBridge()

    private func live(_ session: FakeSession, video: VideoRenderer = VideoRenderer()) -> LiveSession {
        LiveSession(
            core: core, session: session, rights: nil, video: video, pasteboard: pasteboard, speaker: Speaker()
        )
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
        live.flipKeys()
        live.keys.toggle(.ctrl)
        live.change(.watching)
        XCTAssertFalse(live.isTyping)
        XCTAssertFalse(live.showsKeys)
        XCTAssertTrue(live.keys.held.isEmpty)
        XCTAssertFalse(live.canControl)
    }

    func testNoKeyIsHeldThatNobodySees() {
        let live = live(FakeSession(.computer))
        live.flipKeys()
        live.keys.toggle(.ctrl)
        live.flipKeys()
        XCTAssertFalse(live.showsKeys)
        XCTAssertTrue(live.keys.held.isEmpty)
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

    func testTheOtherPointerCanBeHidden() {
        let live = live(FakeSession(.computer))
        XCTAssertEqual(live.showsPointer, true)
        live.showPointer(false)
        XCTAssertEqual(live.showsPointer, false)
        XCTAssertEqual(core.pointers, [false])
        XCTAssertNil(self.live(FakeSession(.phone)).showsPointer, "a phone has no pointer")
    }

    func testTheChoicesOfMoreReachTheOtherDevice() {
        let session = FakeSession(.computer)
        let live = live(session)
        XCTAssertEqual(live.screenId, 8, "the main screen, which is the second one")
        live.press(KeyAction(id: "task", label: "Task Manager", keys: "", codes: [29, 42, 1]))
        live.pick(.sharp)
        live.pickScreen(7)
        live.shareClipboard(false)
        live.hearSound(false)
        live.disconnect()
        XCTAssertEqual(session.pressed, [[29, 42, 1]])
        XCTAssertEqual(session.quality, .sharp)
        XCTAssertEqual(session.screenId, 7)
        XCTAssertEqual(session.sharesClipboard, false)
        XCTAssertEqual(session.hearsSound, false)
        XCTAssertFalse(live.hearsSound)
        XCTAssertTrue(session.isEnded)
    }

    func testTheClipboardIsReadOnlyWhileItIsShared() {
        let live = live(FakeSession(.computer))
        XCTAssertEqual(read(after: "at the start"), "at the start")
        live.shareClipboard(false)
        XCTAssertNil(read(after: "while it is off"))
        live.shareClipboard(true)
        XCTAssertNil(pasteboard.readText())
        XCTAssertEqual(read(after: "on again"), "on again")
        live.change(.watching)
        XCTAssertNil(read(after: "not allowed"))
    }

    func testTheVideoDoesNotKeepASessionThatIsOver() {
        let video = VideoRenderer()
        weak var over: FakeSession?
        do {
            let session = FakeSession(.computer)
            over = session
            XCTAssertTrue(live(session, video: video).canControl)
        }
        XCTAssertNil(over)
    }

    private func read(after text: String) -> String? {
        UIPasteboard.general.string = text
        return pasteboard.readText()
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
