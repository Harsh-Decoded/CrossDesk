/// The IDs of the choices in `Words`, and what they stand for in the core.
extension Theme {
    static let all: [Theme] = [.system, .light, .dark]

    var id: String {
        switch self {
        case .system: return "system"
        case .light: return "light"
        case .dark: return "dark"
        }
    }
}

extension Quality {
    static let all: [Quality] = [.smooth, .balanced, .sharp]

    var id: String {
        switch self {
        case .smooth: return "smooth"
        case .balanced: return "balanced"
        case .sharp: return "sharp"
        }
    }
}
