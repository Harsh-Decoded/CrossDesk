import CoreGraphics
import Foundation

/// Turns touch gestures into mouse actions on the remote computer, and keeps the zoom.
/// Gesture recognizers live in the view; this type only decides what each gesture means.
///
/// Both modes: two-finger tap = right click, two-finger drag = scroll, pinch = zoom,
/// long press = right click, long press then move = drag with the left button held.
@MainActor
final class RemoteInputController: ObservableObject {
    @Published private(set) var mode: InputMode
    /// A part of the picture fills the view.
    @Published private(set) var isZoomed = false
    private(set) var viewport = Viewport() {
        didSet {
            let isZoomed = viewport.zoom > Viewport.minZoom
            if self.isZoomed != isZoomed { self.isZoomed = isZoomed }
        }
    }
    /// Remote cursor in 0...1 remote coordinates.
    private(set) var cursor = CGPoint(x: 0.5, y: 0.5)
    var onChange: () -> Void = {}

    private let send: (FfiInputEvent) -> Void
    private var leftHeld = false
    private var longPressed = false
    private var scrollCarry: CGFloat = 0
    private static let scrollStep: CGFloat = 40
    private static let followMargin: CGFloat = 48
    /// The zoom of the button "Zoom in" is at least this.
    private static let leastZoomIn: CGFloat = 2

    init(mode: InputMode, send: @escaping (FfiInputEvent) -> Void) {
        self.mode = mode
        self.send = send
    }

    func setMode(_ mode: InputMode) {
        self.mode = mode
        onChange()
    }

    func layout(view: CGSize, remote: CGSize) {
        viewport = viewport.resized(view: view, remote: remote)
        onChange()
    }

    /// Shows the whole picture.
    func fit() {
        viewport = viewport.zoomed(to: Viewport.minZoom, around: .zero)
        onChange()
    }

    /// Makes the picture fill the view, around the pointer or the middle.
    func zoomIn() {
        let view = viewport.viewSize
        let middle = CGPoint(x: view.width / 2, y: view.height / 2)
        let focus = mode == .mouse ? viewport.remoteToView(cursor) : middle
        viewport = viewport.zoomed(to: max(Self.leastZoomIn, viewport.fillZoom), around: focus)
        onChange()
    }

    func tap(at point: CGPoint) {
        switch mode {
        case .touch: moveTo(point)
        case .mouse: setCursor(cursor, follow: false)
        }
        click(.left)
    }

    func twoFingerTap() {
        click(.right)
    }

    func longPress(at point: CGPoint) {
        if mode == .touch { moveTo(point) }
        longPressed = true
    }

    /// One finger started moving. In touch mode that drags with the left button.
    func dragStart(at point: CGPoint) {
        guard mode == .touch else { return }
        moveTo(point)
        pressLeft()
    }

    func drag(to point: CGPoint, by delta: CGPoint) {
        if longPressed { pressLeft() }
        switch mode {
        case .touch: moveTo(point)
        case .mouse: moveBy(delta)
        }
    }

    func dragEnd() {
        if leftHeld {
            send(.button(button: .left, pressed: false))
        } else if longPressed {
            click(.right)
        }
        leftHeld = false
        longPressed = false
    }

    /// Fingers moving up scroll the page down, like on a touchpad.
    func scroll(by dy: CGFloat) {
        scrollCarry += dy
        while abs(scrollCarry) >= Self.scrollStep {
            let down = scrollCarry < 0
            send(.wheel(dx: 0, dy: down ? 1 : -1))
            scrollCarry += down ? Self.scrollStep : -Self.scrollStep
        }
    }

    func pinch(by factor: CGFloat, around focus: CGPoint, pan: CGPoint) {
        viewport = viewport.zoomed(by: factor, around: focus).panned(by: pan)
        onChange()
    }

    /// Moves the zoomed picture, for someone who may only watch.
    func pan(by delta: CGPoint) {
        viewport = viewport.panned(by: delta)
        onChange()
    }

    private func pressLeft() {
        guard !leftHeld else { return }
        leftHeld = true
        send(.button(button: .left, pressed: true))
    }

    private func click(_ button: FfiMouseButton) {
        send(.button(button: button, pressed: true))
        send(.button(button: button, pressed: false))
    }

    private func moveTo(_ point: CGPoint) {
        setCursor(viewport.viewToRemote(point), follow: false)
    }

    private func moveBy(_ delta: CGPoint) {
        let shown = viewport.shownPicture
        guard shown.width > 0, shown.height > 0 else { return }
        let next = CGPoint(
            x: min(max(cursor.x + delta.x / shown.width, 0), 1),
            y: min(max(cursor.y + delta.y / shown.height, 0), 1)
        )
        setCursor(next, follow: true)
    }

    /// Sends the cursor position. When zoomed in, the view follows the cursor.
    private func setCursor(_ next: CGPoint, follow: Bool) {
        cursor = next
        if follow {
            viewport = viewport.following(viewport.remoteToView(next), margin: Self.followMargin)
        }
        send(.pointer(x: Float(next.x), y: Float(next.y)))
        onChange()
    }
}
