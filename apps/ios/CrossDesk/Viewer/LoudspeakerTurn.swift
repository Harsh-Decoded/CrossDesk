import AVFoundation

/// What iOS tells about the loudspeakers and the headphones.
enum LoudspeakerNews: Equatable {
    /// A call, an alarm or another app has the loudspeakers now.
    case taken
    /// They are ours again, but iOS ended what was playing.
    case back
    /// Headphones were plugged in or pulled out.
    case headphonesChanged

    static let names = [
        AVAudioSession.interruptionNotification, AVAudioSession.routeChangeNotification,
        AVAudioSession.mediaServicesWereResetNotification
    ]

    /// Nothing for news that changes nothing here.
    init?(_ notification: Notification) {
        func number(_ key: String) -> UInt? { notification.userInfo?[key] as? UInt }

        switch notification.name {
        case AVAudioSession.interruptionNotification:
            switch number(AVAudioSessionInterruptionTypeKey).flatMap(AVAudioSession.InterruptionType.init(rawValue:)) {
            case .began: self = .taken
            case .ended: self = .back
            default: return nil
            }
        case AVAudioSession.routeChangeNotification:
            let reason = number(AVAudioSessionRouteChangeReasonKey)
            switch reason.flatMap(AVAudioSession.RouteChangeReason.init(rawValue:)) {
            case .newDeviceAvailable, .oldDeviceUnavailable: self = .headphonesChanged
            default: return nil
            }
        case AVAudioSession.mediaServicesWereResetNotification:
            self = .back
        default:
            return nil
        }
    }
}

/// Whose turn it is to play. The news comes on any thread.
final class LoudspeakerTurn: @unchecked Sendable {
    enum State {
        case ours, taken
        /// Ours, but the sound has to be started again.
        case back
    }

    private let lock = NSLock()
    private var current = State.back
    private var wasInHeadphones = false

    var state: State {
        lock.withLock { current }
    }

    /// The sound is about to be started. What iOS tells from now on counts.
    func begin() {
        lock.withLock { current = .ours }
    }

    /// What does not play cannot be interrupted.
    func end() {
        lock.withLock { current = .back }
    }

    func hear(_ news: LoudspeakerNews) {
        lock.withLock {
            switch news {
            case .taken: current = .taken
            case .back: current = .back
            case .headphonesChanged: break
            }
        }
    }

    /// The app is in front again. iOS does not always say that something short, such as a call, is over. True if
    /// another app took over for good, for example because the person started their own music.
    func isLost(isInCall: Bool, isOtherAppPlaying: Bool) -> Bool {
        lock.withLock {
            guard current == .taken else { return false }
            if isOtherAppPlaying && !isInCall { return true }
            current = .back
            return false
        }
    }

    /// Asked when the sound starts, and when headphones come or go. True if the sound has to go off: what one person
    /// heard in headphones must not come out of the loudspeaker. It says so once: whoever then switches the sound on
    /// again wants to hear the loudspeaker.
    func hasLostHeadphones(isInHeadphones: Bool) -> Bool {
        lock.withLock {
            // During a call it is the call that is heard there.
            guard current == .ours else { return false }
            defer { wasInHeadphones = isInHeadphones }
            return wasInHeadphones && !isInHeadphones
        }
    }

    /// The person wants to hear the sound, wherever it comes out now.
    func forgetHeadphones() {
        lock.withLock { wasInHeadphones = false }
    }
}
