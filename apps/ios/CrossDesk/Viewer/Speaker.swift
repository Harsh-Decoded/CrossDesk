import AVFoundation

/// Plays the sound of the other device like a video app does: also while the phone is on silent, and other apps stop
/// playing. The core calls `start`, `play` and `stop` one after the other, on threads of its own.
final class Speaker: SoundOutput, @unchecked Sendable {
    /// The headphones are gone. What only one person heard must not come out of the loudspeaker.
    @MainActor var onHeadphonesGone: () -> Void = {}

    private let turn = LoudspeakerTurn()
    private var waiting: WaitingSound?
    private var observers: [NSObjectProtocol] = []

    func start() throws {
        observers = LoudspeakerNews.names.map { name in
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: nil) { [weak self] in
                if let news = LoudspeakerNews($0) { self?.hear(news) }
            }
        }
        try begin()
    }

    /// Fails during a call. The core tries again a little later.
    private func begin() throws {
        waiting = nil
        turn.begin()
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.playback)
        try session.setActive(true)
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
        waiting = nil
        // The music that was interrupted can go on.
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func hear(_ news: LoudspeakerNews) {
        turn.hear(news)
        guard news == .headphonesGone else { return }
        DispatchQueue.main.async { self.onHeadphonesGone() }
    }
}
