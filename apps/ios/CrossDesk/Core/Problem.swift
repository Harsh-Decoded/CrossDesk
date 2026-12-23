import Foundation

/// What to tell a person about an error. The core already writes its errors for people.
func problemText(_ error: Error) -> String {
    switch error as? FfiError {
    case .Invalid(let message), .Failed(let message):
        return message
    case nil:
        return error.localizedDescription
    }
}
