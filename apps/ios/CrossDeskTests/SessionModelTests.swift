import XCTest
@testable import CrossDesk

@MainActor
final class SessionModelTests: XCTestCase {
    private let core = FakeCore()

    private func model() -> SessionModel {
        let target = SessionTarget(id: "192.168.1.24", name: "192.168.1.24", platform: "unknown")
        return SessionModel(
            core: core, target: target, pasteboard: PasteboardBridge(), folders: .sample(), speaker: Speaker()
        )
    }

    func testTheNoteFollowsTheTryUntilThereIsAnAnswer() async {
        let answer = DispatchSemaphore(value: 0)
        core.onConnect = { _, screen in
            screen.onNews(news: .waiting(.sample(.waiting)))
            answer.wait()
            return .refused(note: .sample(.declined))
        }
        let model = model()
        XCTAssertEqual(model.note?.kind, .connecting)
        model.connect()
        await wait(until: { model.note?.kind == .waiting })
        answer.signal()
        await wait(until: { model.note?.kind == .declined })
    }

    /// So that the message after it can forget the device, also if an address was typed.
    func testASessionShowsWhichDeviceItReached() async {
        core.onConnect = { _, _ in .started(session: FakeSession(.computer)) }
        let model = model()
        model.connect()
        await wait(until: { model.live != nil })
        XCTAssertEqual(model.target, SessionTarget(id: "K7QM-2XAD-4FTR", name: "Workshop", platform: "windows"))
    }

    func testRightsThatComeBeforeTheAnswerCount() async {
        core.onConnect = { _, screen in
            screen.onNews(news: .rights(.watching))
            return .started(session: FakeSession(.computer))
        }
        let model = model()
        model.connect()
        await wait(until: { model.live != nil })
        XCTAssertEqual(model.live?.rights, .watching)
    }

    func testRightsCanChangeDuringTheSession() async {
        let screens = Heard()
        core.onConnect = { _, screen in
            screens.last = screen
            return .started(session: FakeSession(.computer))
        }
        let model = model()
        model.connect()
        await wait(until: { model.live != nil })
        screens.last?.onNews(news: .rights(.watching))
        await wait(until: { model.live?.canControl == false })
    }

    func testWhyThereIsNoSoundCanComeBeforeTheAnswer() async {
        let screens = Heard()
        core.onConnect = { _, screen in
            screens.last = screen
            screen.onNews(news: .noSound("Workshop has no sound output"))
            return .started(session: FakeSession(.computer))
        }
        let model = model()
        model.connect()
        await wait(until: { model.live != nil })
        XCTAssertEqual(model.live?.noSound, "Workshop has no sound output")
        screens.last?.onNews(news: .noSound(nil))
        await wait(until: { model.live?.noSound == nil })
    }

    func testAnEndThatComesBeforeTheAnswerStays() async {
        core.onConnect = { _, screen in
            screen.onNews(news: .ended(.sample(.endedThere)))
            return .started(session: FakeSession(.computer))
        }
        let model = model()
        model.connect()
        await wait(until: { model.note?.kind == .endedThere })
        await letAnswersArrive()
        XCTAssertNil(model.live)
    }

    func testThePasswordStartsANewTry() async {
        core.onConnect = { password, _ in
            password == nil ? .refused(note: .sample(.needsPassword)) : .refused(note: .sample(.wrongPassword))
        }
        let model = model()
        model.connect()
        await wait(until: { model.note?.kind == .needsPassword })
        model.connect(password: "secret")
        XCTAssertEqual(model.note?.kind, .connecting)
        await wait(until: { model.note?.kind == .wrongPassword })
    }

    func testTheAnswerOfAnEarlierTryDoesNotCount() async {
        let first = DispatchSemaphore(value: 0)
        core.onConnect = { password, _ in
            guard password == nil else { return .refused(note: .sample(.wrongPassword)) }
            first.wait()
            return .started(session: FakeSession(.computer))
        }
        let model = model()
        model.connect()
        model.connect(password: "secret")
        await wait(until: { model.note?.kind == .wrongPassword })
        first.signal()
        await letAnswersArrive()
        XCTAssertNil(model.live)
    }

    func testNothingChangesAfterClosing() async {
        core.onConnect = { _, _ in .refused(note: .sample(.declined)) }
        let model = model()
        model.connect()
        model.close()
        await letAnswersArrive()
        XCTAssertEqual(core.disconnects, 1)
        XCTAssertEqual(model.note?.kind, .connecting)
    }

    /// The core looks at the clipboard as soon as the session runs, before the page knows about it.
    /// Whoever copied the password while waiting would be asked by iOS, and for nothing.
    func testTextCopiedWhileConnectingIsNotRead() async {
        let pasteboard = PasteboardBridge()
        let heard = Heard()
        core.onConnect = { _, _ in
            pasteboard.writeText(text: "copied while waiting")
            heard.clipboard = pasteboard.readText()
            return .started(session: FakeSession(.computer))
        }
        let target = SessionTarget(id: "192.168.1.24", name: "192.168.1.24", platform: "unknown")
        let model = SessionModel(
            core: core, target: target, pasteboard: pasteboard, folders: .sample(), speaker: Speaker()
        )
        model.connect()
        await wait(until: { model.live != nil })
        XCTAssertNil(heard.clipboard)
        XCTAssertNil(pasteboard.readText())
    }

    func testAnErrorOfTheCoreIsShown() async {
        core.onConnect = { _, _ in throw FfiError.Failed(message: "The network is not there.") }
        let model = model()
        model.connect()
        await wait(until: { model.note?.kind == .failed })
        XCTAssertEqual(model.note?.text, "The network is not there.")
    }

    /// Long enough for an answer that must change nothing.
    private func letAnswersArrive() async {
        try? await Task.sleep(nanoseconds: 100_000_000)
    }
}

private final class Heard: @unchecked Sendable {
    var last: SessionScreen?
    var clipboard: String?
}

extension SessionModel {
    var note: Note? {
        if case .note(let note) = stage { return note }
        return nil
    }

    var live: LiveSession? {
        if case .live(let live) = stage { return live }
        return nil
    }
}
