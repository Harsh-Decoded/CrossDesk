import SwiftUI

/// What is needed less often: key combinations, the clipboard, the quality and the screen.
struct MoreSheet: View {
    @ObservedObject var live: LiveSession
    let isSideways: Bool
    @Environment(\.style) private var style

    var body: some View {
        Sheet(onClose: live.closeMore) {
            // Sideways there is no header that says which device this is.
            if isSideways { SheetTitle(title: live.remote.name, text: live.codeText) }
            if live.canControl && !live.remote.keys.isEmpty { keys }
            options
            ActionButton(title: "Done", action: live.closeMore)
                .keyboardShortcut(.cancelAction)
        }
    }

    private var keys: some View {
        VStack(spacing: 0) {
            ForEach(live.remote.keys, id: \.id) { action in
                Button {
                    live.press(action)
                    live.closeMore()
                } label: {
                    HStack(spacing: 12) {
                        Text(action.label).textStyle(.body)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        Text(action.keys).textStyle(.small).foregroundColor(style.color(\.muted))
                    }
                    .padding(.horizontal, 4)
                    .padding(.vertical, 6)
                    .frame(minHeight: 44)
                }
                .buttonStyle(Pressable())
            }
        }
    }

    private var options: some View {
        Rows {
            if live.rights.hear { sound }
            if live.rights.clipboard {
                SwitchRow(
                    title: style.design.words.mayClipboard, isOn: live.sharesClipboard,
                    onFlip: live.shareClipboard
                )
            }
            DropDownRow(
                title: "Quality", choices: style.design.words.qualities, chosen: live.quality.id,
                onChoose: pickQuality
            )
            // A choice needs at least two.
            if live.remote.screens.count > 1 {
                DropDownRow(
                    title: "Screen", choices: screens, chosen: live.screenId.map(String.init) ?? "",
                    onChoose: pickScreen
                )
            }
            // Who only watches needs the other pointer to follow what happens.
            if live.canControl, let showsPointer = live.showsPointer {
                SwitchRow(
                    title: "Show the other mouse pointer", isOn: showsPointer, onFlip: live.showPointer
                )
            }
        }
    }

    /// Without a switch while there is no sound: nobody here can change that.
    @ViewBuilder private var sound: some View {
        if live.hearsSound, let reason = live.noSound {
            Row {
                RowWords(title: "Sound", hint: reason)
                RowValue(text: "None")
            }
        } else {
            SwitchRow(title: "Sound", isOn: live.hearsSound, onFlip: live.hearSound)
        }
    }

    private var screens: [Choice] {
        live.remote.screens.map { Choice(id: String($0.id), label: $0.label) }
    }

    private func pickQuality(_ id: String) {
        if let quality = Quality.all.first(where: { $0.id == id }) { live.pick(quality) }
    }

    private func pickScreen(_ id: String) {
        if let screen = UInt32(id) { live.pickScreen(screen) }
    }
}
