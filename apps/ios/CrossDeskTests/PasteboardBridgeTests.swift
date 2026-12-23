import UIKit
import XCTest
@testable import CrossDesk

@MainActor
final class PasteboardBridgeTests: XCTestCase {
    func testEachNewTextIsReadOnce() {
        UIPasteboard.general.string = "from before"
        let bridge = PasteboardBridge()
        bridge.share(true)
        XCTAssertNil(bridge.readText())
        UIPasteboard.general.string = "copied now"
        XCTAssertEqual(bridge.readText(), "copied now")
        XCTAssertNil(bridge.readText())
    }

    func testNothingIsReadBeforeASessionSharesIt() {
        let bridge = PasteboardBridge()
        UIPasteboard.general.string = "secret"
        XCTAssertNil(bridge.readText())
    }

    func testTextOfTheOtherDeviceCanBePasted() {
        let bridge = PasteboardBridge()
        bridge.writeText(text: "from there")
        XCTAssertEqual(UIPasteboard.general.string, "from there")
    }
}
