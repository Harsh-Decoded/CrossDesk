import SwiftUI
import UIKit

/// Same layout as the desktop home page: this device, connect to another, recent devices.
struct HomeView: View {
    @ObservedObject var model: AppModel
    @State private var address = ""
    @State private var password = ""

    private var busy: Bool { model.state != .idle }
    private var canConnect: Bool { !busy && !address.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                deviceCard
                connectCard
                recentCard
            }
            .padding(16)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .background(Palette.paper.ignoresSafeArea())
        .overlay { if busy { ConnectingOverlay(state: model.state, onCancel: model.disconnect) } }
    }

    private var deviceCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Allow remote control").font(.headline)
            Text("Your ID").foregroundStyle(Palette.inkSoft)
            HStack {
                Text(model.device.deviceId)
                    .font(.system(size: 34, weight: .black))
                    .minimumScaleFactor(0.4)
                    .lineLimit(1)
                    .accessibilityLabel("Device ID \(model.device.deviceId.replacingOccurrences(of: "-", with: " "))")
                Spacer()
                Button {
                    UIPasteboard.general.string = model.device.deviceId
                } label: {
                    Image(systemName: "doc.on.doc")
                }
                .accessibilityLabel("Copy device ID")
            }
            Text("\(model.device.name), \(platformName(model.device.platform))").fontWeight(.semibold)
            Text("iPhone and iPad can view and control other devices. Sharing this screen is not possible on iOS.")
                .foregroundStyle(Palette.inkSoft)
        }
        .panel()
    }

    private var connectCard: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Control a remote device").font(.headline)
            TextField("Device ID or address", text: $address)
                .font(.title3.weight(.semibold))
                .textFieldStyle(.roundedBorder)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            SecureField("Password (optional)", text: $password)
                .textFieldStyle(.roundedBorder)
                .submitLabel(.go)
                .onSubmit { if canConnect { connect() } }
            Text("Without a password, the other person is asked to allow it. Devices they trust connect at once.")
                .font(.footnote)
                .foregroundStyle(Palette.inkSoft)
            Button(action: connect) {
                Text("Connect").frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .disabled(!canConnect)
        }
        .panel()
    }

    private var recentCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Recent").font(.headline)
            if model.saved.isEmpty {
                Text("Devices you connect to appear here.").foregroundStyle(Palette.inkSoft)
            }
            ForEach(model.saved.prefix(Self.recentShown), id: \.fingerprint) { host in
                let detail = "\(platformName(host.platform)) · \(timeAgo(host.lastConnectedUnix))"
                DeviceRow(name: host.name, detail: detail) {
                    Button("Connect") { model.connect(address: host.address) }
                        .buttonStyle(.bordered)
                        .disabled(busy)
                }
            }
        }
        .panel()
    }

    private func connect() {
        model.connect(address: address.trimmingCharacters(in: .whitespaces), password: password)
        password = ""
    }

    private static let recentShown = 5
}

struct ConnectingOverlay: View {
    let state: ViewerState
    let onCancel: () -> Void

    private var text: String {
        switch state {
        case .connecting(let address):
            return "Connecting to \(address)…"
        case .awaiting(_, let code):
            return "Waiting for the other person to allow it. Check that their screen shows code \(code)."
        default:
            return ""
        }
    }

    var body: some View {
        ZStack {
            Color.black.opacity(0.45).ignoresSafeArea()
            VStack(alignment: .leading, spacing: 16) {
                Text("Connecting").font(.headline)
                Text(text)
                Button("Cancel", action: onCancel)
            }
            .panel()
            .padding(32)
        }
    }
}
