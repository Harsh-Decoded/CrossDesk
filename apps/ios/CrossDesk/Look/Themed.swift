import SwiftUI
import UIKit

/// Shows its content in light or dark, as chosen in the settings or by the system.
struct Themed<Content: View>: View {
    let design: Design
    let theme: Theme
    @ViewBuilder let content: Content

    @Environment(\.scenePhase) private var phase
    /// The same as the system, until the window gets a style of its own.
    @Environment(\.colorScheme) private var windowScheme
    @State private var systemScheme: ColorScheme?

    var body: some View {
        let style = Style(design: design, scheme: theme.scheme(system: systemScheme ?? windowScheme))
        content
            .environment(\.style, style)
            .environment(\.colorScheme, style.scheme)
            .background {
                // `phase` makes it look again when the app comes back: the system can have changed.
                WindowTheme(frame: style.roles.frame.pale ? .light : .dark, system: $systemScheme, phase: phase)
            }
    }
}

extension Theme {
    func scheme(system: ColorScheme) -> ColorScheme {
        switch self {
        case .system: return system
        case .light: return .light
        case .dark: return .dark
        }
    }
}

/// Makes the window as light or dark as the frame at its top, so that the clock and the battery can
/// be read there, and tells what the system itself uses.
private struct WindowTheme: UIViewRepresentable {
    let frame: ColorScheme
    @Binding var system: ColorScheme?
    let phase: ScenePhase

    func makeUIView(context: Context) -> WindowWatcher {
        let view = WindowWatcher()
        view.isUserInteractionEnabled = false
        return view
    }

    func updateUIView(_ view: WindowWatcher, context: Context) {
        view.onChange = { apply(to: $0) }
        view.look()
    }

    private func apply(to window: UIWindow) {
        guard let scene = window.windowScene else { return }
        let now: ColorScheme = scene.traitCollection.userInterfaceStyle == .dark ? .dark : .light
        if system != now { system = now }
        // Without a wish of its own, the window follows the system at once.
        let wish: UIUserInterfaceStyle = frame == .dark ? .dark : .light
        window.overrideUserInterfaceStyle = frame == now ? .unspecified : wish
    }

    final class WindowWatcher: UIView {
        var onChange: (UIWindow) -> Void = { _ in }

        /// A moment later, because SwiftUI does not allow a change while it updates its views.
        func look() {
            DispatchQueue.main.async { [weak self] in
                guard let self, let window = self.window else { return }
                self.onChange(window)
            }
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            look()
        }

        override func traitCollectionDidChange(_ previous: UITraitCollection?) {
            super.traitCollectionDidChange(previous)
            look()
        }
    }
}
