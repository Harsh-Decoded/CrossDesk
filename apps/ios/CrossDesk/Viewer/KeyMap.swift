/// A key the phone keyboard does not have, sent from the extra keys bar.
struct RemoteKey: Hashable {
    let label: String
    let evdev: UInt32
}

/// A shortcut the remote computer understands, e.g. Ctrl+Alt+Del.
struct Shortcut: Hashable {
    let label: String
    let evdevs: [UInt32]
}

/// Keys that stay held for the next key press, like Ctrl on the extra keys bar.
enum ModifierKey: String, CaseIterable {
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

/// USB HID keyboard usages (what iPadOS reports for hardware keys) to Linux evdev codes,
/// the key format CDRP uses.
enum KeyMap {
    private static let letters: [Int: UInt32] = [
        0x04: 30, 0x05: 48, 0x06: 46, 0x07: 32, 0x08: 18, 0x09: 33, 0x0A: 34, 0x0B: 35, 0x0C: 23,
        0x0D: 36, 0x0E: 37, 0x0F: 38, 0x10: 50, 0x11: 49, 0x12: 24, 0x13: 25, 0x14: 16, 0x15: 19,
        0x16: 31, 0x17: 20, 0x18: 22, 0x19: 47, 0x1A: 17, 0x1B: 45, 0x1C: 21, 0x1D: 44
    ]

    private static let others: [Int: UInt32] = [
        0x28: 28, 0x29: 1, 0x2A: 14, 0x2B: 15, 0x2C: 57, 0x2D: 12, 0x2E: 13, 0x2F: 26, 0x30: 27,
        0x31: 43, 0x33: 39, 0x34: 40, 0x35: 41, 0x36: 51, 0x37: 52, 0x38: 53, 0x39: 58,
        0x44: 87, 0x45: 88,
        0x49: 110, 0x4A: 102, 0x4B: 104, 0x4C: 111, 0x4D: 107, 0x4E: 109,
        0x4F: 106, 0x50: 105, 0x51: 108, 0x52: 103,
        0xE0: 29, 0xE1: 42, 0xE2: 56, 0xE3: 125, 0xE4: 97, 0xE5: 54, 0xE6: 100, 0xE7: 126
    ]

    static let backspace: UInt32 = 14
    static let enter: UInt32 = 28

    static let extraKeys: [RemoteKey] = [
        RemoteKey(label: "Esc", evdev: 1), RemoteKey(label: "Tab", evdev: 15),
        RemoteKey(label: "↑", evdev: 103), RemoteKey(label: "↓", evdev: 108),
        RemoteKey(label: "←", evdev: 105), RemoteKey(label: "→", evdev: 106),
        RemoteKey(label: "Home", evdev: 102), RemoteKey(label: "End", evdev: 107),
        RemoteKey(label: "PgUp", evdev: 104), RemoteKey(label: "PgDn", evdev: 109),
        RemoteKey(label: "Ins", evdev: 110), RemoteKey(label: "Del", evdev: 111),
        RemoteKey(label: "PrtSc", evdev: 99)
    ] + (1...12).map { RemoteKey(label: "F\($0)", evdev: functionKey($0)) }

    static let shortcuts: [Shortcut] = [
        Shortcut(label: "Ctrl+Alt+Del", evdevs: [29, 56, 111]),
        Shortcut(label: "Task Manager (Ctrl+Shift+Esc)", evdevs: [29, 42, 1]),
        Shortcut(label: "Switch windows (Alt+Tab)", evdevs: [56, 15]),
        Shortcut(label: "Close window (Alt+F4)", evdevs: [56, 62]),
        Shortcut(label: "Start menu (Win)", evdevs: [125]),
        Shortcut(label: "Show desktop (Win+D)", evdevs: [125, 32]),
        Shortcut(label: "Lock (Win+L)", evdevs: [125, 38]),
        Shortcut(label: "Copy (Ctrl+C)", evdevs: [29, 46]),
        Shortcut(label: "Paste (Ctrl+V)", evdevs: [29, 47])
    ]

    /// Buttons of a remote phone. The Android host turns these codes into system actions.
    static let phoneBack = Shortcut(label: "Back", evdevs: [158])
    static let phoneHome = Shortcut(label: "Home", evdevs: [172])
    static let phoneRecentApps = Shortcut(label: "Recent apps", evdevs: [580])
    static let phoneActions: [Shortcut] = [
        Shortcut(label: "Notifications", evdevs: [444]),
        Shortcut(label: "Lock screen", evdevs: [152]),
        Shortcut(label: "Take a screenshot", evdevs: [99]),
        Shortcut(label: "Power menu", evdevs: [116])
    ]

    /// Phones and tablets get phone buttons instead of computer shortcuts.
    static func isPhone(_ platform: String) -> Bool {
        platform == "android" || platform == "ios"
    }

    private static func functionKey(_ number: Int) -> UInt32 {
        switch number {
        case 11: return 87
        case 12: return 88
        default: return UInt32(58 + number)
        }
    }

    /// HID usages of letters a...z in alphabetical order (0x04...0x1D).
    static func evdev(forCharacter character: Character) -> UInt32? {
        guard let ascii = character.lowercased().first?.asciiValue else { return nil }
        switch ascii {
        case UInt8(ascii: "a")...UInt8(ascii: "z"):
            return letters[Int(ascii - UInt8(ascii: "a")) + 0x04]
        case UInt8(ascii: "1")...UInt8(ascii: "9"):
            return UInt32(ascii - UInt8(ascii: "1")) + 2
        case UInt8(ascii: "0"):
            return 11
        case UInt8(ascii: " "):
            return 57
        default:
            return nil
        }
    }

    static func evdev(forHIDUsage usage: Int) -> UInt32? {
        switch usage {
        case 0x1E...0x26:
            return UInt32(usage - 0x1E + 2)
        case 0x27:
            return 11
        case 0x3A...0x43:
            return UInt32(usage - 0x3A + 59)
        default:
            return letters[usage] ?? others[usage]
        }
    }
}
