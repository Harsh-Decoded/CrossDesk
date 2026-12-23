import UIKit
import XCTest
@testable import CrossDesk

final class PasteboardBridgeTests: XCTestCase {
    func testOnlyTextOfTheSessionIsShared() {
        UIPasteboard.general.string = "from before"
        let bridge = PasteboardBridge()
        bridge.startSession()
        XCTAssertNil(bridge.readText())
        UIPasteboard.general.string = "copied now"
        XCTAssertEqual(bridge.readText(), "copied now")
        XCTAssertEqual(bridge.readText(), "copied now")
        bridge.startSession()
        XCTAssertNil(bridge.readText())
    }

    func testTextOfTheOtherDeviceCanBePasted() {
        let bridge = PasteboardBridge()
        bridge.writeText(text: "from there")
        XCTAssertEqual(UIPasteboard.general.string, "from there")
    }
}
