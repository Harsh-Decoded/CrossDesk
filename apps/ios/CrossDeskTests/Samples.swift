import Foundation
@testable import CrossDesk

extension Device {
    static func sample(_ name: String, id: String, near: Bool = true) -> Device {
        Device(
            id: id, name: name, platform: "windows", system: "Windows", address: "192.168.1.24:46464", near: near,
            saved: !near, trusted: false, when: "", last: "", about: "", rule: "", may: "", lastVisit: "",
            search: "\(name) \(id)".lowercased()
        )
    }
}

extension Note {
    static func sample(_ kind: NoteKind, title: String = "") -> Note {
        Note(
            kind: kind, title: title, text: "", busy: false, code: nil, codeHint: "", password: nil, again: nil,
            close: "Close", canForget: false, isThere: false
        )
    }
}

extension Rights {
    static let everything = Rights(hear: true, control: true, clipboard: true, files: true)
    static let watching = Rights(hear: false, control: false, clipboard: false, files: false)
}

extension RemoteScreen {
    static let computer = sample(platform: "windows", isPhone: false, rights: .everything)
    static let phone = sample(platform: "android", isPhone: true, rights: .everything)
    static let onlyWatched = sample(platform: "windows", isPhone: false, rights: .watching)

    private static func sample(platform: String, isPhone: Bool, rights: Rights) -> RemoteScreen {
        RemoteScreen(
            deviceId: "K7QM-2XAD-4FTR", name: "Workshop", platform: platform, isPhone: isPhone,
            screens: [ScreenChoice(id: 7, label: "Screen 1"), ScreenChoice(id: 8, label: "Screen 2")],
            firstScreen: 8, showsPointer: isPhone ? nil : true, rights: rights, keys: [], buttons: []
        )
    }
}

extension FileRow {
    /// A file of the session "1" that comes in, and is saved in the end.
    static func sample(id: String, percent: UInt8) -> FileRow {
        FileRow(
            id: id, sessionId: "1", name: "plan.pdf", note: percent < 100 ? "\(percent) of 100 MB" : "saved",
            hint: nil, busy: percent < 100, percent: percent, action: percent < 100 ? .cancel : .show,
            actionLabel: "", paths: [], problem: false, over: false
        )
    }

    /// Files that wait for the person to tap a button.
    static func waiting(_ name: String, action: FileAction, problem: Bool = false) -> FileRow {
        FileRow(
            id: "copied-1", sessionId: "1", name: name, note: "", hint: nil, busy: false, percent: 0,
            action: action, actionLabel: "", paths: [], problem: problem, over: false
        )
    }

    /// The same line, when nobody needs it any more.
    var gone: FileRow {
        var row = self
        row.over = true
        return row
    }
}

extension URL {
    /// A folder that is there, and that no other test uses.
    static func newFolder() -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    var isThere: Bool { FileManager.default.fileExists(atPath: path) }
}

extension PhoneFolders {
    /// The folders of a new phone.
    static func sample(in phone: URL = .newFolder()) -> PhoneFolders {
        let folders = try? PhoneFolders(
            applicationSupport: phone.appendingPathComponent("Application Support"),
            documents: phone.appendingPathComponent("Documents"), caches: phone.appendingPathComponent("Caches")
        )
        guard let folders else { fatalError("no folders for the test") }
        return folders
    }
}
