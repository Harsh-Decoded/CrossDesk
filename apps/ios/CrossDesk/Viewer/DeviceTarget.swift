/// Lets people connect by device ID as well as by address.
enum DeviceTarget {
    /// A device ID of a known device becomes its address. Anything else is returned as typed.
    static func resolve(_ typed: String, nearby: [NearbyHost], saved: [FfiSavedHost]) -> String {
        let wanted = normalize(typed)
        if let host = nearby.first(where: { $0.deviceId.map(normalize) == wanted }) {
            return host.address
        }
        if let host = saved.first(where: { normalize($0.deviceId) == wanted }) {
            return host.address
        }
        return typed
    }

    /// "k7qm 2xad-4ftr" and "K7QM-2XAD-4FTR" are the same device ID.
    static func normalize(_ text: String) -> String {
        String(text.filter { $0.isLetter || $0.isNumber }).uppercased()
    }
}
