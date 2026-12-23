import SwiftUI
import UIKit

/// The first page: the field to reach a device, and the devices that are known.
struct HomePage: View {
    @ObservedObject var model: AppModel
    @Environment(\.style) private var style

    private static let firstStart = "Computers you connect to stay here. "
        + "Others on your network show up by themselves."

    private var look: Look { model.design.look }
    private var words: Words { model.design.words }

    var body: some View {
        VStack(spacing: 0) {
            header
            PageScroll {
                if look.canConnect { devices }
                if let help = look.help { HelpLine(text: help) }
            }
            .scrollDismissesKeyboard(.immediately)
        }
        .background(style.color(\.page), ignoresSafeAreaEdges: .all)
    }

    private var header: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                CompanyMark()
                    .frame(maxWidth: .infinity, alignment: .leading)
                IconButton(icon: .sliders, name: "Settings", action: model.openSettings)
            }
            .padding(.leading, 16)
            .padding(.bottom, 8)
            if look.canConnect {
                ConnectField(text: $model.search.text, onConnect: model.connectToTyped)
            }
        }
        .padding(.bottom, 12)
        .pageWidth()
        .foregroundColor(style.frameColor(\.ink))
        .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
    }

    @ViewBuilder private var devices: some View {
        let list = model.overview.devices
        let near = list.near.filter(model.search.matches)
        let saved = list.saved.filter(model.search.matches)
        let isTyped = !model.search.typed.isEmpty

        if let problem = model.search.problem {
            ProblemLine(text: problem).padding(.horizontal, 16)
        }
        if !model.search.sameName.isEmpty { PageNote(text: words.severalFound) }
        if model.isNetworkRefused { NetworkRefused(notice: model.design.networkRefused) }
        if !near.isEmpty { group("On your network", near) }
        if !saved.isEmpty { group("Saved", saved) }
        if isTyped && near.isEmpty && saved.isEmpty { PageNote(text: words.nothingFound) }
        let isFirstStart = !(list.near + list.saved).contains(where: \.saved)
        // Nobody shows up by themselves as long as iOS refuses.
        if !isTyped && isFirstStart && !model.isNetworkRefused { PageNote(text: Self.firstStart) }
    }

    private func group(_ title: String, _ devices: [Device]) -> some View {
        PageSection(title: title) {
            VStack(spacing: 0) {
                ForEach(devices, id: \.id) { device in
                    DeviceRow(device: device) { model.open(device) }
                }
            }
            .padding(.vertical, 4)
            .background(style.color(\.card))
            .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
    }
}

/// Only the person can allow the local network, in the settings of the phone.
private struct NetworkRefused: View {
    let notice: Notice

    var body: some View {
        Rows {
            Row { RowWords(title: notice.title, hint: notice.text) }
            if let action = notice.action, let settings = URL(string: UIApplication.openSettingsURLString) {
                LinkRow(title: action, destination: settings)
            }
        }
    }
}

private struct DeviceRow: View {
    let device: Device
    let onOpen: () -> Void
    @Environment(\.style) private var style

    var body: some View {
        Button(action: onOpen) {
            Row(minHeight: 60) {
                DevicePicture(platform: device.platform, isLit: device.near, size: 36)
                RowWords(title: device.name, hint: device.system)
                Text(device.when).textStyle(.small).foregroundColor(style.color(\.muted))
            }
        }
        .buttonStyle(Pressable())
    }
}

/// Whom to ask in this company.
private struct HelpLine: View {
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Icon(name: .help, size: 22)
            Text(text).textStyle(.body)
        }
        .padding(.horizontal, 16)
    }
}
