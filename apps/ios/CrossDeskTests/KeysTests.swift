import XCTest
@testable import CrossDesk

@MainActor
final class KeysTests: XCTestCase {
    private var sent: [FfiInputEvent] = []

    func testAHeldKeyIsPressedWithTheNextKeyOnly() {
        let keys = SpecialKeys { [unowned self] in sent.append($0) }
        keys.toggle(.ctrl)
        keys.toggle(.shift)
        keys.press(46)
        XCTAssertEqual(sent, [
            .key(evdev: 29, pressed: true), .key(evdev: 42, pressed: true), .key(evdev: 46, pressed: true),
            .key(evdev: 46, pressed: false), .key(evdev: 42, pressed: false), .key(evdev: 29, pressed: false)
        ])
        XCTAssertTrue(keys.held.isEmpty)
    }

    func testAHeldKeyCanLetGoAgain() {
        let keys = SpecialKeys { [unowned self] in sent.append($0) }
        keys.toggle(.win)
        XCTAssertEqual(keys.held, [.win])
        keys.toggle(.win)
        keys.press(1)
        XCTAssertEqual(sent, [.key(evdev: 1, pressed: true), .key(evdev: 1, pressed: false)])
    }

    func testCharactersMapToEvdev() {
        XCTAssertEqual(KeyMap.evdev(forCharacter: "c"), 46)
        XCTAssertEqual(KeyMap.evdev(forCharacter: "C"), 46)
        XCTAssertEqual(KeyMap.evdev(forCharacter: "1"), 2)
        XCTAssertEqual(KeyMap.evdev(forCharacter: "0"), 11)
        XCTAssertNil(KeyMap.evdev(forCharacter: "é"))
    }

    func testHidUsagesMapToEvdev() {
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0x04), 30) // A
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0x1E), 2) // 1
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0x27), 11) // 0
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0x3A), 59) // F1
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0x45), 88) // F12
        XCTAssertEqual(KeyMap.evdev(forHIDUsage: 0xE0), 29) // Left Ctrl
        XCTAssertNil(KeyMap.evdev(forHIDUsage: 0xFF))
    }
}
