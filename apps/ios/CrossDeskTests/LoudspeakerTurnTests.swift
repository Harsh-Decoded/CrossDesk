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

    func testIOSDoesNotAlwaysSayThatACallIsOver() {
        let turn = LoudspeakerTurn()
        turn.begin()
        turn.hear(.taken)
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: false))
        XCTAssertEqual(turn.state, .back)
    }

    /// A call is another app that plays, too.
    func testTheSoundComesBackAfterACall() {
        let turn = LoudspeakerTurn()
        turn.begin()
        turn.hear(.taken)
        XCTAssertFalse(turn.isLost(isInCall: true, isOtherAppPlaying: true))
    }

    func testTheMusicOfThePersonGoesFirst() {
        let turn = LoudspeakerTurn()
        turn.begin()
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: true), "nobody took it")
        turn.hear(.taken)
        XCTAssertTrue(turn.isLost(isInCall: false, isOtherAppPlaying: true))
    }

    func testHeadphonesThatGoWhileNothingPlaysCountToo() {
        let turn = LoudspeakerTurn()
        XCTAssertTrue(turn.mayGoOn(inHeadphones: false), "nothing was heard yet")
        turn.end(inHeadphones: true)
        XCTAssertTrue(turn.mayGoOn(inHeadphones: true))
        turn.end(inHeadphones: true)
        XCTAssertFalse(turn.mayGoOn(inHeadphones: false))
        XCTAssertTrue(turn.mayGoOn(inHeadphones: false), "the person switched it on again")
    }
}
