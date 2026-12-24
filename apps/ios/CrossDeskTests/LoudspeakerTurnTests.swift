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
        XCTAssertEqual(change(.oldDeviceUnavailable), .headphonesChanged)
        XCTAssertEqual(change(.newDeviceAvailable), .headphonesChanged)
        XCTAssertNil(change(.categoryChange), "the sound still comes out in the same place")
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

    func testWhatDoesNotPlayIsNotLost() {
        let turn = LoudspeakerTurn()
        turn.begin()
        turn.hear(.taken)
        turn.end()
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: true))
    }

    func testWithoutHeadphonesTheSoundGoesOffOnce() {
        let turn = LoudspeakerTurn()
        turn.begin()
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: false), "it was never heard in headphones")
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: true), "headphones were plugged in")
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: true), "other headphones")
        XCTAssertTrue(turn.hasLostHeadphones(isInHeadphones: false))
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: false), "the person switched it on again")
    }

    func testHeadphonesThatGoWhileNothingPlaysCountToo() {
        let turn = LoudspeakerTurn()
        turn.begin()
        _ = turn.hasLostHeadphones(isInHeadphones: true)
        turn.end()
        turn.begin()
        XCTAssertTrue(turn.hasLostHeadphones(isInHeadphones: false))
    }

    func testWhoeverSwitchesTheSoundOnWantsToHearIt() {
        let turn = LoudspeakerTurn()
        turn.begin()
        _ = turn.hasLostHeadphones(isInHeadphones: true)
        turn.end()
        turn.forgetHeadphones()
        turn.begin()
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: false))
    }

    /// The sound was heard in the loudspeaker before the call, so it may go on there.
    func testHeadphonesThatAreUsedOnlyForACallDoNotCount() {
        let turn = LoudspeakerTurn()
        turn.begin()
        _ = turn.hasLostHeadphones(isInHeadphones: false)
        turn.hear(.taken)
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: true))
        turn.hear(.back)
        turn.begin()
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: false))
    }
}
