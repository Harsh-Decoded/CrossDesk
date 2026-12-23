import SwiftUI

/// Another device: what it is, how to reach it, and how to forget it.
struct DevicePage: View {
    @ObservedObject var model: AppModel
    let device: Device

    @Environment(\.style) private var style
    @State private var isForgetting = false

    var body: some View {
        PageLayout(title: device.name, onBack: model.goBack) {
            HStack(spacing: 16) {
                DevicePicture(platform: device.platform, isLit: device.near, size: 44, isOnPage: true)
                Text(device.about).textStyle(.body).foregroundColor(style.color(\.pageMuted))
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 4)
            ActionButton(title: "Connect", kind: .main) { model.connect(to: device) }
            Rows {
                Row {
                    RowWords(title: "ID", hint: device.id)
                    CopyButton(text: device.id, what: "its ID")
                }
                Row {
                    RowWords(title: "Address", hint: device.address)
                    CopyButton(text: device.address, what: "its address")
                }
                Row {
                    RowWords(title: "You last connected")
                    RowValue(text: device.last)
                }
            }
            if device.saved {
                ActionButton(title: "Forget this device…", kind: .danger) { isForgetting = true }
            }
        }
        .disabled(isForgetting)
        .overlay {
            if isForgetting {
                ForgetSheet(
                    name: device.name, onForget: { try model.forget(device.id) }, onForgotten: model.goBack,
                    onCancel: { isForgetting = false }
                )
            }
        }
    }
}
