import SwiftUI

@main
struct CrossDeskApp: App {
    private let startup = Startup.load()

    var body: some Scene {
        WindowGroup {
            switch startup {
            case .ready(let model, let browser):
                RootView(model: model, browser: browser)
            case .failed(let design, let text):
                StartProblem(design: design, text: text)
            }
        }
    }
}
