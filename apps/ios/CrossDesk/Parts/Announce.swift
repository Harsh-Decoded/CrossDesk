import UIKit

/// VoiceOver says a text, for news that appears without a touch.
@MainActor
func announce(_ text: String) {
    UIAccessibility.post(notification: .announcement, argument: text)
}
