import SwiftUI

/// A connection over the pages: a message, or the screen of the other device.
struct SessionView: View {
    @ObservedObject var session: SessionModel
    let window: WindowShape
    let onForget: (String) throws -> Void
    let onClose: () -> Void

    var body: some View {
        switch session.stage {
        case .note(let note):
            NotePage(
                note: note, target: session.target, onConnect: session.connect, onForget: onForget, onClose: onClose
            )
        case .live(let live):
            LivePage(live: live, input: live.input, window: window)
        }
    }
}
