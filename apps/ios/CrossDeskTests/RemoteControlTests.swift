import XCTest
@testable import CrossDesk

@MainActor
final class RemoteControlTests: XCTestCase {
    private var sent: [FfiInputEvent] = []

    /// A picture of 16 to 9 in a view that is wider, so it is 889 wide with black at both sides.
    private func controller(_ mode: InputMode) -> RemoteInputController {
        let controller = RemoteInputController(mode: mode) { [unowned self] in sent.append($0) }
        controller.layout(view: CGSize(width: 1000, height: 500), remote: CGSize(width: 1920, height: 1080))
        return controller
    }

    func testTouchModeTapClicksWhereTheFingerIs() {
        controller(.touch).tap(at: CGPoint(x: 500, y: 250))
        guard case .pointer(let x, let y) = sent.first else { return XCTFail("expected a pointer move") }
        XCTAssertEqual(x, 0.5, accuracy: 0.01)
        XCTAssertEqual(y, 0.5, accuracy: 0.01)
        XCTAssertEqual(sent.count, 3)
    }

    func testTouchModeDragHoldsTheLeftButton() {
        let touch = controller(.touch)
        touch.dragStart(at: CGPoint(x: 500, y: 250))
        touch.drag(to: CGPoint(x: 600, y: 250), by: CGPoint(x: 100, y: 0))
        touch.dragEnd()
        XCTAssertEqual(sent.first { $0.isButton }, .button(button: .left, pressed: true))
        XCTAssertEqual(sent.last, .button(button: .left, pressed: false))
        XCTAssertEqual(sent.filter(\.isButton).count, 2)
    }

    func testMouseModeDragMovesTheCursorRelatively() {
        let mouse = controller(.mouse)
        mouse.drag(to: .zero, by: CGPoint(x: mouse.viewport.picture.width / 4, y: 0))
        XCTAssertEqual(mouse.cursor.x, 0.75, accuracy: 0.01)
        XCTAssertEqual(mouse.cursor.y, 0.5, accuracy: 0.01)
    }

    func testLongPressWithoutMovingIsARightClick() {
        let mouse = controller(.mouse)
        mouse.longPress(at: .zero)
        mouse.dragEnd()
        XCTAssertEqual(sent, [.button(button: .right, pressed: true), .button(button: .right, pressed: false)])
    }

    func testLongPressAndMoveDragsInMouseMode() {
        let mouse = controller(.mouse)
        mouse.longPress(at: .zero)
        mouse.drag(to: .zero, by: CGPoint(x: 10, y: 0))
        mouse.dragEnd()
        XCTAssertEqual(sent.first, .button(button: .left, pressed: true))
        XCTAssertEqual(sent.last, .button(button: .left, pressed: false))
    }

    func testScrollSendsOneStepPerFortyPoints() {
        controller(.mouse).scroll(by: -100)
        XCTAssertEqual(sent, [.wheel(dx: 0, dy: 1), .wheel(dx: 0, dy: 1)])
    }

    func testTheZoomButtonShowsAPartAndTheWholeAgain() {
        let mouse = controller(.mouse)
        XCTAssertFalse(mouse.isZoomed)
        mouse.zoomIn()
        XCTAssertTrue(mouse.isZoomed)
        XCTAssertEqual(mouse.viewport.zoom, 2, accuracy: 0.001)
        XCTAssertEqual(mouse.viewport.remoteToView(mouse.cursor).x, 500, accuracy: 0.001)
        mouse.fit()
        XCTAssertFalse(mouse.isZoomed)
        XCTAssertEqual(mouse.viewport.offset, .zero)
    }

    func testZoomingInFillsATallPhone() {
        let mouse = controller(.mouse)
        mouse.layout(view: CGSize(width: 390, height: 700), remote: CGSize(width: 1920, height: 1080))
        mouse.zoomIn()
        XCTAssertGreaterThanOrEqual(mouse.viewport.shownPicture.height, 699.9)
    }

    func testWhoWatchesCanMoveTheZoomedPicture() {
        let touch = controller(.touch)
        touch.zoomIn()
        let before = touch.viewport.offset.x
        touch.pan(by: CGPoint(x: -50, y: 0))
        XCTAssertEqual(touch.viewport.offset.x, before - 50, accuracy: 0.001)
        XCTAssertTrue(sent.isEmpty)
    }
}

private extension FfiInputEvent {
    var isButton: Bool {
        if case .button = self { return true }
        return false
    }
}
