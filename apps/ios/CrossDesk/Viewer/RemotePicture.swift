import SwiftUI

/// The screen of the other device inside SwiftUI.
struct RemotePicture: UIViewRepresentable {
    @ObservedObject var live: LiveSession

    func makeUIView(context: Context) -> RemoteScreenView {
        let view = RemoteScreenView(live: live)
        view.onTypingEnded = { [weak live] in
            if live?.isTyping == true { live?.isTyping = false }
        }
        return view
    }

    func updateUIView(_ view: RemoteScreenView, context: Context) {
        if let size = live.pictureSize { view.remoteSize = size }
        view.canControl = live.canControl
        if live.isTyping && live.canControl {
            if !view.isFirstResponder { view.becomeFirstResponder() }
        } else if view.isFirstResponder {
            view.resignFirstResponder()
        }
    }

    static func dismantleUIView(_ view: RemoteScreenView, coordinator: ()) {
        view.onTypingEnded = {}
        view.resignFirstResponder()
    }
}
