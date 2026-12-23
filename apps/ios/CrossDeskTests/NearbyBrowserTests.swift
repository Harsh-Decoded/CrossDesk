import dnssd
import Network
import XCTest
@testable import CrossDesk

@MainActor
final class NearbyBrowserTests: XCTestCase {
    private let refused = NWBrowser.State.waiting(.dns(DNSServiceErrorType(kDNSServiceErr_PolicyDenied)))

    func testASearchTellsWhetherIOSAllowsIt() {
        XCTAssertEqual(NearbyBrowser.isRefused(refused, isInFront: true), true)
        XCTAssertEqual(NearbyBrowser.isRefused(.ready, isInFront: true), false)
    }

    func testWhileIOSAsksNothingIsRefusedYet() {
        XCTAssertNil(NearbyBrowser.isRefused(refused, isInFront: false))
    }

    func testAnotherProblemSaysNothingAboutThePermission() {
        let noNetwork = NWBrowser.State.waiting(.dns(DNSServiceErrorType(kDNSServiceErr_ServiceNotRunning)))
        for state in [noNetwork, .setup, .cancelled] {
            XCTAssertNil(NearbyBrowser.isRefused(state, isInFront: true))
        }
    }
}
