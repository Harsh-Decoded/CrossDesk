import SwiftUI

struct SettingsView: View {
    @AppStorage(ThemeChoice.storageKey) private var theme = ThemeChoice.system
    @AppStorage(InputMode.storageKey) private var inputMode = InputMode.mouse

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    var body: some View {
        NavigationStack {
            Form {
                Section("Appearance") {
                    Picker("Theme", selection: $theme) {
                        ForEach(ThemeChoice.allCases, id: \.self) { Text($0.label).tag($0) }
                    }
                    .pickerStyle(.segmented)
                }
                Section {
                    Picker("Control with", selection: $inputMode) {
                        Text("Mouse").tag(InputMode.mouse)
                        Text("Touch").tag(InputMode.touch)
                    }
                    .pickerStyle(.segmented)
                } header: {
                    Text("Controlling a computer")
                } footer: {
                    Text("Mouse: drag to move the pointer, tap to click. Touch: tap exactly where you want to click.")
                }
                Section("About") {
                    Text("CrossDesk \(version)")
                    Text("iPhone and iPad can view and control other devices. Sharing this screen is not possible.")
                        .foregroundStyle(Palette.inkSoft)
                }
            }
            .navigationTitle("Settings")
        }
    }
}
