import XCTest
@testable import CrossDesk

@MainActor
final class AppModelTests: XCTestCase {
    private let core = FakeCore()
    private let events = CoreEvents()
    private let speaker = Speaker()
    private let design = Design(Appearance(files: BrandFolder(folder: nil), clock: SystemClock()))
    private let workshop = Device.sample("Workshop", id: "K7QM-2XAD-4FTR", near: false)

    private func model() -> AppModel {
        core.devices.saved = [workshop]
        return AppModel(
            core: core, design: design, pasteboard: PasteboardBridge(), folders: .sample(), speaker: speaker,
            events: events
        )
    }

    func testPagesOpenAndGoBackToTheDevices() {
        let model = model()
        XCTAssertEqual(model.place, .home)
        model.open(workshop)
        XCTAssertEqual(model.place, .device(workshop))
        model.goBack()
        XCTAssertEqual(model.place, .home)
        model.openSettings()
        XCTAssertEqual(model.place, .settings)
    }

    func testThePageOfADeviceShowsWhatTheCoreKnowsNow() async {
        let model = model()
        model.open(workshop)
        core.devices.saved[0].name = "Workshop 2"
        events.changed()
        await wait(until: { model.overview.devices.saved.first?.name == "Workshop 2" })
        guard case .device(let device) = model.place else { return XCTFail("expected the page of the device") }
        XCTAssertEqual(device.name, "Workshop 2")
    }

    func testForgettingADeviceClosesItsPage() throws {
        let model = model()
        model.open(workshop)
        try model.forget(workshop.id)
        XCTAssertEqual(core.forgotten, [workshop.id])
        XCTAssertEqual(model.place, .home)
    }

    func testConnectGoesToTheDeviceThatWasTyped() async {
        let model = model()
        core.onFind = { text in .one(id: "192.168.1.9", name: text, platform: "linux") }
        model.search.text = " 192.168.1.9 "
        model.connectToTyped()
        XCTAssertEqual(model.session?.target.name, "192.168.1.9")
        XCTAssertNil(model.search.problem)
    }

    func testASecondTouchDoesNotConnectAgain() {
        let model = model()
        model.connect(to: workshop)
        let first = model.session
        model.connect(to: workshop)
        XCTAssertTrue(model.session === first)
        model.closeSession()
        XCTAssertNil(model.session)
    }

    func testThePictureIsAskedForWhenTheAppComesBack() async {
        let model = model()
        let session = FakeSession(.computer)
        core.onConnect = { _, _ in .started(session: session) }
        model.connect(to: workshop)
        await wait(until: { session.keyframes == 1 })
        model.comeBack()
        XCTAssertEqual(session.keyframes, 2)
    }

    func testNewsOfFilesReachTheSessionOnTheScreen() async {
        let model = model()
        core.onConnect = { _, _ in .started(session: FakeSession(.computer)) }
        model.connect(to: workshop)
        await wait(until: { model.session?.live != nil })
        events.file(row: .sample(id: "a", percent: 10))
        events.file(row: .sample(id: "a", percent: 20))
        await wait(until: { model.session?.live?.files.map(\.percent) == [20] })
    }

    func testTheOtherDeviceIsHeardOnlyWhileTheAppIsOnTheScreen() {
        let model = model()
        model.goAway()
        model.comeBack()
        XCTAssertEqual(core.visible, [false, true])
    }

    func testTheSoundStaysOffAfterTheHeadphonesArePulledOut() async {
        let model = model()
        let session = FakeSession(.computer)
        core.onConnect = { _, _ in .started(session: session) }
        model.connect(to: workshop)
        await wait(until: { session.keyframes == 1 })
        speaker.onSilenced()
        XCTAssertEqual(session.hearsSound, false)
    }

    func testConnectWithAnEmptyFieldDoesNothing() {
        let model = model()
        core.onFind = { _ in throw FfiError.Invalid(message: "not asked") }
        model.connectToTyped()
        XCTAssertNil(model.search.problem)
        XCTAssertNil(model.session)
    }

    func testANameThatSeveralDevicesHaveLeavesThoseDevices() {
        let model = model()
        core.onFind = { _ in .several(ids: [self.workshop.id]) }
        model.search.text = "Office"
        model.connectToTyped()
        XCTAssertNil(model.session)
        XCTAssertTrue(model.search.matches(workshop))
    }

    func testTheCoreSaysWhyNothingWasFound() {
        let model = model()
        core.onFind = { _ in throw FfiError.Invalid(message: "No device with this name.") }
        model.search.text = "Office"
        model.connectToTyped()
        XCTAssertEqual(model.search.problem, "No device with this name.")
    }

    func testClosingASessionStopsItAndShowsTheDevices() {
        let model = model()
        model.search.text = "Work"
        model.open(workshop)
        model.connect(to: workshop)
        XCTAssertNotNil(model.session)
        model.closeSession()
        XCTAssertNil(model.session)
        XCTAssertEqual(core.disconnects, 1)
        XCTAssertEqual(model.place, .home)
        XCTAssertEqual(model.search, DeviceSearch())
    }

    func testAThemeIsUsedOnlyIfItWasSaved() throws {
        let model = model()
        try model.useTheme(.dark)
        XCTAssertEqual(model.overview.settings.theme, .dark)
        core.refusesTheme = true
        XCTAssertThrowsError(try model.useTheme(.light)) { error in
            XCTAssertEqual(problemText(error), "The settings could not be saved.")
        }
        XCTAssertEqual(model.overview.settings.theme, .dark)
    }

    /// The real core: a device that the phone found with Bonjour is in the list.
    func testADeviceOnTheNetworkComesIntoTheList() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let appearance = Appearance(files: BrandFolder(folder: nil), clock: SystemClock())
        let real = try CrossDeskCore(
            dataDir: folder.path, deviceName: "iPhone", clipboard: nil, soundOutput: nil, appearance: appearance,
            listener: events
        )
        let model = AppModel(
            core: real, design: design, pasteboard: PasteboardBridge(), folders: .sample(), speaker: speaker,
            events: events
        )
        real.found(announcement: Announcement(
            instance: "workshop", name: "Workshop", platform: "windows",
            fingerprint: String(repeating: "ab", count: 32), addresses: ["192.168.1.24:46464"]
        ))
        await wait(until: { model.overview.devices.near.first?.name == "Workshop" })
        real.lost(instance: "workshop")
        await wait(until: { model.overview.devices.near.isEmpty })
    }
}
