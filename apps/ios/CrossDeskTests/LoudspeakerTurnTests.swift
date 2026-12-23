import AVFoundation
import XCTest
@testable import CrossDesk

final class LoudspeakerTurnTests: XCTestCase {
    private func news(_ name: Notification.Name, _ key: String = "", _ value: UInt = 0) -> LoudspeakerNews? {
        LoudspeakerNews(Notification(name: name, userInfo: [key: value]))
    }

    private func interruption(_ type: AVAudioSession.InterruptionType) -> LoudspeakerNews? {
        news(AVAudioSession.interruptionNotification, AVAudioSessionInterruptionTypeKey, type.rawValue)
    }

    private func change(_ reason: AVAudioSession.RouteChangeReason) -> LoudspeakerNews? {
        news(AVAudioSession.routeChangeNotification, AVAudioSessionRouteChangeReasonKey, reason.rawValue)
    }

    func testTheNewsOfIOSIsUnderstood() {
        XCTAssertEqual(interruption(.began), .taken)
        XCTAssertEqual(interruption(.ended), .back)
        XCTAssertEqual(news(AVAudioSession.mediaServicesWereResetNotification), .back)
        XCTAssertEqual(change(.oldDeviceUnavailable), .headphonesGone)
        XCTAssertNil(change(.newDeviceAvailable), "headphones that are plugged in change nothing")
        XCTAssertNil(news(AVAudioSession.interruptionNotification), "news without its details")
    }

    func testTheSoundPausesDuringACallAndStartsAgainAfterIt() {
        let turn = LoudspeakerTurn()
        turn.begin()
        XCTAssertEqual(turn.state, .ours)
        turn.hear(.taken)
        XCTAssertEqual(turn.state, .taken)
        turn.hear(.back)
        XCTAssertEqual(turn.state, .back)
        turn.begin()
        XCTAssertEqual(turn.state, .ours)
    }

    /// The switch "Sound" goes off for it. Whoever turns it on again wants to hear the loudspeaker.
    func testWithoutHeadphonesItIsStillOurTurn() {
        let turn = LoudspeakerTurn()
        turn.begin()
        turn.hear(.headphonesGone)
        XCTAssertEqual(turn.state, .ours)
    }
}
