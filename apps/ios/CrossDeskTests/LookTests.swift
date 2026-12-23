import SwiftUI
import XCTest
@testable import CrossDesk

final class LookTests: XCTestCase {
    func testEveryIconCanBeDrawn() {
        for name in IconName.allCases {
            XCTAssertFalse(pathSteps(data: name.path).isEmpty, "\(name)")
        }
    }

    func testADrawingFillsItsPlaceAndStaysInTheMiddle() {
        let steps: [LogoStep] = [.move(to: .init(x: 0, y: 0)), .line(to: .init(x: 20, y: 20))]
        let drawing = Drawing(steps: steps, grid: CGSize(width: 20, height: 20))
        let place = drawing.path(in: CGRect(x: 10, y: 0, width: 60, height: 40)).boundingRect
        XCTAssertEqual(place, CGRect(x: 20, y: 0, width: 40, height: 40))
    }

    func testTheBarsOfTheSystemCountForTheShapeOfTheWindow() {
        let bars = EdgeInsets(top: 47, leading: 0, bottom: 34, trailing: 0)
        XCTAssertEqual(
            WindowShape(inside: CGSize(width: 390, height: 763), system: bars),
            WindowShape(isSideways: false, systemBottom: 34)
        )
        let notch = EdgeInsets(top: 0, leading: 47, bottom: 21, trailing: 47)
        XCTAssertTrue(WindowShape(inside: CGSize(width: 750, height: 369), system: notch).isSideways)
    }

    func testTheBrandComesFromItsFolder() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        try Data("text".utf8).write(to: folder.appendingPathComponent("brand.json"))
        let brand = BrandFolder(folder: folder)
        XCTAssertEqual(brand.read(fileName: "brand.json"), Data("text".utf8))
        XCTAssertNil(brand.read(fileName: "logo.svg"))
        XCTAssertNil(BrandFolder(folder: nil).read(fileName: "brand.json"))
    }

    func testTheClockUsesTheTimeOfThePhone() throws {
        let clock = SystemClock(timeZone: try XCTUnwrap(TimeZone(secondsFromGMT: 2 * 3600)))
        let time = clock.local(unixTime: 1_766_440_800) // 2025-12-22 22:00 UTC
        XCTAssertEqual(time, LocalTime(year: 2025, month: 12, day: 23, hour: 0, minute: 0))
    }
}
