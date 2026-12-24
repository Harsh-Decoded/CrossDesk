import Foundation

/// A tool of a running session, in the order of the design.
enum SessionTool {
    case mode, keyboard, keys, zoom, more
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

    @Published private(set) var rights: Rights
    /// The size of the picture that arrives, once there is one.
    @Published private(set) var pictureSize: CGSize?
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

    private let core: CrossDeskCore
    private let session: RemoteSession
    private let pasteboard: PasteboardBridge
    private let speaker: Speaker

    init(
        core: CrossDeskCore, session: RemoteSession, rights: Rights?, video: VideoRenderer,
        pasteboard: PasteboardBridge, speaker: Speaker
    ) {
        self.core = core
        self.session = session
        self.video = video
        self.pasteboard = pasteboard
        self.speaker = speaker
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
    }

    var canControl: Bool { rights.control }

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

    /// A file that is on its way, or has just arrived.
    func show(_ file: FileRow) {
        if let index = files.firstIndex(where: { $0.id == file.id }) {
            files[index] = file
        } else {
            files.append(file)
        }
    }

    func stop(_ file: FileRow) {
        session.stopFile(fileId: file.id)
    }

    func close(_ file: FileRow) {
        files.removeAll { $0.id == file.id }
        core.closeFile(fileId: file.id)
    }
}
