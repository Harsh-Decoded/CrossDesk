import XCTest
@testable import CrossDesk

final class DeviceSearchTests: XCTestCase {
    private let workshop = Device.sample("Workshop", id: "K7QM-2XAD-4FTR")
    private let laptop = Device.sample("Laptop", id: "9XW2-H4TC-B6RN")

    func testAnEmptyFieldShowsEveryDevice() {
        XCTAssertTrue(DeviceSearch(text: "  ").matches(workshop))
    }

    func testTypingLeavesTheDevicesThatFit() {
        let search = DeviceSearch(text: " WORK")
        XCTAssertTrue(search.matches(workshop))
        XCTAssertFalse(search.matches(laptop))
    }

    func testDevicesWithTheSameNameAreShownToChooseFrom() {
        var search = DeviceSearch(text: "Workshop")
        search.choose(from: [laptop.id])
        XCTAssertTrue(search.matches(laptop))
        XCTAssertFalse(search.matches(workshop))
    }

    func testTypingAgainForgetsTheProblemAndTheChoice() {
        var search = DeviceSearch(text: "Workshop")
        search.choose(from: [laptop.id])
        search.fail("Nothing found")
        search.text = "Worksho"
        XCTAssertNil(search.problem)
        XCTAssertTrue(search.matches(workshop))
    }
}
