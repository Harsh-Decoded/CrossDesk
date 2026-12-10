import Foundation

/// Sends keys the phone keyboard lacks. Modifiers are "sticky": tap Ctrl, then C,
/// and the remote computer gets Ctrl+C. They let go after that one key.
@MainActor
final class SpecialKeys: ObservableObject {
    @Published private(set) var held: Set<ModifierKey> = []
    private let send: (FfiInputEvent) -> Void

    init(send: @escaping (FfiInputEvent) -> Void) {
        self.send = send
    }

    var hasHeldModifiers: Bool { !held.isEmpty }

    func toggle(_ modifier: ModifierKey) {
        if held.contains(modifier) {
            held.remove(modifier)
        } else {
            held.insert(modifier)
        }
    }

    /// Presses one key together with the held modifiers, then releases everything.
    func press(_ evdev: UInt32) {
        let combo = ModifierKey.allCases.filter(held.contains).map(\.evdev) + [evdev]
        held = []
        pressTogether(combo)
    }

    func pressTogether(_ evdevs: [UInt32]) {
        evdevs.forEach { send(.key(evdev: $0, pressed: true)) }
        evdevs.reversed().forEach { send(.key(evdev: $0, pressed: false)) }
    }
}
