import XCTest
@testable import CrossDesk

@MainActor
final class TypingTests: XCTestCase {
    private let session = FakeSession(.computer)

    private func open() -> (LiveSession, RemoteScreenView) {
        let live = LiveSession(
            core: FakeCore(), session: session, rights: nil, video: VideoRenderer(),
            pasteboard: PasteboardBridge(), folders: .sample(), speaker: Speaker()
        )
        return (live, RemoteScreenView(live: live))
    }

    func testTypedTextIsSentAsText() {
        let (_, view) = open()
        view.insertText("é1")
        XCTAssertEqual(session.input, [.text(text: "é"), .text(text: "1")])
    }

    func testEnterAndDeleteAreKeys() {
        let (_, view) = open()
        view.insertText("\n")
        view.deleteBackward()
        XCTAssertEqual(session.input, [
            .key(evdev: 28, pressed: true), .key(evdev: 28, pressed: false),
            .key(evdev: 14, pressed: true), .key(evdev: 14, pressed: false)
        ])
    }

    func testALetterAfterCtrlIsAShortcut() {
        let (live, view) = open()
        live.keys.toggle(.ctrl)
        view.insertText("c")
        XCTAssertEqual(session.input, [
            .key(evdev: 29, pressed: true), .key(evdev: 46, pressed: true),
            .key(evdev: 46, pressed: false), .key(evdev: 29, pressed: false)
        ])
    }

    func testOnlyWhoControlsCanType() {
        let (_, view) = open()
        XCTAssertFalse(view.canBecomeFirstResponder)
        view.canControl = true
        XCTAssertTrue(view.canBecomeFirstResponder)
    }

    func testADragEndsWhenControlIsTakenAway() {
        let (live, view) = open()
        view.canControl = true
        live.input.longPress(at: .zero)
        live.input.drag(to: .zero, by: .zero)
        view.canControl = false
        XCTAssertEqual(session.input.last, .button(button: .left, pressed: false))
    }
}
