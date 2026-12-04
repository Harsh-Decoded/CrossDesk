import XCTest
@testable import CrossDesk

final class ViewerLogicTests: XCTestCase {
    func testSplitsThreeAndFourByteStartCodes() {
        let stream = Data([0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 4, 5])
        let units = AnnexB.split(stream)
        XCTAssertEqual(units, [Data([0x67, 1, 2]), Data([0x68, 3]), Data([0x65, 4, 5])])
        XCTAssertEqual(units.map(AnnexB.nalType), [7, 8, 5])
    }

    func testLengthPrefixUsesFourBigEndianBytes() {
        let output = AnnexB.lengthPrefixed([Data([0x65, 1, 2])])
        XCTAssertEqual(output, Data([0, 0, 0, 3, 0x65, 1, 2]))
    }

    func testFitKeepsAspectRatioAndCenters() {
        let picture = RemoteGeometry.fit(
            view: CGSize(width: 200, height: 200), picture: CGSize(width: 1920, height: 1080)
        )
        XCTAssertEqual(picture.width, 200, accuracy: 0.01)
        XCTAssertEqual(picture.height, 112.5, accuracy: 0.01)
        XCTAssertEqual(picture.minY, 43.75, accuracy: 0.01)
    }

    func testTouchesOutsideThePictureAreClamped() {
        let picture = CGRect(x: 0, y: 50, width: 100, height: 100)
        let point = RemoteGeometry.toRemote(CGPoint(x: 50, y: 10), in: picture)
        XCTAssertEqual(point.x, 0.5, accuracy: 0.001)
        XCTAssertEqual(point.y, 0, accuracy: 0.001)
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
