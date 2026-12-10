import Foundation

/// How touches on the phone become mouse actions on the remote computer.
enum InputMode: String, CaseIterable {
    /// Like a laptop touchpad: the finger moves a cursor, a tap clicks where the cursor is.
    case mouse
    /// The finger is the mouse: a tap clicks exactly where it lands.
    case touch

    /// Where the choice is remembered (UserDefaults / @AppStorage).
    static let storageKey = "inputMode"

    static var saved: InputMode {
        InputMode(rawValue: UserDefaults.standard.string(forKey: storageKey) ?? "") ?? .mouse
    }
}
