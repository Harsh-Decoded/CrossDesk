import SwiftUI

struct RootView: View {
    @ObservedObject var model: AppModel

    var body: some View {
        Group {
            if case .live(let info, let permissions) = model.state {
                SessionView(model: model, info: info, permissions: permissions)
            } else {
                HomeView(model: model)
            }
        }
        .tint(Palette.ink)
        .alert(
            "CrossDesk",
            isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } }),
            actions: { Button("OK") { model.message = nil } },
            message: { Text(model.message ?? "") }
        )
    }
}

struct StartupErrorView: View {
    let message: String

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("CrossDesk could not start").font(.title2.bold())
            Text(message)
            Text("Restart the app. If this keeps happening, reinstall CrossDesk.").foregroundStyle(Palette.inkSoft)
        }
        .padding(24)
    }
}
