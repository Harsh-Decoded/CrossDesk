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
    static func sample(id: String, percent: UInt8) -> FileRow {
        FileRow(
            id: id, sessionId: "1", name: "plan.pdf", note: "", busy: percent < 100, percent: percent,
            action: percent < 100 ? .cancel : .show, actionLabel: "", path: nil, problem: false,
            over: false
        )
    }
}
