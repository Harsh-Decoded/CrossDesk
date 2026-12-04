import SwiftUI

/// Same palette as the desktop and Android apps. Amber means only one thing: someone is connected.
enum Palette {
    static let paper = Color(red: 0xED / 255, green: 0xF0 / 255, blue: 0xF3 / 255)
    static let panel = Color.white
    static let ink = Color(red: 0x1A / 255, green: 0x22 / 255, blue: 0x33 / 255)
    static let inkSoft = Color(red: 0x4E / 255, green: 0x5A / 255, blue: 0x6E / 255)
    static let live = Color(red: 0xF4 / 255, green: 0xB0 / 255, blue: 0x00 / 255)
}

struct PanelStyle: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.panel)
    }
}

extension View {
    func panel() -> some View {
        modifier(PanelStyle())
    }
}
