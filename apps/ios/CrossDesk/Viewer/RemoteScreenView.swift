import AVFoundation
import SwiftUI
import UIKit

/// Shows the remote screen and turns touches and keys into remote mouse and keyboard input.
/// Tap = left click, long press = right click, one-finger drag = left drag,
/// two-finger vertical drag = scroll.
final class RemoteScreenView: UIView, UIKeyInput {
    var send: (FfiInputEvent) -> Void = { _ in }
    var remoteSize = CGSize(width: 16, height: 9)
    var canControl = false

    private let videoLayer: AVSampleBufferDisplayLayer
    private var scrollCarry: CGFloat = 0
    private static let scrollStep: CGFloat = 40

    init(videoLayer: AVSampleBufferDisplayLayer) {
        self.videoLayer = videoLayer
        super.init(frame: .zero)
        backgroundColor = .black
        layer.addSublayer(videoLayer)
        addGestures()
        isAccessibilityElement = true
        accessibilityLabel = "Remote screen"
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        videoLayer.frame = bounds
    }

    private var picture: CGRect {
        RemoteGeometry.fit(view: bounds.size, picture: remoteSize)
    }

    private func move(to point: CGPoint) {
        let remote = RemoteGeometry.toRemote(point, in: picture)
        send(.pointer(x: remote.x, y: remote.y))
    }

    private func click(_ button: FfiMouseButton) {
        send(.button(button: button, pressed: true))
        send(.button(button: button, pressed: false))
    }

    // MARK: Touch

    private func addGestures() {
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
        addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(longPressed)))

        let drag = UIPanGestureRecognizer(target: self, action: #selector(dragged))
        drag.maximumNumberOfTouches = 1
        addGestureRecognizer(drag)

        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrolled))
        scroll.minimumNumberOfTouches = 2
        scroll.maximumNumberOfTouches = 2
        addGestureRecognizer(scroll)
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) {
        guard canControl else { return }
        move(to: gesture.location(in: self))
        click(.left)
    }

    @objc private func longPressed(_ gesture: UILongPressGestureRecognizer) {
        guard canControl, gesture.state == .began else { return }
        move(to: gesture.location(in: self))
        click(.right)
    }

    @objc private func dragged(_ gesture: UIPanGestureRecognizer) {
        guard canControl else { return }
        move(to: gesture.location(in: self))
        switch gesture.state {
        case .began:
            send(.button(button: .left, pressed: true))
        case .ended, .cancelled, .failed:
            send(.button(button: .left, pressed: false))
        default:
            break
        }
    }

    @objc private func scrolled(_ gesture: UIPanGestureRecognizer) {
        guard canControl else { return }
        if gesture.state == .began { scrollCarry = 0 }
        scrollCarry += gesture.translation(in: self).y
        gesture.setTranslation(.zero, in: self)
        while abs(scrollCarry) >= Self.scrollStep {
            // Fingers moving up scroll the page down, like on a touchpad.
            send(.wheel(dx: 0, dy: scrollCarry < 0 ? 1 : -1))
            scrollCarry += scrollCarry < 0 ? Self.scrollStep : -Self.scrollStep
        }
    }

    // MARK: Keyboard

    override var canBecomeFirstResponder: Bool { canControl }

    var hasText: Bool { false }

    // The remote computer handles spelling; iOS must not change what was typed.
    var autocorrectionType: UITextAutocorrectionType = .no
    var autocapitalizationType: UITextAutocapitalizationType = .none
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no
    var spellCheckingType: UITextSpellCheckingType = .no

    func insertText(_ text: String) {
        if text == "\n" {
            pressKey(28)
        } else {
            send(.text(text: text))
        }
    }

    func deleteBackward() {
        pressKey(14)
    }

    private func pressKey(_ evdev: UInt32) {
        send(.key(evdev: evdev, pressed: true))
        send(.key(evdev: evdev, pressed: false))
    }

    /// Hardware keys go as real key presses so shortcuts like Ctrl+C work on the remote side.
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unhandled = forwardKeys(presses, pressed: true)
        if !unhandled.isEmpty { super.pressesBegan(unhandled, with: event) }
    }

    override func pressesEnded(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unhandled = forwardKeys(presses, pressed: false)
        if !unhandled.isEmpty { super.pressesEnded(unhandled, with: event) }
    }

    override func pressesCancelled(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
        let unhandled = forwardKeys(presses, pressed: false)
        if !unhandled.isEmpty { super.pressesCancelled(unhandled, with: event) }
    }

    private func forwardKeys(_ presses: Set<UIPress>, pressed: Bool) -> Set<UIPress> {
        guard canControl else { return presses }
        return presses.filter { press in
            guard let usage = press.key?.keyCode.rawValue, let evdev = KeyMap.evdev(forHIDUsage: usage) else {
                return true
            }
            send(.key(evdev: evdev, pressed: pressed))
            return false
        }
    }
}

struct RemoteScreen: UIViewRepresentable {
    let model: AppModel
    let remoteSize: CGSize
    let canControl: Bool
    let keyboardVisible: Bool

    func makeUIView(context: Context) -> RemoteScreenView {
        let view = RemoteScreenView(videoLayer: model.renderer.layer)
        view.send = { [weak model] event in model?.send(event) }
        return view
    }

    func updateUIView(_ view: RemoteScreenView, context: Context) {
        view.remoteSize = remoteSize
        view.canControl = canControl
        if keyboardVisible && canControl {
            if !view.isFirstResponder { view.becomeFirstResponder() }
        } else if view.isFirstResponder {
            view.resignFirstResponder()
        }
    }

    static func dismantleUIView(_ view: RemoteScreenView, coordinator: ()) {
        view.resignFirstResponder()
    }
}
