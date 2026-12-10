import SwiftUI

/// Devices on the network and devices connected to before.
struct DevicesView: View {
    @ObservedObject var model: AppModel

    private var busy: Bool { model.state != .idle }

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                PageTitle(text: "Devices")
                nearbyCard
                rememberedCard
            }
            .padding(16)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .background(Palette.paper.ignoresSafeArea())
        .overlay { if busy { ConnectingOverlay(state: model.state, onCancel: model.disconnect) } }
    }

    private var nearbyCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("On your network").font(.headline)
            if model.nearby.isEmpty {
                Text("No other CrossDesk devices found on this network yet.").foregroundStyle(Palette.inkSoft)
            }
            ForEach(model.nearby) { host in
                DeviceRow(name: host.name, detail: host.deviceId ?? host.address) {
                    Button("Connect") { model.connect(address: host.deviceId ?? host.address) }
                        .buttonStyle(.bordered)
                        .disabled(busy)
                }
            }
        }
        .panel()
    }

    private var rememberedCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Remembered").font(.headline)
            Text("Devices this phone connected to. CrossDesk warns you if one of them changes identity.")
                .font(.footnote)
                .foregroundStyle(Palette.inkSoft)
            if model.saved.isEmpty {
                Text("Devices you connect to appear here.").foregroundStyle(Palette.inkSoft)
            }
            ForEach(model.saved, id: \.fingerprint) { host in
                DeviceRow(name: host.name, detail: "\(host.deviceId) · \(timeAgo(host.lastConnectedUnix))") {
                    Button("Forget") { model.forget(host) }
                    Button("Connect") { model.connect(address: host.address) }
                        .buttonStyle(.bordered)
                        .disabled(busy)
                }
            }
        }
        .panel()
    }
}
