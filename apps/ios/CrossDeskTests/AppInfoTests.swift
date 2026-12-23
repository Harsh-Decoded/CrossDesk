import XCTest

final class AppInfoTests: XCTestCase {
    /// The version is in project.yml. "1.0" is what XcodeGen writes if nobody tells it.
    func testTheAppHasTheVersionOfTheRelease() {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        XCTAssertNotEqual(version, "1.0")
    }
}
