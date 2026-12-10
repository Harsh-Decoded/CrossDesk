import SwiftUI

@main
struct CrossDeskApp: App {
    private let startup = Startup.load()

    var body: some Scene {
        WindowGroup {
            switch startup {
            case .ready(let model):
                RootView(model: model)
            case .failed(let message):
                StartupErrorView(message: message)
            }
        }
    }
}

enum Startup {
    case ready(AppModel)
    case failed(String)

    @MainActor
    static func load() -> Startup {
        do {
            return .ready(try AppModel())
        } catch {
            return .failed(readableMessage(error))
        }
    }
}

/// Messages from the core are already written for people; other errors get a plain fallback.
func readableMessage(_ error: Error) -> String {
    if let ffiError = error as? FfiError {
        switch ffiError {
        case .Invalid(let message), .Failed(let message), .Cancelled(let message):
            return message
        }
    }
    return error.localizedDescription
}
