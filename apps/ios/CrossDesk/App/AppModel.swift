import Foundation

/// The page that is shown while there is no session.
enum Place: Equatable {
    case home
    case device(Device)
    case settings
}

/// What the app shows: a page with the devices the core knows, and at most one session over it.
@MainActor
final class AppModel: ObservableObject {
    @Published private(set) var overview: Overview
    @Published var search = DeviceSearch()
    /// The connection being made, the screen of the other device, or how it ended.
    @Published private(set) var session: SessionModel?
    /// iOS does not let the app look for devices on the network.
    @Published var isNetworkRefused = false
    @Published private var page = Page.home

    let design: Design
    private let core: CrossDeskCore
    private let pasteboard: PasteboardBridge
    private let folders: PhoneFolders
    private let speaker: Speaker

    private enum Page {
        case home, settings
        case device(id: String)
    }

    init(
        core: CrossDeskCore, design: Design, pasteboard: PasteboardBridge, folders: PhoneFolders, speaker: Speaker,
        events: CoreEvents
    ) {
        self.core = core
        self.design = design
        self.pasteboard = pasteboard
        self.folders = folders
        self.speaker = speaker
        overview = core.overview(addresses: [])
        events.onChange = { [weak self] in self?.renew() }
        events.onFile = { [weak self] file in self?.session?.show(file) }
        speaker.onSilenced = { [weak self] in self?.session?.silence() }
    }

    /// A device that is gone from the list has no page any more.
    var place: Place {
        switch page {
        case .home: return .home
        case .settings: return .settings
        case .device(let id):
            let devices = overview.devices.near + overview.devices.saved
            return devices.first { $0.id == id }.map(Place.device) ?? .home
        }
    }

    func renew() {
        overview = core.overview(addresses: [])
    }

    /// The app is in front again. "Today" may be yesterday by now, and iOS may have thrown away the
    /// picture of the session.
    func comeBack() {
        speaker.lookAgain()
        core.setVisible(visible: true)
        renew()
        session?.renewPicture()
    }

    /// Another app is in front. The other device is heard only while its session is on the screen.
    func goAway() {
        core.setVisible(visible: false)
    }

    func open(_ device: Device) {
        page = .device(id: device.id)
    }

    func openSettings() {
        page = .settings
    }

    func goBack() {
        page = .home
    }

    /// Connects to the ID, name or address in the field.
    func connectToTyped() {
        guard !search.typed.isEmpty else { return }
        do {
            switch try core.find(text: search.typed) {
            case .one(let id, let name, let platform):
                connect(to: SessionTarget(id: id, name: name, platform: platform))
            case .several(let ids):
                search.choose(from: ids)
            }
        } catch {
            search.fail(problemText(error))
        }
    }

    func connect(to device: Device) {
        connect(to: SessionTarget(id: device.id, name: device.name, platform: device.platform))
    }

    func forget(_ deviceId: String) throws {
        try core.forget(deviceId: deviceId)
        renew()
    }

    func useTheme(_ theme: Theme) throws {
        try core.useTheme(theme: theme)
        renew()
    }

    private func connect(to target: SessionTarget) {
        // A second quick touch must not start a second connection.
        guard session == nil else { return }
        let session = SessionModel(
            core: core, target: target, pasteboard: pasteboard, folders: folders, speaker: speaker
        )
        self.session = session
        session.connect()
    }

    /// Stops the connection, if there is one, and shows the devices again.
    func closeSession() {
        session?.close()
        session = nil
        page = .home
        search = DeviceSearch()
    }
}
