import SwiftUI
import UIKit

/// The settings of an iPhone. Every change works at once.
struct SettingsPage: View {
    @ObservedObject var model: AppModel
    @AppStorage(InputMode.storageKey) private var mode = InputMode.mouse
    @State private var problem: String?

    var body: some View {
        PageLayout(title: "Settings", onBack: model.goBack) {
            PageSection(title: "Controlling a computer") {
                Rows {
                    RadioRow(
                        title: InputMode.mouse.name, hint: "Drag to move the pointer, tap to click",
                        isChosen: mode == .mouse
                    ) { mode = .mouse }
                    RadioRow(
                        title: InputMode.touch.name, hint: "Tap exactly where you want to click",
                        isChosen: mode == .touch
                    ) { mode = .touch }
                }
            }
            PageSection(title: "Appearance") {
                Rows {
                    DropDownRow(
                        title: "Theme", choices: model.design.words.themes,
                        chosen: model.overview.settings.theme.id, onChoose: pickTheme
                    )
                    if let problem { Row { ProblemLine(text: problem) } }
                }
            }
            PageSection(title: "About") {
                Rows {
                    Row { RowWords(title: model.design.look.company, hint: about) }
                    if let privacyPage { PrivacyRow(page: privacyPage) }
                }
            }
        }
    }

    /// What cannot be saved stays as it was, and says so.
    private func pickTheme(_ id: String) {
        guard let theme = Theme.all.first(where: { $0.id == id }) else { return }
        do {
            try model.useTheme(theme)
            problem = nil
        } catch {
            problem = problemText(error)
        }
    }

    private var about: String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        // "iPhone" or "iPad"
        let device = UIDevice.current.model
        return "Version \(version). On an \(device) you can connect to others, but not share this screen."
    }

    /// The brand file may leave out "https://".
    private var privacyPage: URL? {
        model.design.look.privacy.flatMap { URL(string: $0.contains("://") ? $0 : "https://\($0)") }
    }
}

private struct PrivacyRow: View {
    let page: URL
    @Environment(\.style) private var style

    var body: some View {
        Link(destination: page) {
            Row {
                RowWords(title: "Privacy policy")
                Icon(name: .right, size: 18, stroke: 1.6)
                    .foregroundColor(style.color(\.muted))
                    .padding(.leading, -6)
                    .padding(.trailing, -4)
            }
        }
        .buttonStyle(Pressable())
    }
}
