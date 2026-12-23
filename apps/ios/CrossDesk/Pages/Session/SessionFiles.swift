import SwiftUI
import UIKit

/// Files that the other device sends during the session, above its picture as on a computer.
struct SessionFiles: View {
    @ObservedObject var live: LiveSession
    @Environment(\.style) private var style

    var body: some View {
        if !live.files.isEmpty {
            VStack(spacing: 14) {
                ForEach(live.files, id: \.id) { file in
                    SessionFile(file: file, live: live)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 14)
            .frame(maxWidth: 300)
            .background(style.color(\.sheet))
            .foregroundColor(style.color(\.ink))
            .clipShape(RoundedRectangle(cornerRadius: style.round))
            .padding(16)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Files")
        }
    }
}

private struct SessionFile: View {
    let file: FileRow
    let live: LiveSession
    @Environment(\.style) private var style
    @State private var isShowing = false

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(file.name).lineLimit(1).textStyle(.body)
                    Text(file.note).textStyle(.small)
                        .foregroundColor(style.color(file.problem ? \.danger : \.muted))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                action
            }
            if file.busy {
                ProgressView(value: Double(file.percent), total: 100)
                    .tint(style.color(\.lit))
                    .accessibilityLabel(file.name)
            }
        }
        // How far it is changes all the time, so only the start and the end are said.
        .onAppear { announce("\(file.name). \(file.note)") }
        .onChange(of: file.busy) { _ in announce("\(file.name). \(file.note)") }
    }

    @ViewBuilder private var action: some View {
        switch file.action {
        case .cancel:
            ActionButton(title: file.actionLabel, isWide: false) { live.stop(file) }
        case .close:
            ActionButton(title: file.actionLabel, isWide: false) { live.close(file) }
        case .show:
            ActionButton(title: file.actionLabel, isWide: false) { isShowing = true }
                .sheet(isPresented: $isShowing) { sharing }
        }
    }

    /// iOS shows a file by asking where it should go, for example to the app Files. After that its
    /// line is not needed any more.
    @ViewBuilder private var sharing: some View {
        if let path = file.path {
            ShareFile(file: URL(fileURLWithPath: path)) { live.close(file) }
        }
    }
}

private struct ShareFile: UIViewControllerRepresentable {
    let file: URL
    let onShared: () -> Void

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: [file], applicationActivities: nil)
        controller.completionWithItemsHandler = { _, isDone, _, _ in
            if isDone { onShared() }
        }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
