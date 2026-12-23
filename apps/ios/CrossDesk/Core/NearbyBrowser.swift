import Foundation
import Network

/// Finds CrossDesk devices on the local network with Bonjour (`_cdrp._udp`) and tells the core.
@MainActor
final class NearbyBrowser {
    private let onFound: (Announcement) -> Void
    private let onLost: (String) -> Void
    private var browser: NWBrowser?
    /// The devices that were told to the core, by the name of their service.
    private var known: Set<String> = []
    /// What the browser said about each device since it started.
    private var seen: [String: NWBrowser.Result] = [:]
    private var resolving: [String: NWConnection] = [:]
    /// A search that has just started has not seen every device yet, so none counts as gone.
    private var isSettled = false
    private static let settling: TimeInterval = 3

    init(onFound: @escaping (Announcement) -> Void, onLost: @escaping (String) -> Void) {
        self.onFound = onFound
        self.onLost = onLost
    }

    /// Looks around. After a while in the background iOS has ended the search, so the app starts
    /// it again each time it comes back.
    func start() {
        stop()
        let browser = NWBrowser(for: .bonjourWithTXTRecord(type: "_cdrp._udp", domain: nil), using: .udp)
        browser.browseResultsChangedHandler = { [weak self] results, _ in
            MainActor.assumeIsolated { self?.update(results) }
        }
        browser.start(queue: .main)
        self.browser = browser
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.settling) { [weak self, weak browser] in
            guard let self, let browser, self.browser === browser else { return }
            self.isSettled = true
            self.loseOthers()
        }
    }

    func stop() {
        browser?.cancel()
        browser = nil
        isSettled = false
        seen = [:]
        resolving.values.forEach { $0.cancel() }
        resolving = [:]
    }

    private func update(_ results: Set<NWBrowser.Result>) {
        var now: [String: NWBrowser.Result] = [:]
        for result in results {
            if case .service(let name, _, _, _) = result.endpoint { now[name] = result }
        }
        for name in resolving.keys where now[name] == nil {
            finish(name)
        }
        for (name, result) in now where seen[name] != result {
            resolve(name, result)
        }
        seen = now
        if isSettled { loseOthers() }
    }

    private func loseOthers() {
        for name in known where seen[name] == nil {
            known.remove(name)
            onLost(name)
        }
    }

    /// Opening a UDP "connection" gives the IPv4 address of the service without sending anything.
    private func resolve(_ name: String, _ result: NWBrowser.Result) {
        finish(name)
        let parameters = NWParameters.udp
        if let ip = parameters.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options {
            ip.version = .v4
        }
        let connection = NWConnection(to: result.endpoint, using: parameters)
        connection.stateUpdateHandler = { [weak self, weak connection] state in
            MainActor.assumeIsolated {
                guard let self, let connection, self.resolving[name] === connection else { return }
                switch state {
                case .ready:
                    if let address = Self.address(of: connection) {
                        self.known.insert(name)
                        self.onFound(Self.announcement(name, Self.record(of: result), address))
                    }
                    self.finish(name)
                case .failed, .cancelled:
                    self.finish(name)
                default:
                    break
                }
            }
        }
        resolving[name] = connection
        connection.start(queue: .main)
    }

    private func finish(_ name: String) {
        resolving.removeValue(forKey: name)?.cancel()
    }

    private static func address(of connection: NWConnection) -> String? {
        guard case .hostPort(let host, let port) = connection.currentPath?.remoteEndpoint,
              case .ipv4(let address) = host else { return nil }
        // The address as text can end in "%en0", which is no address to connect to.
        let numbers = address.rawValue.map(String.init).joined(separator: ".")
        return "\(numbers):\(port.rawValue)"
    }

    private static func record(of result: NWBrowser.Result) -> NWTXTRecord? {
        if case .bonjour(let record) = result.metadata { return record }
        return nil
    }

    private static func announcement(_ name: String, _ record: NWTXTRecord?, _ address: String) -> Announcement {
        Announcement(
            instance: name, name: record?["name"] ?? name, platform: record?["os"] ?? "unknown",
            fingerprint: record?["fp"], addresses: [address]
        )
    }
}
