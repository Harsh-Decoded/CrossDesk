import Foundation

/// Helpers for H.264 Annex-B streams (NAL units separated by 00 00 01 start codes).
enum AnnexB {
    static let sequenceParameterSet: UInt8 = 7
    static let pictureParameterSet: UInt8 = 8

    static func nalType(_ unit: Data) -> UInt8 {
        (unit.first ?? 0) & 0x1F
    }

    /// Splits an access unit into NAL units without their start codes.
    static func split(_ data: Data) -> [Data] {
        let bytes = [UInt8](data)
        var starts: [Int] = []
        var index = 0
        while index + 2 < bytes.count {
            if bytes[index] == 0, bytes[index + 1] == 0, bytes[index + 2] == 1 {
                starts.append(index + 3)
                index += 3
            } else {
                index += 1
            }
        }
        var units: [Data] = []
        for (position, start) in starts.enumerated() {
            var end = position + 1 < starts.count ? starts[position + 1] - 3 : bytes.count
            // A NAL unit never ends in a zero byte; trailing zeros belong to a 4-byte start code.
            while end > start, bytes[end - 1] == 0 {
                end -= 1
            }
            if end > start {
                units.append(Data(bytes[start..<end]))
            }
        }
        return units
    }

    /// Joins NAL units with 4-byte big-endian lengths, the layout VideoToolbox expects.
    static func lengthPrefixed(_ units: [Data]) -> Data {
        var output = Data()
        for unit in units {
            var length = UInt32(unit.count).bigEndian
            withUnsafeBytes(of: &length) { output.append(contentsOf: $0) }
            output.append(unit)
        }
        return output
    }
}
