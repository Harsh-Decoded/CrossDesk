import SwiftUI

struct HomeView: View {
    @ObservedObject var model: AppModel
    @State private var address = ""
    @State private var method = FfiAuthMethod.attended
    @State private var password = ""

    private var busy: Bool { model.state != .idle }

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                deviceCard
                connectCard
                nearbyCard
                recentCard
            }
            .padding(16)
        }
        .background(Palette.paper.ignoresSafeArea())
        .overlay { if busy { ConnectingOverlay(state: model.state, onCancel: model.disconnect) } }
    }

    private var deviceCard: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Your ID").font(.headline)
            Text(model.device.deviceId)
                .font(.system(size: 40, weight: .black))
                .minimumScaleFactor(0.5)
                .lineLimit(1)
                .accessibilityLabel("Device ID \(model.device.deviceId.replacingOccurrences(of: "-", with: " "))")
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
            Picker("How to sign in", selection: $method) {
                Text("Ask").tag(FfiAuthMethod.attended)
                Text("Password").tag(FfiAuthMethod.password)
                Text("Trusted").tag(FfiAuthMethod.trustedDevice)
            }
            .pickerStyle(.segmented)
            if method == .password {
                SecureField("Password of the other device", text: $password)
                    .textFieldStyle(.roundedBorder)
            }
            Button("Connect") {
                let trimmed = address.trimmingCharacters(in: .whitespaces)
                model.connect(address: trimmed, method: method, password: method == .password ? password : nil)
            }
            .buttonStyle(.borderedProminent)
            .frame(maxWidth: .infinity)
            .disabled(busy || address.trimmingCharacters(in: .whitespaces).isEmpty)
        }
        .panel()
    }

    private var nearbyCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("On your network").font(.headline)
            if model.nearby.isEmpty {
                Text("No other CrossDesk devices found yet.").foregroundStyle(Palette.inkSoft)
            }
            ForEach(model.nearby) { host in
                DeviceRow(name: host.name, detail: host.deviceId ?? host.address) {
                    address = host.deviceId ?? host.address
                }
            }
        }
        .panel()
    }

    private var recentCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Recent").font(.headline)
            if model.saved.isEmpty {
                Text("Devices you connect to appear here.").foregroundStyle(Palette.inkSoft)
            }
            ForEach(model.saved, id: \.fingerprint) { host in
                HStack {
                    DeviceRow(name: host.name, detail: host.deviceId) {
                        address = host.deviceId
                        method = .trustedDevice
                    }
                    Button("Forget") { model.forget(host) }
                }
            }
        }
        .panel()
    }
}

private struct DeviceRow: View {
    let name: String
    let detail: String
    let onSelect: () -> Void

    var body: some View {
        Button(action: onSelect) {
            VStack(alignment: .leading) {
                Text(name).fontWeight(.semibold).foregroundStyle(Palette.ink)
                Text(detail).foregroundStyle(Palette.inkSoft)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.vertical, 6)
        }
        .buttonStyle(.plain)
    }
}

private struct ConnectingOverlay: View {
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
