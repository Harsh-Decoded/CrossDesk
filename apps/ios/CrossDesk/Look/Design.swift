import SwiftUI

/// What the company decides about the app: its colours, shapes, logo, fonts and words.
struct Design {
    let look: Look
    let words: Words
    let logo: [LogoShape]
    let fonts: BrandFonts
    /// Shown as long as iOS does not let the app look for devices.
    let networkRefused: Notice

    /// `device` is what the person calls it: "iPhone" or "iPad".
    init(_ appearance: Appearance, device: String = "iPhone") {
        look = appearance.look()
        words = appearance.words()
        logo = appearance.logoShapes()
        fonts = BrandFonts(files: appearance.fonts(), text: look.font, heading: look.headingFont)
        networkRefused = appearance.networkRefusedNotice(device: device)
    }
}

/// The design in the colours for light or for dark. Every view takes its colours from here.
struct Style {
    let design: Design
    let scheme: ColorScheme

    var roles: Roles { scheme == .dark ? design.look.dark : design.look.light }
    var round: CGFloat { CGFloat(design.look.corners.phone) }
    var sheetRound: CGFloat { CGFloat(design.look.corners.sheet) }

    /// A colour of the page: `color(\.ink)`.
    func color(_ role: KeyPath<Roles, ArgbColor>) -> Color {
        Color(argb: roles[keyPath: role])
    }

    /// A colour of the frame, the area around the page: `frameColor(\.ink)`.
    func frameColor(_ role: KeyPath<FrameRoles, ArgbColor>) -> Color {
        Color(argb: roles.frame[keyPath: role])
    }
}

extension Color {
    /// 0xAARRGGBB, as the core writes a colour.
    init(argb: ArgbColor) {
        let part = { (shift: UInt32) in Double((argb >> shift) & 0xFF) / 255 }
        self.init(.sRGB, red: part(16), green: part(8), blue: part(0), opacity: part(24))
    }
}

private struct StyleKey: EnvironmentKey {
    /// CrossDesk's own look, for a view that is not inside `RootView`.
    static let defaultValue = Style(
        design: Design(Appearance(files: BrandFolder(folder: nil), clock: SystemClock())), scheme: .light
    )
}

extension EnvironmentValues {
    var style: Style {
        get { self[StyleKey.self] }
        set { self[StyleKey.self] = newValue }
    }
}
