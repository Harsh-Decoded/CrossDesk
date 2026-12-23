import AVFoundation
import UIKit

/// Shows the screen of the other device and turns touches and keys into mouse and keyboard input
/// there. What each gesture means is decided by `RemoteInputController`.
final class RemoteScreenView: UIView, UIKeyInput, UIGestureRecognizerDelegate {
    var canControl = false {
        didSet {
            guard canControl != oldValue else { return }
            // The end of a drag is not heard any more after this, so the drag ends here.
            if !canControl { controller.dragEnd() }
            redraw()
        }
    }
    var remoteSize = CGSize(width: 16, height: 9) {
        didSet { if remoteSize != oldValue { setNeedsLayout() } }
    }

    var onTypingEnded: () -> Void = {}

    private let controller: RemoteInputController
    private let keys: SpecialKeys
    private let send: (FfiInputEvent) -> Void
    private let videoLayer: AVSampleBufferDisplayLayer
    private let pointer: PointerLayer
    /// Where the middle between two fingers was, while they zoom.
    private var pinchPlace: CGPoint?
    /// A phone has round corners as long as all of it is shown.
    private let corners: CGFloat

    init(live: LiveSession) {
        controller = live.input
        keys = live.keys
        send = live.send
        videoLayer = live.video.layer
        pointer = PointerLayer()
        corners = live.remote.isPhone ? 16 : 0
        super.init(frame: .zero)
        clipsToBounds = true
        videoLayer.masksToBounds = true
        layer.addSublayer(videoLayer)
        layer.addSublayer(pointer)
        addGestures()
        isAccessibilityElement = true
        accessibilityLabel = "The screen of \(live.remote.name)"
        // With VoiceOver, touches still go to the other device.
        accessibilityTraits = .allowsDirectInteraction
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

    /// Places the zoomed picture and the pointer without animation.
    private func redraw() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        videoLayer.frame = controller.viewport.shownPicture
        videoLayer.cornerRadius = controller.isZoomed ? 0 : corners
        pointer.isHidden = !canControl || controller.mode != .mouse
        pointer.position = controller.viewport.remoteToView(controller.cursor)
        CATransaction.commit()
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
        guard canControl else { return pan(gesture) }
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
        // While two fingers zoom, they also move the picture, but they do not scroll.
        guard pinchPlace == nil else { return gesture.setTranslation(.zero, in: self) }
        guard canControl else { return pan(gesture) }
        controller.scroll(by: gesture.translation(in: self).y)
        gesture.setTranslation(.zero, in: self)
    }

    /// Someone who only watches moves the zoomed picture with the finger.
    private func pan(_ gesture: UIPanGestureRecognizer) {
        controller.pan(by: gesture.translation(in: self))
        gesture.setTranslation(.zero, in: self)
    }

    @objc private func pinched(_ gesture: UIPinchGestureRecognizer) {
        // With one finger left, the middle would jump to that finger.
        let isZooming = (gesture.state == .began || gesture.state == .changed) && gesture.numberOfTouches == 2
        let place = gesture.location(in: self)
        if isZooming, let old = pinchPlace {
            let pan = CGPoint(x: place.x - old.x, y: place.y - old.y)
            controller.pinch(by: gesture.scale, around: place, pan: pan)
        }
        pinchPlace = isZooming ? place : nil
        gesture.scale = 1
    }

    // MARK: Keyboard

    override var canBecomeFirstResponder: Bool { canControl }

    /// An iPad has a key of its own that closes the keyboard.
    @discardableResult
    override func resignFirstResponder() -> Bool {
        let isDone = super.resignFirstResponder()
        if isDone { onTypingEnded() }
        return isDone
    }

    /// Only the other device knows, so the key Delete always works.
    var hasText: Bool { true }

    // The remote computer handles spelling; iOS must not change what was typed.
    var autocorrectionType: UITextAutocorrectionType = .no
    var autocapitalizationType: UITextAutocapitalizationType = .none
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no
    var spellCheckingType: UITextSpellCheckingType = .no

    func insertText(_ text: String) {
        for character in text {
            if character == "\n" {
                keys.press(KeyMap.enter)
            } else if !keys.held.isEmpty, let evdev = KeyMap.evdev(forCharacter: character) {
                // Ctrl or Alt is held on the extra keys: send a real key press.
                keys.press(evdev)
            } else {
                send(.text(text: String(character)))
            }
        }
    }

    func deleteBackward() {
        keys.press(KeyMap.backspace)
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
