import XCTest
@testable import CrossDesk

final class ViewportTests: XCTestCase {
    private let size = CGSize(width: 1000, height: 500)

    func testZoomKeepsTheFocusPointInPlace() {
        let viewport = Viewport().resized(view: size, remote: size)
        let focus = CGPoint(x: 250, y: 250)
        let zoomed = viewport.zoomed(by: 2, around: focus)
        XCTAssertEqual(zoomed.zoom, 2, accuracy: 0.001)
        XCTAssertEqual(zoomed.toContent(focus).x, viewport.toContent(focus).x, accuracy: 0.001)
    }

    func testZoomStaysBetweenLimits() {
        let viewport = Viewport().resized(view: size, remote: size)
        XCTAssertEqual(viewport.zoomed(by: 0.2, around: .zero).zoom, Viewport.minZoom, accuracy: 0.001)
        XCTAssertEqual(viewport.zoomed(by: 100, around: .zero).zoom, Viewport.maxZoom, accuracy: 0.001)
    }

    func testAZoomedPictureCannotLeaveTheView() {
        let viewport = Viewport().resized(view: size, remote: size).zoomed(to: 2, around: .zero)
        XCTAssertEqual(viewport.panned(by: CGPoint(x: 80, y: 80)).offset, .zero)
        XCTAssertEqual(viewport.panned(by: CGPoint(x: -5000, y: 0)).shownPicture.maxX, 1000, accuracy: 0.001)
    }

    func testTheViewFollowsAPointAtItsEdge() {
        let viewport = Viewport().resized(view: size, remote: size).zoomed(to: 2, around: .zero)
        XCTAssertEqual(viewport.following(CGPoint(x: 990, y: 200), margin: 48).offset.x, -38, accuracy: 0.001)
        XCTAssertEqual(viewport.following(CGPoint(x: 500, y: 200), margin: 48), viewport)
    }
}
