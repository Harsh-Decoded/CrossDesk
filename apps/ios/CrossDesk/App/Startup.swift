import UIKit

/// Everything the app starts with, or the reason why it cannot start.
@MainActor
enum Startup {
    case ready(AppModel, NearbyBrowser)
    case failed(Design, String)

    static func load() -> Startup {
        let appearance = Appearance(files: BrandFolder(), clock: SystemClock())
        let design = Design(appearance, device: UIDevice.current.model)
        let pasteboard = PasteboardBridge()
        let events = CoreEvents()
        let speaker = Speaker()
        do {
            let folders = try PhoneFolders.ofThisApp()
            let core = try CrossDeskCore(
                dataDir: folders.data.path, deviceName: UIDevice.current.name,
                clipboard: pasteboard, soundOutput: speaker, appearance: appearance, listener: events,
                downloadPlace: .folder(path: folders.received.path)
            )
            let model = AppModel(
                core: core, design: design, pasteboard: pasteboard, folders: folders, speaker: speaker, events: events
            )
            let browser = NearbyBrowser(
                onFound: core.found, onLost: core.lost, onRefused: { [weak model] in model?.isNetworkRefused = $0 }
            )
            return .ready(model, browser)
        } catch {
            return .failed(design, appearance.cannotStart())
        }
    }
}
