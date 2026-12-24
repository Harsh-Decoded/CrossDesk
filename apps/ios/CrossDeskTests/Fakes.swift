import XCTest
@testable import CrossDesk

/// A core that answers what the test tells it, and remembers what the app asked for.
final class FakeCore: CrossDeskCore, @unchecked Sendable {
    var devices = DeviceList(
        near: [], saved: [], trusted: [], trustedSummary: "Nobody", noneTrusted: "Nobody can connect"
    )
    var onFind: (String) throws -> Found = { _ in .several(ids: []) }
    /// Runs on the thread that connects: the password, and the screen that hears the session.
    var onConnect: (String?, SessionScreen) throws -> Connection = { _, _ in .cancelled }
    var refusesTheme = false
    /// The lines about files that are there already.
    var files: [FileRow] = []
    private(set) var forgotten: [String] = []
    private(set) var closedFiles: [String] = []
    private(set) var pointers: [Bool] = []
    private(set) var visible: [Bool] = []
    private(set) var disconnects = 0
    private(set) var theme = Theme.system

    init() {
        super.init(noHandle: NoHandle())
    }

    required init(unsafeFromHandle handle: UInt64) {
        super.init(unsafeFromHandle: handle)
    }

    override func overview(addresses: [String]) -> Overview {
        let nobody = Rights(hear: false, control: false, clipboard: false, files: false)
        return Overview(
            here: ThisDevice(id: "AAAA-BBBB-CCCC", name: "iPhone", platform: "ios", about: "", addresses: []),
            access: AccessState(
                choice: .nobody, passwordSet: false, passwordText: "", passwordRights: nobody,
                signInAccess: false, problem: nil
            ),
            ask: nil, people: People(persons: [], title: "", summary: ""), devices: devices, files: [],
            activity: ActivityLog(rows: [], recent: [], days: [], caption: "", total: ""),
            settings: SettingsState(
                shareClipboard: true, shareFiles: true, shareSound: false, downloadFolder: "", port: 0, theme: theme,
                startAtSignIn: false
            )
        )
    }

    override func find(text: String) throws -> Found {
        try onFind(text)
    }

    override func connectingNote(target: String) -> Note {
        .sample(.connecting, title: "Connecting to \(target)")
    }

    override func connect(target: String, password: String?, screen: SessionScreen) throws -> Connection {
        try onConnect(password, screen)
    }

    override func disconnect() {
        disconnects += 1
    }

    override func forget(deviceId: String) throws {
        forgotten.append(deviceId)
        devices.saved.removeAll { $0.id == deviceId }
    }

    override func useTheme(theme: Theme) throws {
        if refusesTheme { throw FfiError.Failed(message: "The settings could not be saved.") }
        self.theme = theme
    }

    override func showPointer(session: RemoteSession, shown: Bool) {
        pointers.append(shown)
    }

    override func setVisible(visible: Bool) {
        self.visible.append(visible)
    }

    override func filesOf(sessionId: String) -> [FileRow] {
        files.filter { $0.sessionId == sessionId }
    }

    override func closeFile(fileId: String) {
        closedFiles.append(fileId)
    }
}

/// A session with a device that is not there.
final class FakeSession: RemoteSession, @unchecked Sendable {
    let screen: RemoteScreen
    private(set) var input: [FfiInputEvent] = []
    private(set) var pressed: [[UInt16]] = []
    private(set) var quality: Quality?
    private(set) var screenId: UInt32?
    private(set) var hearsSound: Bool?
    private(set) var sharesClipboard: Bool?
    var canOffer = true
    private(set) var stoppedFiles: [String] = []
    private(set) var offered: [ChosenFile] = []
    private(set) var pastes = 0
    /// The free room that the core heard of, once for every tap on "Save".
    private(set) var saves: [UInt64?] = []
    private(set) var isEnded = false
    private(set) var keyframes = 0

    init(_ screen: RemoteScreen) {
        self.screen = screen
        super.init(noHandle: NoHandle())
    }

    required init(unsafeFromHandle handle: UInt64) {
        screen = .computer
        super.init(unsafeFromHandle: handle)
    }

    override func id() -> String { "1" }
    override func remote() -> RemoteScreen { screen }
    override func code() -> String { "418 902" }
    override func requestKeyframe() { keyframes += 1 }
    override func end() { isEnded = true }
    override func pressKeys(codes: [UInt16]) throws { pressed.append(codes) }
    override func setQuality(quality: Quality) { self.quality = quality }
    override func selectScreen(id: UInt32) { screenId = id }
    override func setSound(on isHeard: Bool) { hearsSound = isHeard }
    override func setClipboardSync(on isShared: Bool) { sharesClipboard = isShared }
    override func stopFile(fileId: String) { stoppedFiles.append(fileId) }
    override func canOfferFiles() -> Bool { canOffer }
    override func offerFiles(files: [ChosenFile]) { offered += files }
    override func pasteFiles() { pastes += 1 }
    override func saveFiles(freeBytes: UInt64?) { saves.append(freeBytes) }

    override func sendInput(event: FfiInputEvent) throws -> Bool {
        input.append(event)
        return true
    }
}

extension XCTestCase {
    /// Answers of the core come from another thread, so a test has to wait for them.
    @MainActor
    func wait(
        until isTrue: @MainActor () -> Bool, file: StaticString = #filePath, line: UInt = #line
    ) async {
        var triesLeft = 400
        while !isTrue(), triesLeft > 0 {
            triesLeft -= 1
            try? await Task.sleep(nanoseconds: 5_000_000)
        }
        XCTAssertTrue(isTrue(), "waited two seconds", file: file, line: line)
    }
}
