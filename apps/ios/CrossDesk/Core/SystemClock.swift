import Foundation

/// The clock of this phone, for times such as "Today at 08:40".
final class SystemClock: PhoneClock {
    private let timeZone: TimeZone

    init(timeZone: TimeZone = .autoupdatingCurrent) {
        self.timeZone = timeZone
    }

    func now() -> UInt64 {
        UInt64(max(0, Date().timeIntervalSince1970))
    }

    func local(unixTime: UInt64) -> LocalTime {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let date = Date(timeIntervalSince1970: TimeInterval(unixTime))
        let time = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: date)
        return LocalTime(
            year: Int32(time.year ?? 1970), month: UInt8(time.month ?? 1), day: UInt8(time.day ?? 1),
            hour: UInt8(time.hour ?? 0), minute: UInt8(time.minute ?? 0)
        )
    }
}
