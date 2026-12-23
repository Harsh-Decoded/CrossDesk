import SwiftUI

/// What a button is for, which decides its colours.
enum ButtonKind {
    /// The one thing to do next.
    case main
    /// On a card or a sheet.
    case plain
    /// On the page itself.
    case page
    /// It takes something away: on the page itself, or in a sheet.
    case danger, remove

    fileprivate var colors: (ground: KeyPath<Roles, ArgbColor>, ink: KeyPath<Roles, ArgbColor>) {
        switch self {
        case .main: return (\.fill, \.onFill)
        case .plain: return (\.button, \.ink)
        case .page: return (\.card, \.ink)
        case .danger: return (\.card, \.danger)
        case .remove: return (\.button, \.danger)
        }
    }
}

/// A button as wide as the page, or as its text.
struct ActionButton: View {
    let title: String
    var kind = ButtonKind.plain
    var isWide = true
    let action: () -> Void

    @Environment(\.style) private var style

    var body: some View {
        Button(action: action) {
            Text(title)
                .textStyle(kind == .main ? .strong : .body)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 18)
                .padding(.vertical, 8)
                .frame(maxWidth: isWide ? .infinity : nil, minHeight: 48)
                .foregroundColor(style.color(kind.colors.ink))
                .background(style.color(kind.colors.ground))
                .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
        .buttonStyle(Pressable())
    }
}

/// The whole area answers to a touch, and shows it at once.
struct Pressable: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .contentShape(Rectangle())
            .opacity(configuration.isPressed ? 0.6 : 1)
    }
}
