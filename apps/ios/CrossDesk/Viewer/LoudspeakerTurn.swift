import AVFoundation

/// What iOS tells about the loudspeakers and the headphones.
enum LoudspeakerNews: Equatable {
    /// A call, an alarm or another app has the loudspeakers now.
    case taken
    /// They are ours again, but iOS ended what was playing.
    case back
    /// The headphones were pulled out, or are out of reach.
    case headphonesGone
    /// The sound comes out somewhere else now, for example because the person picked it.
    case moved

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
            let gone = AVAudioSession.RouteChangeReason.oldDeviceUnavailable
            let isGone = number(AVAudioSessionRouteChangeReasonKey) == gone.rawValue
            let before = notification.userInfo?[AVAudioSessionRouteChangePreviousRouteKey]
            // It can also be a microphone.
            let wasInHeadphones = (before as? AVAudioSessionRouteDescription)?.isInHeadphones ?? true
            self = isGone && wasInHeadphones ? .headphonesGone : .moved
        case AVAudioSession.mediaServicesWereResetNotification:
            self = .back
        default:
            return nil
        }
    }
}

extension AVAudioSessionRouteDescription {
    /// Or anywhere else but in the phone itself.
    var isInHeadphones: Bool {
        let own: [AVAudioSession.Port] = [.builtInSpeaker, .builtInReceiver]
        return outputs.contains { !own.contains($0.portType) }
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
    private var isInHeadphones = false
    /// Where it was when the last start began.
    private var wasInHeadphones = false

    var state: State {
        lock.withLock { current }
    }

    /// The sound is about to be started. What iOS tells from now on counts.
    func begin() {
        lock.withLock {
            current = .ours
            wasInHeadphones = isInHeadphones
        }
    }

    /// What does not play cannot be interrupted.
    func end() {
        lock.withLock { current = .back }
    }

    /// True if the sound has to go off: what one person heard in headphones must not come out of the loudspeaker.
    func hear(_ news: LoudspeakerNews, isInHeadphones isNow: Bool) -> Bool {
        lock.withLock {
            switch news {
            case .taken: current = .taken
            case .back: current = .back
            // During a call it is the call that moves.
            case .headphonesGone, .moved: if current == .ours { isInHeadphones = isNow }
            }
            return news == .headphonesGone && current == .ours && !isNow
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

    /// The sound has started. True if it has to go off, because the headphones went away while nothing played. It says
    /// so once: whoever then switches the sound on again wants to hear the loudspeaker.
    func hasLostHeadphones(isInHeadphones isNow: Bool) -> Bool {
        lock.withLock {
            guard current == .ours else { return false }
            isInHeadphones = isNow
            return wasInHeadphones && !isNow
        }
    }

    /// The person wants to hear the sound, wherever it comes out now.
    func forgetHeadphones() {
        lock.withLock { isInHeadphones = false }
    }
}
