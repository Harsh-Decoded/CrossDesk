import SwiftUI

/// Rows with a small gap between them, for settings and facts.
struct Rows<Content: View>: View {
    @ViewBuilder let content: Content
    @Environment(\.style) private var style

    var body: some View {
        VStack(spacing: 2) { content }
            .clipShape(RoundedRectangle(cornerRadius: style.round))
    }
}

/// One line of a card: words on the left, a value or a control on the right.
struct Row<Content: View>: View {
    var minHeight: CGFloat = 56
    var trailing: CGFloat = 16
    @ViewBuilder let content: Content
    @Environment(\.style) private var style
    @Environment(\.rowGround) private var ground

    var body: some View {
        SideBySide(spacing: 14) { content }
            .padding(.leading, 16)
            .padding(.trailing, trailing)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, minHeight: minHeight, alignment: .leading)
            .background(style.color(ground))
            .contentShape(Rectangle())
    }
}

/// The text of a row: a title and, if it helps, a line below it.
struct RowWords: View {
    let title: String
    var hint = ""
    @Environment(\.style) private var style

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).textStyle(.body)
            if !hint.isEmpty {
                Text(hint).textStyle(.small).foregroundColor(style.color(\.muted))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A row that leaves the app.
struct LinkRow: View {
    let title: String
    let destination: URL
    @Environment(\.style) private var style

    var body: some View {
        Link(destination: destination) {
            Row {
                RowWords(title: title)
                Icon(name: .right, size: 18, stroke: 1.6)
                    .foregroundColor(style.color(\.muted))
                    .padding(.leading, -6)
                    .padding(.trailing, -4)
            }
        }
        .buttonStyle(Pressable())
    }
}

/// A fact at the end of a row.
struct RowValue: View {
    let text: String
    @Environment(\.style) private var style

    var body: some View {
        Text(text)
            .textStyle(.body)
            .multilineTextAlignment(.trailing)
            .foregroundColor(style.color(\.muted))
    }
}

/// What went wrong, below the control that caused it.
struct ProblemLine: View {
    let text: String
    @Environment(\.style) private var style

    var body: some View {
        Text(text)
            .textStyle(.body)
            .foregroundColor(style.color(\.danger))
            .frame(maxWidth: .infinity, alignment: .leading)
            .onAppear { announce(text) }
            .onChange(of: text) { announce($0) }
    }
}

private struct RowGroundKey: EnvironmentKey {
    static let defaultValue: KeyPath<Roles, ArgbColor> = \.card
}

extension EnvironmentValues {
    /// The colour of rows: a card on a page, and `group` in a sheet.
    var rowGround: KeyPath<Roles, ArgbColor> {
        get { self[RowGroundKey.self] }
        set { self[RowGroundKey.self] = newValue }
    }
}
