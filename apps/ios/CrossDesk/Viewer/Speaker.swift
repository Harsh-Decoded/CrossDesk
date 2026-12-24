import AVFoundation
import CallKit

/// Plays the sound of the other device like a video app does: also while the phone is on silent, and other apps stop
/// playing. The core calls `start`, `play` and `stop` one after the other, on threads of its own.
final class Speaker: SoundOutput, @unchecked Sendable {
    /// The sound has to go off until the person switches it on again.
    @MainActor var onSilenced: () -> Void = {}

    private let turn = LoudspeakerTurn()
    private var waiting: WaitingSound?
    private var observers: [NSObjectProtocol] = []

    /// A new session. Where the one before was heard does not count any more.
    func forgetHeadphones() {
        turn.end(inHeadphones: false)
    }

    /// The app is in front again.
    func lookAgain() {
        guard turn.state == .taken else { return }
        let isOtherAppPlaying = AVAudioSession.sharedInstance().secondaryAudioShouldBeSilencedHint
        if turn.isLost(isInCall: Self.isInCall, isOtherAppPlaying: isOtherAppPlaying) { silence() }
    }

    func start() throws {
        observers = LoudspeakerNews.names.map { name in
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { [weak self] in
                if let news = LoudspeakerNews($0) { self?.hear(news) }
            }
        }
        try begin()
    }

    /// After a problem the core tries again a little later.
    private func begin() throws {
        // iOS itself may let a video play into a call.
        if Self.isInCall { throw PhoneError.Failed(reason: "Nothing is played during a call.") }
        waiting = nil
        turn.begin()
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback)
        try session.setActive(true)
        guard turn.mayGoOn(inHeadphones: Self.isInHeadphones) else {
            silence()
            throw PhoneError.Failed(reason: "The headphones are gone.")
        }
    }

    private static var isInCall: Bool {
        CXCallObserver().calls.contains { !$0.hasEnded }
    }

    /// Or anywhere else but in the phone itself.
    private static var isInHeadphones: Bool {
        let own: [AVAudioSession.Port] = [.builtInSpeaker, .builtInReceiver]
        return AVAudioSession.sharedInstance().currentRoute.outputs.contains { !own.contains($0.portType) }
    }

    func play(sound: Data) throws -> Bool {
        switch turn.state {
        case .taken: return false
        case .back: try begin()
        case .ours: break
        }
        let waiting = try self.waiting ?? WaitingSound(pieceSize: sound.count)
        self.waiting = waiting
        if try waiting.add(sound) { return true }
        // A call can come in just now. Otherwise iOS is stuck, and the core has to start again.
        if turn.state == .ours { throw PhoneError.Failed(reason: "iOS stopped playing the sound.") }
        return false
    }

    func stop() throws {
        for observer in observers { NotificationCenter.default.removeObserver(observer) }
        observers = []
        if waiting != nil { turn.end(inHeadphones: Self.isInHeadphones) }
        waiting = nil
        // The music that was interrupted can go on.
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func hear(_ news: LoudspeakerNews) {
        turn.hear(news)
        // What only one person heard must not come out of the loudspeaker.
        if news == .headphonesGone { silence() }
    }

    private func silence() {
        DispatchQueue.main.async { self.onSilenced() }
    }
}
