import SwiftUI

/// Files on their way, or that somebody can paste or save now: one line for each copy, over the lower
/// edge of the picture. The core decides which lines there are and what they say.
struct SessionFiles: View {
    @ObservedObject var live: LiveSession
    let isSideways: Bool
    @Environment(\.style) private var style
    @Environment(\.horizontalSizeClass) private var widthClass

    /// As wide as the sheet "More".
    private static let widest: CGFloat = 390

    var body: some View {
        if !live.files.isEmpty {
            // Large text and a small picture can leave too little room. Then the lines scroll.
            ViewThatFits(in: .vertical) {
                lines
                ScrollView { lines }
            }
            .frame(maxWidth: isUprightPhone ? .infinity : Self.widest)
            .foregroundColor(style.color(\.ink))
            .clipShape(shape)
            .background {
                shape.fill(style.color(\.sheet)).shadow(color: .black.opacity(0.35), radius: 12, y: 6)
            }
            // A touch beside the buttons ends here, so that it does not click on the other computer.
            .contentShape(shape)
            .onTapGesture {}
            .padding(12)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Files")
        }
    }

    private var isUprightPhone: Bool { !isSideways && widthClass == .compact }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: style.round) }

    private var lines: some View {
        VStack(spacing: 14) {
            ForEach(live.files, id: \.id) { file in
                FileLine(file: file, live: live)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }
}

private struct FileLine: View {
    let file: FileRow
    let live: LiveSession
    @Environment(\.style) private var style
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SideBySide(spacing: 12) {
                words
                HStack(spacing: 4) {
                    button
                    if !file.busy {
                        IconButton(icon: .close, name: "Close", stroke: 1.6, isSlim: true) { live.close(file) }
                            // The cross has room of its own on both sides.
                            .padding(.trailing, -12)
                    }
                }
            }
            if file.busy { progress }
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 0) {
            // With very large text, one line has no room for a name such as "3 files are ready".
            Text(file.name).lineLimit(textSize.isAccessibilitySize ? 2 : 1).textStyle(.body)
            Text(file.note).textStyle(.small)
                .foregroundColor(style.color(file.problem ? \.danger : \.muted))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var button: some View {
        switch file.action {
        case .cancel:
            ActionButton(title: file.actionLabel, isWide: false, isSlim: true) { live.stop(file) }
        case .paste:
            ActionButton(title: file.actionLabel, kind: .main, isWide: false, isSlim: true, action: live.pasteFiles)
        case .save:
            ActionButton(title: file.actionLabel, kind: .main, isWide: false, isSlim: true, action: live.saveFiles)
        case .show:
            ActionButton(title: file.actionLabel, isWide: false, isSlim: true) { live.systemPage = .share(file) }
        case .close:
            // The cross does that.
            EmptyView()
        }
    }

    @ViewBuilder private var progress: some View {
        ProgressView(value: Double(file.percent), total: 100)
            .tint(style.color(\.lit))
            .accessibilityLabel(file.name)
            .padding(.top, 10)
        if let hint = file.hint {
            Text(hint).textStyle(.small)
                .foregroundColor(style.color(\.muted))
                .padding(.top, 8)
        }
    }
}
