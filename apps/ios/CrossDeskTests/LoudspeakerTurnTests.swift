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
        XCTAssertEqual(change(.newDeviceAvailable), .moved)
        XCTAssertEqual(change(.override), .moved, "the person picked another output")
        XCTAssertNil(news(AVAudioSession.interruptionNotification), "news without its details")
    }

    /// The sound plays, in headphones or in the loudspeaker.
    private func playing(inHeadphones: Bool = false) -> LoudspeakerTurn {
        let turn = LoudspeakerTurn()
        turn.begin()
        XCTAssertFalse(turn.hasLostHeadphones(isInHeadphones: inHeadphones))
        return turn
    }

    /// Starts again. True if the sound has to go off.
    private func startAgain(_ turn: LoudspeakerTurn, inHeadphones: Bool) -> Bool {
        turn.begin()
        return turn.hasLostHeadphones(isInHeadphones: inHeadphones)
    }

    func testTheSoundPausesDuringACallAndStartsAgainAfterIt() {
        let turn = playing()
        XCTAssertEqual(turn.state, .ours)
        XCTAssertFalse(turn.hear(.taken, isInHeadphones: false))
        XCTAssertEqual(turn.state, .taken)
        XCTAssertFalse(turn.hear(.back, isInHeadphones: false))
        XCTAssertEqual(turn.state, .back)
        turn.begin()
        XCTAssertEqual(turn.state, .ours)
    }

    func testIOSDoesNotAlwaysSayThatACallIsOver() {
        let turn = playing()
        _ = turn.hear(.taken, isInHeadphones: false)
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: false))
        XCTAssertEqual(turn.state, .back)
    }

    /// A call is another app that plays, too.
    func testTheSoundComesBackAfterACall() {
        let turn = playing()
        _ = turn.hear(.taken, isInHeadphones: false)
        XCTAssertFalse(turn.isLost(isInCall: true, isOtherAppPlaying: true))
    }

    func testTheMusicOfThePersonGoesFirst() {
        let turn = playing()
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: true), "nobody took it")
        _ = turn.hear(.taken, isInHeadphones: false)
        XCTAssertTrue(turn.isLost(isInCall: false, isOtherAppPlaying: true))
    }

    func testWhatDoesNotPlayIsNotLost() {
        let turn = playing()
        _ = turn.hear(.taken, isInHeadphones: false)
        turn.end()
        XCTAssertFalse(turn.isLost(isInCall: false, isOtherAppPlaying: true))
    }

    func testWithoutHeadphonesTheSoundGoesOffOnce() {
        let turn = playing()
        XCTAssertFalse(turn.hear(.moved, isInHeadphones: true), "headphones were plugged in")
        XCTAssertFalse(turn.hear(.headphonesGone, isInHeadphones: true), "others are still there")
        XCTAssertTrue(turn.hear(.headphonesGone, isInHeadphones: false))
        XCTAssertFalse(startAgain(turn, inHeadphones: false), "the person switched it on again")
    }

    func testHeadphonesThatGoWhileNothingPlaysCountToo() {
        let turn = playing(inHeadphones: true)
        turn.end()
        XCTAssertTrue(startAgain(turn, inHeadphones: false))
        XCTAssertFalse(startAgain(turn, inHeadphones: false), "the person switched it on again")
    }

    func testWhoeverPicksTheLoudspeakerWantsToHearIt() {
        let turn = playing(inHeadphones: true)
        XCTAssertFalse(turn.hear(.moved, isInHeadphones: false))
        turn.end()
        XCTAssertFalse(startAgain(turn, inHeadphones: false))
    }

    func testWhoeverSwitchesTheSoundOnWantsToHearIt() {
        let turn = playing(inHeadphones: true)
        turn.end()
        turn.forgetHeadphones()
        XCTAssertFalse(startAgain(turn, inHeadphones: false))
    }

    /// iOS can tell where the sound goes before the start is over.
    func testNewsDuringTheStartDoesNotHideThatTheHeadphonesAreGone() {
        let turn = playing(inHeadphones: true)
        turn.end()
        turn.begin()
        XCTAssertFalse(turn.hear(.moved, isInHeadphones: false))
        XCTAssertTrue(turn.hasLostHeadphones(isInHeadphones: false))
    }

    /// The sound was heard in the loudspeaker before the call, so it may go on there.
    func testHeadphonesThatAreUsedOnlyForACallDoNotCount() {
        let turn = playing()
        _ = turn.hear(.taken, isInHeadphones: false)
        XCTAssertFalse(turn.hear(.moved, isInHeadphones: true))
        XCTAssertFalse(turn.hear(.headphonesGone, isInHeadphones: false))
        _ = turn.hear(.back, isInHeadphones: false)
        XCTAssertFalse(startAgain(turn, inHeadphones: false))
    }
}
