import SwiftUI

struct SessionView: View {
    @ObservedObject var model: AppModel
    let info: FfiSessionInfo
    let permissions: FfiPermissions
    @State private var keyboardVisible = false

    private var remoteSize: CGSize {
        let monitor = info.monitors.first(where: \.primary) ?? info.monitors.first
        guard let monitor else { return CGSize(width: 16, height: 9) }
        return CGSize(width: Int(monitor.width), height: Int(monitor.height))
    }

    var body: some View {
        VStack(spacing: 0) {
            toolbar
            RemoteScreen(
                model: model,
                remoteSize: remoteSize,
                canControl: permissions.controlInput,
                keyboardVisible: keyboardVisible
            )
            .ignoresSafeArea(.container, edges: .bottom)
        }
        .background(Color.black)
        .onAppear { model.requestKeyframe() }
        .onDisappear { model.renderer.reset() }
    }

    private var toolbar: some View {
        HStack {
            VStack(alignment: .leading) {
                Text(info.host.name).fontWeight(.bold)
                Text("Code \(info.shortAuthCode)")
            }
            .accessibilityElement(children: .combine)
            Spacer()
            if permissions.controlInput {
                Button(keyboardVisible ? "Hide keyboard" : "Keyboard") { keyboardVisible.toggle() }
            }
            Button("Disconnect", action: model.disconnect)
        }
        .foregroundStyle(Palette.ink)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(Palette.live)
    }
}
