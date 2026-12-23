import AVFoundation

/// What iOS tells about the loudspeakers and the headphones.
enum LoudspeakerNews: Equatable {
    /// A call, an alarm or another app has the loudspeakers now.
    case taken
    /// They are ours again, but iOS ended what was playing.
    case back
    /// The headphones were pulled out, or are out of reach.
    case headphonesGone

    static let names = [
        AVAudioSession.interruptionNotification, AVAudioSession.routeChangeNotification,
        AVAudioSession.mediaServicesWereResetNotification
    ]

    /// Nothing for news that changes nothing here, such as headphones that were plugged in.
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
            guard number(AVAudioSessionRouteChangeReasonKey) == gone.rawValue else { return nil }
            self = .headphonesGone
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

    var state: State {
        lock.withLock { current }
    }

    /// The sound is about to be started. What iOS tells from now on counts.
    func begin() {
        lock.withLock { current = .ours }
    }

    func hear(_ news: LoudspeakerNews) {
        lock.withLock {
            switch news {
            case .taken: current = .taken
            case .back: current = .back
            // The sound goes on in the loudspeaker, unless someone switches it off.
            case .headphonesGone: break
            }
        }
    }
}
