import Foundation

/// How touches on the phone become mouse actions on the other computer.
enum InputMode: String {
    /// Like a touchpad: the finger moves the pointer, a tap clicks where the pointer is.
    case mouse
    /// The finger is the mouse: a tap clicks exactly where it lands.
    case touch

    /// Where the choice is remembered (UserDefaults / @AppStorage).
    static let storageKey = "inputMode"

    static var saved: InputMode {
        get { InputMode(rawValue: UserDefaults.standard.string(forKey: storageKey) ?? "") ?? .mouse }
        set { UserDefaults.standard.set(newValue.rawValue, forKey: storageKey) }
    }

    /// The name on its button and in the settings.
    var name: String { self == .mouse ? "Mouse" : "Touch" }
}
