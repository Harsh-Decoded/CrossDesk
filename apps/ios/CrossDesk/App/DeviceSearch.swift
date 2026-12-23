import Foundation

/// The field above the devices. Typing filters the list, "Connect" goes to what was typed.
struct DeviceSearch: Equatable {
    var text = "" {
        didSet {
            guard text != oldValue else { return }
            problem = nil
            sameName = []
        }
    }
    /// Why nothing can be found for the text.
    private(set) var problem: String?
    /// The IDs of several devices with the name that was typed.
    private(set) var sameName: [String] = []

    var typed: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    func matches(_ device: Device) -> Bool {
        if !sameName.isEmpty { return sameName.contains(device.id) }
        return typed.isEmpty || device.search.contains(typed.lowercased())
    }

    mutating func choose(from ids: [String]) {
        sameName = ids
    }

    mutating func fail(_ reason: String) {
        problem = reason
    }
}
