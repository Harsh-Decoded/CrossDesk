import Combine
import Foundation

/// A tool of a running session, in the order of the design.
enum SessionTool {
    case mode, keyboard, keys, zoom, more
}

/// A page of iOS over the session. Only one can be open: iOS drops a second one.
enum SystemPage: Identifiable, Hashable {
    /// The list of the files on this phone.
    case chooseFiles
    /// Where received files can go.
    case share(FileRow)

    var id: Self { self }
}

/// A session that shows the screen of the other device: what its tools are set to, and what they do.
@MainActor
final class LiveSession: ObservableObject {
    let remote: RemoteScreen
    /// "418 902": the other device shows the same one.
    let code: String
    let input: RemoteInputController
    let keys: SpecialKeys
    let video: VideoRenderer
    /// Never blocks: the core puts the event in a queue, so clicks stay in order.
    let send: (FfiInputEvent) -> Void
    /// What VoiceOver says about files: a start, an end or a problem, but not how far they are.
    let fileNews = PassthroughSubject<String, Never>()

    @Published private(set) var rights: Rights
    /// The size of the picture that arrives, once there is one.
    @Published private(set) var pictureSize: CGSize?
    /// The lines about files, the oldest first.
    @Published private(set) var files: [FileRow] = []
    @Published private(set) var quality = Quality.balanced
    @Published private(set) var screenId: UInt32?
    /// The phone plays what the other device plays.
    @Published private(set) var hearsSound = true
    /// Why nothing can be heard. `nil` while it can.
    @Published private(set) var noSound: String?
    @Published private(set) var sharesClipboard = true
    /// The mouse pointer of the other computer is seen. `nil` when that cannot be chosen there.
    @Published private(set) var showsPointer: Bool?
    /// The keyboard of the phone is open.
    @Published var isTyping = false
    @Published private(set) var showsKeys = false
    @Published private(set) var showsMore = false
    @Published var systemPage: SystemPage?

    private let core: CrossDeskCore
    private let session: RemoteSession
    private let sessionId: String
    private let pasteboard: PasteboardBridge
    private let folders: PhoneFolders
    private let speaker: Speaker

    init(
        core: CrossDeskCore, session: RemoteSession, rights: Rights?, video: VideoRenderer,
        pasteboard: PasteboardBridge, folders: PhoneFolders, speaker: Speaker
    ) {
        self.core = core
        self.session = session
        self.video = video
        self.pasteboard = pasteboard
        self.folders = folders
        self.speaker = speaker
        sessionId = session.id()
        remote = session.remote()
        code = session.code()
        self.rights = rights ?? remote.rights
        screenId = remote.firstScreen
        showsPointer = remote.showsPointer
        send = { event in _ = try? session.sendInput(event: event) }
        // On a phone the finger is a finger.
        input = RemoteInputController(mode: remote.isPhone ? .touch : .saved, send: send)
        keys = SpecialKeys(send: send)
        video.start(
            onSize: { [weak self] in self?.pictureSize = $0 },
            // The session keeps the video, so the video must not keep the session.
            onNeedKeyframe: { [weak session] in session?.requestKeyframe() }
        )
        // A picture that came before this was ready may be lost.
        renewPicture()
        followClipboard()
        // News of files can come before the page is there.
        core.filesOf(sessionId: sessionId).forEach(show)
    }

    var canControl: Bool { rights.control }

    /// Files of this phone can be pasted there: not on a phone, and not by somebody who only watches.
    var canPasteFiles: Bool { canControl && !remote.isPhone }

    var codeText: String { canControl ? "Code \(code)" : "Only watching, code \(code)" }

    /// A phone has neither a pointer nor keys such as Ctrl.
    var tools: [SessionTool] {
        if !canControl { return [.zoom, .more] }
        return remote.isPhone ? [.keyboard, .zoom, .more] : [.mode, .keyboard, .keys, .zoom, .more]
    }

    func change(_ rights: Rights) {
        self.rights = rights
        followClipboard()
        guard !rights.control else { return }
        isTyping = false
        if showsKeys { flipKeys() }
    }

    /// Asks for the whole picture. As long as nothing changes there, the other device sends none.
    func renewPicture() {
        session.requestKeyframe()
    }

    /// Nobody sees any more which keys are held, so they let go.
    func flipKeys() {
        showsKeys.toggle()
        keys.letGo()
    }

    func swapMode() {
        InputMode.saved = input.mode == .mouse ? .touch : .mouse
        input.setMode(.saved)
    }

    func openMore() {
        isTyping = false
        showsMore = true
    }

    func closeMore() {
        showsMore = false
    }

    func press(_ action: KeyAction) {
        try? session.pressKeys(codes: action.codes)
    }

    func pick(_ quality: Quality) {
        self.quality = quality
        session.setQuality(quality: quality)
    }

    func pickScreen(_ id: UInt32) {
        screenId = id
        session.selectScreen(id: id)
    }

    /// Off: the other device sends its sound no more.
    func hearSound(_ isOn: Bool) {
        hearsSound = isOn
        if isOn { speaker.forgetHeadphones() }
        session.setSound(on: isOn)
    }

    /// The other device says why it cannot be heard, or that it can.
    func changeNoSound(_ reason: String?) {
        noSound = reason
    }

    func shareClipboard(_ isShared: Bool) {
        sharesClipboard = isShared
        session.setClipboardSync(on: isShared)
        followClipboard()
    }

    /// Later sessions start like that, too.
    func showPointer(_ isShown: Bool) {
        showsPointer = isShown
        core.showPointer(session: session, shown: isShown)
    }

    private func followClipboard() {
        pasteboard.share(rights.clipboard && sharesClipboard)
    }

    /// The end comes as news, with how long the session was.
    func disconnect() {
        session.end()
    }

    /// The person wants to paste files of this phone.
    func chooseFiles() {
        closeMore()
        // If it is not possible, a line that comes by itself says why.
        if session.canOfferFiles() { systemPage = .chooseFiles }
    }

    /// The person chose files. iOS made a copy of each for this app.
    func offer(_ copies: [URL]) {
        // Reading what they are can take a while.
        DispatchQueue.global(qos: .userInitiated).async { [session, folder = folders.chosen] in
            session.offerFiles(files: copies.map { ChosenFile(copy: $0, folder: folder) })
        }
    }

    func pasteFiles() {
        session.pasteFiles()
    }

    /// Saves what was copied on the other device.
    func saveFiles() {
        DispatchQueue.global(qos: .userInitiated).async { [session, folders] in
            session.saveFiles(freeBytes: folders.freeBytes())
        }
    }

    /// A line about files that is new, or has changed.
    func show(_ file: FileRow) {
        guard file.sessionId == sessionId else { return }
        let index = files.firstIndex { $0.id == file.id }
        if let news = file.news(after: index.map { files[$0] }) { fileNews.send(news) }
        if file.over {
            files.removeAll { $0.id == file.id }
        } else if let index {
            files[index] = file
        } else {
            files.append(file)
        }
    }

    func stop(_ file: FileRow) {
        session.stopFile(fileId: file.id)
    }

    /// Takes a line away, and takes back the files that nobody has pasted yet.
    func close(_ file: FileRow) {
        files.removeAll { $0.id == file.id }
        core.closeFile(fileId: file.id)
    }
}

private extension FileRow {
    /// What VoiceOver says when this line takes the place of the old one. While files are on their
    /// way, their line changes all the time. That is no news.
    func news(after old: FileRow?) -> String? {
        let all = "\(name). \(note)"
        if over {
            // Of the lines that go away, only one that was busy has an end that nobody has heard of.
            guard let old, old.busy else { return nil }
            // How far the files were is not true any more.
            return note == old.note ? name : all
        }
        guard let old, old.busy == busy else { return all }
        // The person tried it again, and it is still not possible.
        if problem && old == self { return all }
        return !busy && (old.name, old.note) != (name, note) ? all : nil
    }
}
