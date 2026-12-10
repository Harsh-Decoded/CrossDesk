import Foundation
import UIKit

enum ViewerState: Equatable {
    case idle
    case connecting(address: String)
    case awaiting(address: String, code: String)
    case live(info: FfiSessionInfo, permissions: FfiPermissions)
}

/// A password means signing in with it. Without one the other person is asked; devices they trust get in at once.
func authMethod(forPassword password: String) -> FfiAuthMethod {
    password.isEmpty ? .attended : .password
}

/// Connects to other devices and keeps the state the screens show.
@MainActor
final class AppModel: ObservableObject {
    @Published private(set) var state: ViewerState = .idle
    @Published private(set) var nearby: [NearbyHost] = []
    @Published private(set) var saved: [FfiSavedHost] = []
    @Published private(set) var clipboardSync = true
    @Published var message: String?

    let device: FfiDevice
    let renderer = VideoRenderer()
    private let core: CrossDeskCore
    private let browser = NearbyBrowser()
    private var session: RemoteSession?
    /// The connection being made right now. Cancelling it lets the other device close its questions.
    private var connecting: ConnectAttempt?
    /// Counts connection attempts. An answer or event from an earlier attempt (cancelled, or
    /// replaced by a new one) must never change the state of the current one.
    private var attempt = 0

    init() throws {
        core = try CrossDeskCore(
            dataDir: try Self.dataFolder().path,
            deviceName: UIDevice.current.name,
            clipboard: PasteboardBridge()
        )
        device = core.device()
        saved = savedByRecency()
        browser.onChange = { [weak self] hosts in self?.nearby = hosts }
        browser.start()
    }

    /// `address` may also be the device ID of a device found nearby or connected to before.
    func connect(address typed: String, password: String = "") {
        // One session at a time: starting a new one ends whatever was there before.
        disconnect()
        let attempt = attempt
        let handle = ConnectAttempt()
        connecting = handle
        message = nil
        clipboardSync = true
        state = .connecting(address: typed)
        let method = authMethod(forPassword: password)
        let secret: String? = password.isEmpty ? nil : password
        let address = DeviceTarget.resolve(typed, nearby: nearby, saved: saved)
        let listener = SessionListener(model: self, renderer: renderer, attempt: attempt)
        let core = core
        Task.detached {
            do {
                let session = try core.connect(
                    address: address, method: method, password: secret, remember: true, listener: listener,
                    attempt: handle
                )
                await self.didConnect(session, attempt: attempt)
            } catch {
                await self.didFail(readableMessage(error), attempt: attempt)
            }
        }
    }

    func send(_ event: FfiInputEvent) {
        // Never blocks: the core queues the event, so calling in order keeps clicks in order.
        _ = try? session?.sendInput(event: event)
    }

    func selectMonitor(_ id: UInt32) {
        session?.selectMonitor(monitorId: id)
    }

    func setClipboardSync(_ enabled: Bool) {
        session?.setClipboardSync(enabled: enabled)
        clipboardSync = enabled
    }

    func requestKeyframe() {
        session?.requestKeyframe()
    }

    func disconnect() {
        attempt += 1
        connecting?.cancel()
        connecting = nil
        session?.disconnect()
        session = nil
        state = .idle
    }

    func forget(_ host: FfiSavedHost) {
        try? core.forgetSavedHost(fingerprint: host.fingerprint)
        saved = savedByRecency()
    }

    fileprivate func handle(_ event: FfiViewerEvent, attempt: Int) {
        guard attempt == self.attempt else { return }
        switch event {
        case .awaitingApproval(let code):
            if case .connecting(let address) = state {
                state = .awaiting(address: address, code: code)
            }
        case .permissionsChanged(let permissions):
            if case .live(let info, _) = state {
                state = .live(info: info, permissions: permissions)
            }
        case .disconnected(let reason):
            session = nil
            state = .idle
            message = reason
        case .clipboardReceived, .transfer:
            break
        }
    }

    private func didConnect(_ connected: RemoteSession, attempt: Int) {
        guard attempt == self.attempt else {
            // The person cancelled or started another connection while we were waiting.
            connected.disconnect()
            return
        }
        session = connected
        let info = connected.info()
        state = .live(info: info, permissions: info.permissions)
        saved = savedByRecency()
    }

    private func didFail(_ text: String, attempt: Int) {
        guard attempt == self.attempt else { return }
        state = .idle
        message = text
    }

    private func savedByRecency() -> [FfiSavedHost] {
        core.savedHosts().sorted { $0.lastConnectedUnix > $1.lastConnectedUnix }
    }

    private static func dataFolder() throws -> URL {
        let support = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )
        let folder = support.appendingPathComponent("CrossDesk", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }
}

/// Receives frames on a core thread and events for the UI.
private final class SessionListener: ViewerListener, @unchecked Sendable {
    private weak var model: AppModel?
    private let renderer: VideoRenderer
    private let attempt: Int

    init(model: AppModel, renderer: VideoRenderer, attempt: Int) {
        self.model = model
        self.renderer = renderer
        self.attempt = attempt
        renderer.onNeedKeyframe = { [weak model] in
            Task { @MainActor in model?.requestKeyframe() }
        }
    }

    func onFrame(frame: FfiFrame) {
        renderer.render(frame)
    }

    func onEvent(event: FfiViewerEvent) {
        Task { @MainActor [weak model, attempt] in model?.handle(event, attempt: attempt) }
    }
}
