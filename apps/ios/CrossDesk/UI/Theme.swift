import SwiftUI
import UIKit

/// Same palette as the desktop and Android apps, in light and dark.
/// Amber means only one thing: someone is connected.
enum Palette {
    static let paper = adaptive(light: 0xEDF0F3, dark: 0x0F1420)
    static let panel = adaptive(light: 0xFFFFFF, dark: 0x171E2C)
    static let ink = adaptive(light: 0x1A2233, dark: 0xE6EAF0)
    static let inkSoft = adaptive(light: 0x4E5A6E, dark: 0x9AA6B8)
    static let live = rgb(0xF4B000)
    static let onLive = rgb(0x1A2233)
    static let toolbar = rgb(0x151C2B)
    static let onToolbar = rgb(0xE8ECF1)
    static let onToolbarSoft = rgb(0xA9B3C2)
    static let danger = rgb(0xFF8A80)

    private static func rgb(_ hex: UInt32) -> Color {
        Color(uiColor(hex))
    }

    private static func adaptive(light: UInt32, dark: UInt32) -> Color {
        Color(UIColor { traits in uiColor(traits.userInterfaceStyle == .dark ? dark : light) })
    }

    private static func uiColor(_ hex: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((hex >> 16) & 0xFF) / 255,
            green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255,
            alpha: 1
        )
    }
}

/// Light, dark or the same as the system; chosen in Settings.
enum ThemeChoice: String, CaseIterable {
    case system, light, dark

    static let storageKey = "theme"

    var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    var label: String {
        switch self {
        case .system: return "System"
        case .light: return "Light"
        case .dark: return "Dark"
        }
    }
}

struct PanelStyle: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.panel, in: RoundedRectangle(cornerRadius: 12))
    }
}

extension View {
    func panel() -> some View {
        modifier(PanelStyle())
    }
}
