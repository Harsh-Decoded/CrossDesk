import SwiftUI
import UIKit

/// The whole app: one page, or the session over it, in the colours of the chosen theme.
struct RootView: View {
    @ObservedObject var model: AppModel
    let browser: NearbyBrowser

    @Environment(\.scenePhase) private var phase
    @State private var window = WindowShape()

    var body: some View {
        Themed(design: model.design, theme: model.overview.settings.theme) {
            if let session = model.session {
                SessionView(
                    session: session,
                    window: window,
                    onForget: model.forget,
                    onClose: model.closeSession
                )
            } else {
                page
            }
        }
        .onWindowShape { window = $0 }
        .onAppear { follow(phase) }
        .onChange(of: phase, perform: follow)
        .onChange(of: model.place) { [old = model.place] new in
            guard new.isOtherPage(than: old) else { return }
            UIAccessibility.post(notification: .screenChanged, argument: nil)
        }
    }

    @ViewBuilder private var page: some View {
        switch model.place {
        case .home: HomePage(model: model)
        case .device(let device): DevicePage(model: model, device: device)
        case .settings: SettingsPage(model: model)
        }
    }

    private func follow(_ phase: ScenePhase) {
        switch phase {
        case .active:
            browser.start()
            model.comeBack()
        case .background:
            browser.stop()
            model.goAway()
        default:
            break
        }
    }
}

private extension Place {
    /// News about the same device does not make it another page.
    func isOtherPage(than other: Place) -> Bool {
        if case .device(let mine) = self, case .device(let its) = other { return mine.id != its.id }
        return self != other
    }
}
