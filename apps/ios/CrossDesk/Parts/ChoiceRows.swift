import SwiftUI

/// One of several choices, with a line that says what it means.
struct RadioRow: View {
    let title: String
    let hint: String
    let isChosen: Bool
    let onChoose: () -> Void
    @Environment(\.style) private var style

    var body: some View {
        Button(action: onChoose) {
            Row {
                RowWords(title: title, hint: hint)
                Circle()
                    .strokeBorder(style.color(isChosen ? \.fill : \.muted), lineWidth: 1)
                    .overlay {
                        if isChosen { Circle().fill(style.color(\.fill)).padding(4) }
                    }
                    .frame(width: 22, height: 22)
            }
        }
        .buttonStyle(Pressable())
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

/// A row with a switch.
struct SwitchRow: View {
    let title: String
    let isOn: Bool
    let onFlip: @MainActor (Bool) -> Void

    var body: some View {
        Toggle(isOn: Binding(get: { isOn }, set: onFlip)) { RowWords(title: title) }
            .toggleStyle(DesignSwitch())
    }
}

private struct DesignSwitch: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button {
            configuration.isOn.toggle()
        } label: {
            Row(minHeight: 60, trailing: 12) {
                configuration.label
                Track(isOn: configuration.isOn)
            }
        }
        .buttonStyle(Pressable())
    }

    private struct Track: View {
        let isOn: Bool
        @Environment(\.style) private var style

        var body: some View {
            Capsule()
                .fill(style.color(isOn ? \.lit : \.track))
                .frame(width: 46, height: 26)
                .overlay(alignment: isOn ? .trailing : .leading) {
                    Circle().fill(style.color(isOn ? \.onLit : \.knob)).padding(2)
                }
        }
    }
}

/// A row with a list that opens when it is touched.
struct DropDownRow: View {
    let title: String
    let choices: [Choice]
    /// The ID of the choice.
    let chosen: String
    let onChoose: @MainActor (String) -> Void

    var body: some View {
        Row {
            Text(title)
                .textStyle(.body)
                .fixedSize()
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityHidden(true)
            // The chosen word gets all the room that the title leaves.
            DropDown(name: title, choices: choices, chosen: chosen, onChoose: onChoose)
                .layoutPriority(1)
        }
    }
}

/// The button of the list, with the chosen word on it.
private struct DropDown: View {
    /// What is chosen here, for VoiceOver.
    let name: String
    let choices: [Choice]
    let chosen: String
    let onChoose: @MainActor (String) -> Void
    @Environment(\.style) private var style

    var body: some View {
        let label = choices.first { $0.id == chosen }?.label ?? ""
        Menu {
            Picker(name, selection: Binding(get: { chosen }, set: onChoose)) {
                ForEach(choices, id: \.id) { choice in
                    Text(choice.label).tag(choice.id)
                }
            }
        } label: {
            HStack(spacing: 10) {
                Text(label).lineLimit(1).textStyle(.body)
                Icon(name: .down, size: 14)
            }
            .padding(.vertical, 4)
            .padding(.leading, 14)
            .padding(.trailing, 10)
            .frame(minHeight: 44)
            .foregroundColor(style.color(\.ink))
            .background(style.color(\.button))
            .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
        .accessibilityLabel(name)
        .accessibilityValue(label)
    }
}
