import SwiftUI
import UIKit

extension View {
    /// The phone does not lock itself while this view shows a picture. Someone who only watches
    /// touches nothing, and a phone that locks itself soon loses the session.
    func keepsScreenOn(hasPicture: Bool) -> some View {
        modifier(ScreenOn(hasPicture: hasPicture))
    }
}

struct ScreenOn: ViewModifier {
    let hasPicture: Bool
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        let isNeeded = Self.isNeeded(hasPicture: hasPicture, phase: phase)
        content
            .onAppear { keep(isNeeded) }
            .onChange(of: isNeeded, perform: keep)
            .onDisappear { keep(false) }
    }

    /// Below a question of iOS the app is inactive, but its picture can still be seen.
    static func isNeeded(hasPicture: Bool, phase: ScenePhase) -> Bool {
        hasPicture && phase != .background
    }

    private func keep(_ isOn: Bool) {
        UIApplication.shared.isIdleTimerDisabled = isOn
    }
}
