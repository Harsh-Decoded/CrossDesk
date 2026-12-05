import XCTest
@testable import CrossDesk

final class RemoteControlTests: XCTestCase {
    private var sent: [FfiInputEvent] = []

    private func controller(_ mode: InputMode) -> RemoteInputController {
        let controller = RemoteInputController(mode: mode) { [unowned self] in sent.append($0) }
        controller.layout(view: CGSize(width: 1000, height: 500), remote: CGSize(width: 1920, height: 1080))
        return controller
    }

    func testZoomKeepsTheFocusPointInPlace() {
        let size = CGSize(width: 1000, height: 500)
        let viewport = Viewport().resized(view: size, remote: size)
        let focus = CGPoint(x: 250, y: 250)
        let zoomed = viewport.zoomed(by: 2, around: focus)
        XCTAssertEqual(zoomed.zoom, 2, accuracy: 0.001)
        XCTAssertEqual(zoomed.toContent(focus).x, viewport.toContent(focus).x, accuracy: 0.001)
    }

    func testZoomStaysBetweenLimits() {
        let size = CGSize(width: 1000, height: 500)
        let viewport = Viewport().resized(view: size, remote: size)
        XCTAssertEqual(viewport.zoomed(by: 0.2, around: .zero).zoom, Viewport.minZoom, accuracy: 0.001)
        XCTAssertEqual(viewport.zoomed(by: 100, around: .zero).zoom, Viewport.maxZoom, accuracy: 0.001)
    }

    func testTouchModeTapClicksWhereTheFingerIs() {
        controller(.touch).tap(at: CGPoint(x: 500, y: 250))
        guard case .pointer(let x, let y) = sent.first else { return XCTFail("expected a pointer move") }
        XCTAssertEqual(x, 0.5, accuracy: 0.01)
        XCTAssertEqual(y, 0.5, accuracy: 0.01)
        XCTAssertEqual(sent.count, 3)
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

    func testScrollSendsOneStepPerFortyPoints() {
        controller(.mouse).scroll(by: -100)
        XCTAssertEqual(sent, [.wheel(dx: 0, dy: 1), .wheel(dx: 0, dy: 1)])
    }

    @MainActor
    func testStickyModifiersWrapTheNextKeyOnly() {
        let keys = SpecialKeys { [unowned self] in sent.append($0) }
        keys.toggle(.ctrl)
        keys.press(46)
        XCTAssertEqual(sent, [
            .key(evdev: 29, pressed: true), .key(evdev: 46, pressed: true),
            .key(evdev: 46, pressed: false), .key(evdev: 29, pressed: false)
        ])
        XCTAssertTrue(keys.held.isEmpty)
    }

    func testKeyTables() {
        XCTAssertEqual(KeyMap.evdev(forCharacter: "c"), 46)
        XCTAssertEqual(KeyMap.evdev(forCharacter: "1"), 2)
        XCTAssertEqual(KeyMap.extraKeys.first { $0.label == "F12" }?.evdev, 88)
        XCTAssertEqual(KeyMap.extraKeys.first { $0.label == "F1" }?.evdev, 59)
    }

    func testDeviceIdResolvesToAKnownAddress() {
        let nearby = [NearbyHost(id: "pc", name: "PC", address: "192.168.1.5:46464", deviceId: "K7QM-2XAD-4FTR")]
        XCTAssertEqual(DeviceTarget.resolve("k7qm 2xad 4ftr", nearby: nearby, saved: []), "192.168.1.5:46464")
        XCTAssertEqual(DeviceTarget.resolve("192.168.1.9", nearby: nearby, saved: []), "192.168.1.9")
    }

    func testPasswordDecidesHowToSignIn() {
        XCTAssertEqual(authMethod(forPassword: ""), .attended)
        XCTAssertEqual(authMethod(forPassword: "correct horse"), .password)
    }

    func testPhonesGetPhoneButtons() {
        XCTAssertTrue(KeyMap.isPhone("android"))
        XCTAssertFalse(KeyMap.isPhone("windows"))
        XCTAssertEqual(KeyMap.phoneBack.evdevs, [158])
    }
}
