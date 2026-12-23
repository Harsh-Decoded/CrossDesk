import SwiftUI

/// The tools of a session, in a row below the picture or in a column beside it.
struct SessionTools: View {
    @ObservedObject var live: LiveSession
    @ObservedObject var input: RemoteInputController
    /// Beside the picture there is less room.
    let isSlim: Bool

    var body: some View {
        ForEach(live.tools, id: \.self) { tool in
            button(tool)
        }
    }

    @ViewBuilder private func button(_ tool: SessionTool) -> some View {
        switch tool {
        case .mode:
            ToolButton(name: input.mode.name, icon: .mouse, isSlim: isSlim, action: live.swapMode)
        case .keyboard:
            ToolButton(name: "Keyboard", icon: .keys, isSlim: isSlim) { live.isTyping.toggle() }
                .accessibilityAddTraits(live.isTyping ? .isSelected : [])
        case .keys:
            ToolButton(
                name: "Keys", icon: .special, isSlim: isSlim, ground: live.showsKeys ? \.picked : nil,
                action: live.flipKeys
            )
            .accessibilityAddTraits(live.showsKeys ? .isSelected : [])
        case .zoom:
            if input.isZoomed {
                ToolButton(name: "Fit", icon: .small, isSlim: isSlim, action: input.fit)
            } else {
                ToolButton(name: "Zoom in", icon: .full, isSlim: isSlim, action: input.zoomIn)
            }
        case .more:
            ToolButton(name: "More", icon: .more, isSlim: isSlim, stroke: 2.8, action: live.openMore)
        }
    }
}

/// Back, Home and Recent, which a phone has below its screen.
struct PhoneButtons: View {
    let live: LiveSession
    let isSlim: Bool

    var body: some View {
        ForEach(live.remote.buttons, id: \.id) { button in
            ToolButton(name: button.label, icon: icon(of: button), isSlim: isSlim) { live.press(button) }
        }
    }

    private func icon(of button: KeyAction) -> IconName {
        switch button.id {
        case "back": return .back
        case "home": return .home
        default: return .recent
        }
    }
}

/// The tools beside the picture. All of them get the same height, and they scroll if there are too
/// many.
struct SideTools: View {
    @ObservedObject var live: LiveSession
    @ObservedObject var input: RemoteInputController
    @Environment(\.style) private var style

    var body: some View {
        ViewThatFits(in: .vertical) {
            column
            ScrollView(showsIndicators: false) { column }
        }
        .frame(width: 88)
        .foregroundColor(style.frameColor(\.ink))
        .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Session tools")
    }

    private var column: some View {
        VStack(spacing: 2) {
            ToolButton(
                name: "Disconnect", icon: .close, isSlim: true, ground: \.main, ink: \.onMain, action: live.disconnect
            )
            if live.canControl { PhoneButtons(live: live, isSlim: true) }
            SessionTools(live: live, input: input, isSlim: true)
        }
        .padding(6)
    }
}

/// One tool: always an icon with its name below it.
private struct ToolButton: View {
    let name: String
    let icon: IconName
    let isSlim: Bool
    var stroke: CGFloat = 1.5
    var ground: KeyPath<FrameRoles, ArgbColor>?
    var ink: KeyPath<FrameRoles, ArgbColor> = \.ink
    let action: () -> Void
    @Environment(\.style) private var style

    var body: some View {
        Button(action: action) {
            VStack(spacing: isSlim ? 2 : 4) {
                Icon(name: icon, size: isSlim ? 20 : 22, stroke: stroke)
                Text(name).lineLimit(1).minimumScaleFactor(0.7).textStyle(.tiny)
            }
            .padding(.vertical, isSlim ? 2 : 6)
            .padding(.horizontal, 2)
            .frame(maxWidth: .infinity, minHeight: isSlim ? 44 : 56, maxHeight: isSlim ? .infinity : nil)
            .foregroundColor(style.frameColor(ink))
            .background(ground.map(style.frameColor) ?? .clear)
            .clipShape(RoundedRectangle(cornerRadius: style.round))
        }
        .buttonStyle(Pressable())
        // Five names have to fit in one row. Very large text shows the name when it is held.
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
        .accessibilityShowsLargeContentViewer { Text(name) }
    }
}
