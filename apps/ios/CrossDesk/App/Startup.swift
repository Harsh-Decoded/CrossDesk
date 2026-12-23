import UIKit

/// Everything the app starts with, or the reason why it cannot start.
@MainActor
enum Startup {
    case ready(AppModel, NearbyBrowser)
    case failed(Design, String)

    static func load() -> Startup {
        let appearance = Appearance(files: BrandFolder(), clock: SystemClock())
        let design = Design(appearance)
        let pasteboard = PasteboardBridge()
        let events = CoreEvents()
        do {
            let core = try CrossDeskCore(
                dataDir: try dataFolder().path, deviceName: UIDevice.current.name,
                clipboard: pasteboard, appearance: appearance, listener: events
            )
            let model = AppModel(core: core, design: design, pasteboard: pasteboard, events: events)
            let browser = NearbyBrowser(onFound: core.found, onLost: core.lost)
            return .ready(model, browser)
        } catch {
            return .failed(design, appearance.cannotStart())
        }
    }

    private static func dataFolder() throws -> URL {
        let support = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true
        )
        var folder = support.appendingPathComponent("CrossDesk", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        // Restored from a backup, a second phone would be the same device to everybody.
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try folder.setResourceValues(values)
        return folder
    }
}
