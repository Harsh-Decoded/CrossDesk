import AVFoundation
import SwiftUI
import UIKit

/// Shows the remote screen and turns touches and keys into remote mouse and keyboard input.
/// What each gesture means is decided by `RemoteInputController`.
final class RemoteScreenView: UIView, UIKeyInput, UIGestureRecognizerDelegate {
    var send: (FfiInputEvent) -> Void = { _ in }
    var keys: SpecialKeys?
    var canControl = false
    var remoteSize = CGSize(width: 16, height: 9) {
        didSet { if remoteSize != oldValue { setNeedsLayout() } }
    }
    let controller: RemoteInputController

    private let videoLayer: AVSampleBufferDisplayLayer
    private let cursorLayer = CAShapeLayer()
    private var pinching = false

    init(videoLayer: AVSampleBufferDisplayLayer, controller: RemoteInputController) {
        self.videoLayer = videoLayer
        self.controller = controller
        super.init(frame: .zero)
        backgroundColor = .black
        clipsToBounds = true
        layer.addSublayer(videoLayer)
        setUpCursor()
        addGestures()
        isAccessibilityElement = true
        accessibilityLabel = "Remote screen"
        controller.onChange = { [weak self] in self?.redraw() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        controller.layout(view: bounds.size, remote: remoteSize)
    }

    /// Places the zoomed picture and the cursor without animation.
    private func redraw() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        videoLayer.frame = controller.viewport.shownPicture
        let showCursor = canControl && controller.mode == .mouse
        cursorLayer.isHidden = !showCursor
        cursorLayer.position = controller.viewport.remoteToView(controller.cursor)
        CATransaction.commit()
    }

    private func setUpCursor() {
        let arrow = UIBezierPath()
        let points: [(CGFloat, CGFloat)] = [(0, 0), (0, 17), (4.5, 13), (7.5, 19.5), (10, 18.5), (7, 12), (12.5, 12)]
        for (index, point) in points.enumerated() {
            let location = CGPoint(x: point.0, y: point.1)
            if index == 0 { arrow.move(to: location) } else { arrow.addLine(to: location) }
        }
        arrow.close()
        cursorLayer.path = arrow.cgPath
        cursorLayer.fillColor = UIColor.white.cgColor
        cursorLayer.strokeColor = UIColor.black.cgColor
        cursorLayer.lineWidth = 1.5
        cursorLayer.anchorPoint = .zero
        cursorLayer.bounds = CGRect(x: 0, y: 0, width: 13, height: 20)
        layer.addSublayer(cursorLayer)
    }

    // MARK: Touch

    private func addGestures() {
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let twoFingerTap = UITapGestureRecognizer(target: self, action: #selector(twoFingerTapped))
        twoFingerTap.numberOfTouchesRequired = 2
        let longPress = UILongPressGestureRecognizer(target: self, action: #selector(longPressed))
        longPress.delegate = self

        let drag = UIPanGestureRecognizer(target: self, action: #selector(dragged))
        drag.maximumNumberOfTouches = 1
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(scrolled))
        scroll.minimumNumberOfTouches = 2
        scroll.maximumNumberOfTouches = 2
        scroll.delegate = self
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched))
        pinch.delegate = self

        [tap, twoFingerTap, longPress, drag, scroll, pinch].forEach(addGestureRecognizer)
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool {
        // A long press may turn into a drag; pinching may also move the picture.
        true
    }

    @objc private func tapped(_ gesture: UITapGestureRecognizer) {
        guard canControl else { return }
        controller.tap(at: gesture.location(in: self))
    }

    @objc private func twoFingerTapped(_ gesture: UITapGestureRecognizer) {
        guard canControl else { return }
        controller.twoFingerTap()
    }

    @objc private func longPressed(_ gesture: UILongPressGestureRecognizer) {
        guard canControl else { return }
        switch gesture.state {
        case .began:
            controller.longPress(at: gesture.location(in: self))
        case .ended, .cancelled:
            controller.dragEnd()
        default:
            break
        }
    }

    @objc private func dragged(_ gesture: UIPanGestureRecognizer) {
        guard canControl else { return }
        let point = gesture.location(in: self)
        switch gesture.state {
        case .began:
            controller.dragStart(at: point)
        case .changed:
            controller.drag(to: point, by: gesture.translation(in: self))
            gesture.setTranslation(.zero, in: self)
        case .ended, .cancelled, .failed:
            controller.dragEnd()
        default:
            break
        }
    }

    @objc private func scrolled(_ gesture: UIPanGestureRecognizer) {
        guard canControl, !pinching else { return }
        controller.scroll(by: gesture.translation(in: self).y)
        gesture.setTranslation(.zero, in: self)
    }

    @objc private func pinched(_ gesture: UIPinchGestureRecognizer) {
        pinching = gesture.state == .began || gesture.state == .changed
        guard gesture.state == .changed else { return }
        controller.pinch(by: gesture.scale, around: gesture.location(in: self), pan: .zero)
        gesture.scale = 1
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
        for character in text {
            let evdev = KeyMap.evdev(forCharacter: character)
            if character == "\n" {
                press(KeyMap.enter)
            } else if let keys, keys.hasHeldModifiers, let evdev {
                // Ctrl or Alt is held on the extra keys bar: send a real key press.
                keys.press(evdev)
            } else {
                send(.text(text: String(character)))
            }
        }
    }

    func deleteBackward() {
        press(KeyMap.backspace)
    }

    private func press(_ evdev: UInt32) {
        if let keys {
            keys.press(evdev)
        } else {
            send(.key(evdev: evdev, pressed: true))
            send(.key(evdev: evdev, pressed: false))
        }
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
    let controller: RemoteInputController
    let keys: SpecialKeys
    let remoteSize: CGSize
    let canControl: Bool
    let keyboardVisible: Bool

    func makeUIView(context: Context) -> RemoteScreenView {
        let view = RemoteScreenView(videoLayer: model.renderer.layer, controller: controller)
        view.send = { [weak model] event in model?.send(event) }
        view.keys = keys
        return view
    }

    func updateUIView(_ view: RemoteScreenView, context: Context) {
        view.remoteSize = remoteSize
        view.canControl = canControl
        view.setNeedsLayout()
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
