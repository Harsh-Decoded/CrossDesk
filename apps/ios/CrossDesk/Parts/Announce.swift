import UIKit

/// VoiceOver says a text, for news that appears without a touch. It waits until VoiceOver has said
/// what it is saying: otherwise the news would cut that off.
@MainActor
func announce(_ text: String) {
    let news = NSAttributedString(string: text, attributes: [.accessibilitySpeechQueueAnnouncement: true])
    UIAccessibility.post(notification: .announcement, argument: news)
}
