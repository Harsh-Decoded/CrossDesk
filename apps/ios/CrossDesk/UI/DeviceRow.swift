import SwiftUI

/// A device in a list: name and details, with its buttons on the right.
struct DeviceRow<Actions: View>: View {
    let name: String
    let detail: String
    @ViewBuilder let actions: () -> Actions

    var body: some View {
        HStack {
            VStack(alignment: .leading) {
                Text(name).fontWeight(.semibold).lineLimit(1)
                Text(detail).foregroundStyle(Palette.inkSoft)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            actions()
        }
        .padding(.vertical, 4)
    }
}

/// Same names the other apps show for each system.
func platformName(_ platform: String) -> String {
    switch platform {
    case "windows": return "Windows"
    case "linux": return "Linux"
    case "android": return "Android"
    case "ios": return "iOS"
    default: return "Unknown system"
    }
}

/// "5 minutes ago", in the phone's language.
func timeAgo(_ unixSeconds: UInt64) -> String {
    let date = Date(timeIntervalSince1970: TimeInterval(unixSeconds))
    return RelativeDateTimeFormatter().localizedString(for: date, relativeTo: Date())
}

/// Page heading used by every tab except Home.
struct PageTitle: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.title.bold())
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}
