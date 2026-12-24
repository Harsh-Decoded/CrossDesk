import SwiftUI
import UIKit
import UniformTypeIdentifiers

extension View {
    /// Shows the page of iOS that the session wants to be open.
    func systemPages(of live: LiveSession) -> some View {
        modifier(SystemPages(live: live))
    }
}

private struct SystemPages: ViewModifier {
    @ObservedObject var live: LiveSession

    func body(content: Content) -> some View {
        content.sheet(item: $live.systemPage) { page in
            switch page {
            case .chooseFiles:
                ChooseFiles { copies in
                    live.systemPage = nil
                    live.offer(copies)
                }
                .ignoresSafeArea()
            case .share(let file):
                ShareFiles(paths: file.paths) {
                    // Whoever took the files needs their line no more.
                    live.systemPage = nil
                    live.close(file)
                }
            }
        }
    }
}

/// The list of the files on this phone and in its clouds.
private struct ChooseFiles: UIViewControllerRepresentable {
    /// Nothing, if the person closed the list.
    let onChosen: ([URL]) -> Void

    func makeUIViewController(context: Context) -> FilePicker {
        FilePicker(onChosen: onChosen)
    }

    func updateUIViewController(_ picker: FilePicker, context: Context) {}
}

/// It tells what was chosen after it has left the screen, when SwiftUI may already have let go of
/// everything around it. So it is its own delegate.
private final class FilePicker: UIDocumentPickerViewController, UIDocumentPickerDelegate {
    private var onChosen: ([URL]) -> Void = { _ in }

    convenience init(onChosen: @escaping ([URL]) -> Void) {
        // As a copy, because the core reads the files later, when they are pasted.
        self.init(forOpeningContentTypes: [.item], asCopy: true)
        self.onChosen = onChosen
        allowsMultipleSelection = true
        delegate = self
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        // After quick touches iOS can say it twice.
        delegate = nil
        onChosen(urls)
    }

    /// Without this, the session could still believe that the list is open, and not open it again.
    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        onChosen([])
    }
}

/// iOS shows files by asking where they should go, for example to the app Files.
private struct ShareFiles: UIViewControllerRepresentable {
    let paths: [String]
    let onShared: () -> Void

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let files = paths.map { URL(fileURLWithPath: $0) }
        let controller = UIActivityViewController(activityItems: files, applicationActivities: nil)
        controller.completionWithItemsHandler = { _, isDone, _, _ in
            if isDone { onShared() }
        }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
