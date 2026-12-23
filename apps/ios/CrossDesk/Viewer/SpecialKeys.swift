import Foundation

/// Keys that stay down until the next key, like Ctrl.
enum HoldKey: String, CaseIterable {
    case ctrl = "Ctrl"
    case alt = "Alt"
    case shift = "Shift"
    case win = "Win"

    var evdev: UInt32 {
        switch self {
        case .ctrl: return 29
        case .alt: return 56
        case .shift: return 42
        case .win: return 125
        }
    }
}

/// A key that the keyboard of a phone does not have.
struct ExtraKey: Hashable {
    let label: String
    let evdev: UInt32
    /// What VoiceOver says, when the label is a sign or a short form.
    var spoken: String?

    static let all = [
        ExtraKey(label: "Esc", evdev: 1, spoken: "Escape"), ExtraKey(label: "Tab", evdev: 15),
        ExtraKey(label: "↑", evdev: 103, spoken: "Up"), ExtraKey(label: "↓", evdev: 108, spoken: "Down"),
        ExtraKey(label: "←", evdev: 105, spoken: "Left"), ExtraKey(label: "→", evdev: 106, spoken: "Right"),
        ExtraKey(label: "Home", evdev: 102), ExtraKey(label: "End", evdev: 107),
        ExtraKey(label: "PgUp", evdev: 104, spoken: "Page up"),
        ExtraKey(label: "PgDn", evdev: 109, spoken: "Page down"),
        ExtraKey(label: "Del", evdev: 111, spoken: "Delete"),
        ExtraKey(label: "F1", evdev: 59), ExtraKey(label: "F2", evdev: 60), ExtraKey(label: "F5", evdev: 63)
    ]
}

/// The extra keys above the tools. After Ctrl, the next key is pressed together with Ctrl, also if
/// it comes from the keyboard of the phone. Then Ctrl lets go.
@MainActor
final class SpecialKeys: ObservableObject {
    @Published private(set) var held: Set<HoldKey> = []
    private let send: (FfiInputEvent) -> Void

    init(send: @escaping (FfiInputEvent) -> Void) {
        self.send = send
    }

    func toggle(_ key: HoldKey) {
        held.formSymmetricDifference([key])
    }

    /// Ctrl and the others are not held any more.
    func letGo() {
        held = []
    }

    func press(_ evdev: UInt32) {
        let keys = HoldKey.allCases.filter(held.contains).map(\.evdev) + [evdev]
        held = []
        keys.forEach { send(.key(evdev: $0, pressed: true)) }
        keys.reversed().forEach { send(.key(evdev: $0, pressed: false)) }
    }
}
