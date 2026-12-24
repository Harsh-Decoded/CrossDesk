import Foundation

/// The device that is connected to: `id` is its ID, or its address as long as that is all we know.
struct SessionTarget: Equatable {
    let id: String
    let name: String
    let platform: String
}

/// One connection from the first try to its end: a message, or the screen of the other device.
@MainActor
final class SessionModel: ObservableObject {
    enum Stage {
        case note(Note)
        case live(LiveSession)
    }

    @Published private(set) var stage: Stage
    @Published private(set) var target: SessionTarget

    private let core: CrossDeskCore
    private let pasteboard: PasteboardBridge
    private let folders: PhoneFolders
    private let speaker: Speaker
    /// News and answers of an earlier try do not count any more.
    private var attempt = 0
    /// News can come before the answer that the session has started.
    private var earlyRights: Rights?
    private var noSound: String?
    private var hasEnded = false

    init(
        core: CrossDeskCore, target: SessionTarget, pasteboard: PasteboardBridge, folders: PhoneFolders,
        speaker: Speaker
    ) {
        self.core = core
        self.pasteboard = pasteboard
        self.folders = folders
        self.speaker = speaker
        self.target = target
        stage = .note(core.connectingNote(target: target.id))
    }

    /// Without a password, the person at the other device is asked.
    func connect(password: String? = nil) {
        attempt += 1
        let mine = attempt
        earlyRights = nil
        noSound = nil
        hasEnded = false
        // What was copied since the last session is not shared. It may be the password.
        pasteboard.share(false)
        speaker.forgetHeadphones()
        stage = .note(core.connectingNote(target: target.id))

        let video = VideoRenderer()
        let screen = SessionEvents(video: video) { [weak self] news in
            guard let self, self.attempt == mine else { return }
            self.hear(news)
        }
        let (core, id) = (core, target.id)
        DispatchQueue.global(qos: .userInitiated).async {
            let answer = Result { try core.connect(target: id, password: password, screen: screen) }
            DispatchQueue.main.async { [weak self] in
                guard let self, self.attempt == mine, !self.hasEnded else { return }
                self.finish(answer, video)
            }
        }
    }

    /// Stops trying, or ends the session. The other device closes its question.
    func close() {
        attempt += 1
        core.disconnect()
    }

    func show(_ file: FileRow) {
        if case .live(let live) = stage { live.show(file) }
    }

    func renewPicture() {
        if case .live(let live) = stage { live.renewPicture() }
    }

    func silence() {
        if case .live(let live) = stage { live.hearSound(false) }
    }

    private func finish(_ answer: Result<Connection, Error>, _ video: VideoRenderer) {
        switch answer {
        case .success(.started(let session)):
            let live = LiveSession(
                core: core, session: session, rights: earlyRights, video: video, pasteboard: pasteboard,
                folders: folders, speaker: speaker
            )
            live.changeNoSound(noSound)
            let remote = live.remote
            target = SessionTarget(id: remote.deviceId, name: remote.name, platform: remote.platform)
            stage = .live(live)
        case .success(.refused(let note)):
            stage = .note(note)
        case .success(.cancelled):
            break
        case .failure(let error):
            stage = .note(Self.brokenNote(error))
        }
    }

    private func hear(_ news: SessionNews) {
        switch news {
        case .waiting(let note):
            stage = .note(note)
        case .ended(let note):
            hasEnded = true
            stage = .note(note)
        case .rights(let rights):
            earlyRights = rights
            if case .live(let live) = stage { live.change(rights) }
        case .noSound(let reason):
            noSound = reason
            if case .live(let live) = stage { live.changeNoSound(reason) }
        case .clipboardReceived:
            break
        }
    }

    /// Shown when the core could not even try.
    private static func brokenNote(_ error: Error) -> Note {
        Note(
            kind: .failed, title: "The connection failed", text: problemText(error), busy: false, code: nil,
            codeHint: "", password: nil, again: nil, close: "Close", canForget: false, isThere: false
        )
    }
}

/// Hears a session on the threads of the core. Pictures go straight to the video, news to the page.
private final class SessionEvents: SessionScreen, @unchecked Sendable {
    private let video: VideoRenderer
    private let onNews: @MainActor (SessionNews) -> Void

    init(video: VideoRenderer, onNews: @escaping @MainActor (SessionNews) -> Void) {
        self.video = video
        self.onNews = onNews
    }

    func onFrame(frame: FfiFrame) {
        video.render(frame)
    }

    func onNews(news: SessionNews) {
        DispatchQueue.main.async { self.onNews(news) }
    }
}
