import SwiftUI
import UIKit

/// Full-screen remote session: picture, icon toolbar, cursor and extra keys.
struct SessionView: View {
    @ObservedObject var model: AppModel
    let info: FfiSessionInfo
    let permissions: FfiPermissions
    @AppStorage(InputMode.storageKey) private var inputMode = InputMode.mouse
    @StateObject private var keys: SpecialKeys
    @State private var controller: RemoteInputController
    @State private var keyboardVisible = false
    @State private var extraKeysVisible = false
    @State private var monitorId: UInt32?

    init(model: AppModel, info: FfiSessionInfo, permissions: FfiPermissions) {
        self.model = model
        self.info = info
        self.permissions = permissions
        let send: (FfiInputEvent) -> Void = { [weak model] event in model?.send(event) }
        _keys = StateObject(wrappedValue: SpecialKeys(send: send))
        _controller = State(initialValue: RemoteInputController(mode: InputMode.saved, send: send))
        _monitorId = State(initialValue: (info.monitors.first(where: \.primary) ?? info.monitors.first)?.id)
    }

    private var phone: Bool { KeyMap.isPhone(info.host.platform) }

    private var remoteSize: CGSize {
        guard let monitor = info.monitors.first(where: { $0.id == monitorId }) else {
            return CGSize(width: 16, height: 9)
        }
        return CGSize(width: Int(monitor.width), height: Int(monitor.height))
    }

    var body: some View {
        VStack(spacing: 0) {
            toolbar
            RemoteScreen(
                model: model,
                controller: controller,
                keys: keys,
                remoteSize: remoteSize,
                canControl: permissions.controlInput,
                keyboardVisible: keyboardVisible
            )
            if permissions.controlInput && phone {
                PhoneNavBar { keys.pressTogether($0.evdevs) }
            } else if permissions.controlInput && extraKeysVisible {
                ExtraKeysBar(keys: keys)
            }
        }
        .background(Color.black)
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
        .onAppear { model.requestKeyframe() }
        .onDisappear { model.renderer.reset() }
        // The keyboard can also be closed without the toolbar button; the button must follow.
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            keyboardVisible = false
        }
    }

    private var toolbar: some View {
        HStack(spacing: 2) {
            VStack(alignment: .leading) {
                Text(info.host.name).fontWeight(.bold).lineLimit(1)
                Text((permissions.controlInput ? "" : "View only · ") + info.shortAuthCode)
                    .font(.caption)
                    .lineLimit(1)
                    .foregroundStyle(Palette.onToolbarSoft)
            }
            .accessibilityElement(children: .combine)
            Spacer()
            if permissions.controlInput {
                ToolbarButton(
                    symbol: inputMode == .mouse ? "cursorarrow" : "hand.tap",
                    label: inputMode == .mouse ? "Mouse mode. Tap for touch mode" : "Touch mode. Tap for mouse mode"
                ) {
                    inputMode = inputMode == .mouse ? .touch : .mouse
                    controller.setMode(inputMode)
                }
                ToolbarButton(symbol: "keyboard", label: "Keyboard", active: keyboardVisible) {
                    keyboardVisible.toggle()
                }
                // Ctrl, Alt, F-keys... mean nothing to a phone; it gets its own buttons instead.
                if !phone {
                    ToolbarButton(symbol: "command", label: "Extra keys", active: extraKeysVisible) {
                        extraKeysVisible.toggle()
                    }
                }
            }
            ToolbarButton(symbol: "arrow.down.right.and.arrow.up.left", label: "Fit to screen") {
                controller.resetZoom()
            }
            moreMenu
            ToolbarButton(symbol: "power", label: "Disconnect", tint: Palette.danger, action: model.disconnect)
        }
        .foregroundStyle(Palette.onToolbar)
        .padding(.horizontal, 12)
        .padding(.vertical, 4)
        .background(Palette.toolbar)
    }

    private var moreMenu: some View {
        Menu {
            if permissions.controlInput {
                ForEach(phone ? KeyMap.phoneActions : KeyMap.shortcuts, id: \.self) { shortcut in
                    Button(shortcut.label) { keys.pressTogether(shortcut.evdevs) }
                }
            }
            if permissions.clipboard {
                let sharing = Binding(get: { model.clipboardSync }, set: { model.setClipboardSync($0) })
                Toggle("Share the clipboard", isOn: sharing)
            }
            if info.monitors.count > 1 {
                Section("Screen") {
                    ForEach(info.monitors, id: \.id) { monitor in
                        Button("\(monitor.name) (\(monitor.width)×\(monitor.height))") {
                            monitorId = monitor.id
                            model.selectMonitor(monitor.id)
                        }
                    }
                }
            }
        } label: {
            Image(systemName: "ellipsis.circle").frame(width: 40, height: 40)
        }
        .accessibilityLabel("More")
    }
}

/// Back, Home and Recent apps of the remote phone, where its own navigation bar would be.
private struct PhoneNavBar: View {
    let onPress: (Shortcut) -> Void

    private struct NavButton: Hashable {
        let symbol: String
        let shortcut: Shortcut
    }

    private let buttons = [
        NavButton(symbol: "chevron.backward", shortcut: KeyMap.phoneBack),
        NavButton(symbol: "circle", shortcut: KeyMap.phoneHome),
        NavButton(symbol: "square", shortcut: KeyMap.phoneRecentApps)
    ]

    var body: some View {
        HStack {
            ForEach(buttons, id: \.self) { button in
                ToolbarButton(symbol: button.symbol, label: button.shortcut.label) { onPress(button.shortcut) }
                    .frame(maxWidth: .infinity)
            }
        }
        .background(Palette.toolbar)
    }
}

private struct ToolbarButton: View {
    let symbol: String
    let label: String
    var active = false
    var tint: Color?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .foregroundStyle(tint ?? (active ? Palette.live : Palette.onToolbar))
                .frame(width: 40, height: 40)
        }
        .accessibilityLabel(label)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

/// Keys a phone keyboard lacks: Ctrl, Alt, Shift, Win (tap to hold), Esc, Tab, arrows, F1–F12...
private struct ExtraKeysBar: View {
    @ObservedObject var keys: SpecialKeys

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(ModifierKey.allCases, id: \.self) { modifier in
                    KeyChip(label: modifier.rawValue, selected: keys.held.contains(modifier)) {
                        keys.toggle(modifier)
                    }
                }
                ForEach(KeyMap.extraKeys, id: \.self) { key in
                    KeyChip(label: key.label, selected: false) { keys.press(key.evdev) }
                }
            }
            .padding(8)
        }
        .background(Palette.toolbar)
    }
}

private struct KeyChip: View {
    let label: String
    let selected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(label)
                .font(.callout.weight(.semibold))
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .foregroundStyle(selected ? Palette.onLive : Palette.onToolbar)
                .background(
                    selected ? Palette.live : Color.white.opacity(0.08),
                    in: RoundedRectangle(cornerRadius: 8)
                )
        }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
