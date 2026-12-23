import SwiftUI
import XCTest
@testable import CrossDesk

@MainActor
final class ScreenOnTests: XCTestCase {
    func testTheScreenStaysOnOnlyWhileAPictureCanBeSeen() {
        XCTAssertTrue(ScreenOn.isNeeded(hasPicture: true, phase: .active))
        XCTAssertTrue(ScreenOn.isNeeded(hasPicture: true, phase: .inactive))
        XCTAssertFalse(ScreenOn.isNeeded(hasPicture: true, phase: .background))
        XCTAssertFalse(ScreenOn.isNeeded(hasPicture: false, phase: .active))
    }
}
