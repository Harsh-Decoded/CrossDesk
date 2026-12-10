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
        // The core keeps one connection at a time: it ends the one there was.
        session = nil
        message = nil
        clipboardSync = true
        state = .connecting(address: typed)
        let method = authMethod(forPassword: password)
        let secret: String? = password.isEmpty ? nil : password
        let address = DeviceTarget.resolve(typed, nearby: nearby, saved: saved)
        let listener = SessionListener(model: self, renderer: renderer)
        let core = core
        Task.detached {
            do {
                let session = try core.connect(
                    address: address, method: method, password: secret, remember: true, listener: listener
                )
                await self.didConnect(session)
            } catch FfiError.Cancelled {
                // Replaced by a newer connection, or the person pressed Cancel: nothing to show.
            } catch {
                await self.didFail(readableMessage(error))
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

    /// Ends the connection being made or the session being shown; the other device closes its questions.
    func disconnect() {
        core.disconnect()
        session = nil
        state = .idle
    }

    func forget(_ host: FfiSavedHost) {
        try? core.forgetSavedHost(fingerprint: host.fingerprint)
        saved = savedByRecency()
    }

    fileprivate func handle(_ event: FfiViewerEvent) {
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

    private func didConnect(_ connected: RemoteSession) {
        // Cancel may have ended it a moment ago.
        guard connected.isActive() else { return }
        session = connected
        let info = connected.info()
        state = .live(info: info, permissions: info.permissions)
        saved = savedByRecency()
    }

    private func didFail(_ text: String) {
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

    init(model: AppModel, renderer: VideoRenderer) {
        self.model = model
        self.renderer = renderer
        renderer.onNeedKeyframe = { [weak model] in
            Task { @MainActor in model?.requestKeyframe() }
        }
    }

    func onFrame(frame: FfiFrame) {
        renderer.render(frame)
    }

    func onEvent(event: FfiViewerEvent) {
        Task { @MainActor [weak model] in model?.handle(event) }
    }
}
