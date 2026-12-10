import Foundation
import Network

struct NearbyHost: Identifiable, Hashable {
    let id: String
    let name: String
    let address: String
    /// The short ID people type, when the device announced its fingerprint.
    let deviceId: String?
}

/// Finds CrossDesk devices on the local network with Bonjour (`_cdrp._udp`).
final class NearbyBrowser {
    var onChange: (([NearbyHost]) -> Void)?

    private var browser: NWBrowser?
    private var hosts: [String: NearbyHost] = [:]
    private var resolving: [String: NWConnection] = [:]

    func start() {
        let browser = NWBrowser(for: .bonjourWithTXTRecord(type: "_cdrp._udp", domain: nil), using: .udp)
        browser.browseResultsChangedHandler = { [weak self] results, _ in self?.update(results) }
        browser.start(queue: .main)
        self.browser = browser
    }

    func stop() {
        browser?.cancel()
        browser = nil
        resolving.values.forEach { $0.cancel() }
        resolving.removeAll()
    }

    private func update(_ results: Set<NWBrowser.Result>) {
        let visible = Set(results.compactMap { serviceName($0.endpoint) })
        hosts = hosts.filter { visible.contains($0.key) }
        for result in results {
            guard let service = serviceName(result.endpoint), hosts[service] == nil, resolving[service] == nil else {
                continue
            }
            resolve(service: service, record: record(result), endpoint: result.endpoint)
        }
        publish()
    }

    /// Opening a UDP "connection" resolves the service to an IPv4 address without sending anything.
    private func resolve(service: String, record: NWTXTRecord?, endpoint: NWEndpoint) {
        let displayName = record?["name"] ?? service
        let deviceId = record?["fp"].flatMap { deviceIdForFingerprint(fingerprint: $0) }
        let parameters = NWParameters.udp
        if let ip = parameters.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options {
            ip.version = .v4
        }
        let connection = NWConnection(to: endpoint, using: parameters)
        connection.stateUpdateHandler = { [weak self, weak connection] state in
            guard let self, let connection else { return }
            switch state {
            case .ready:
                if case .hostPort(let host, let port) = connection.currentPath?.remoteEndpoint,
                   case .ipv4(let address) = host {
                    hosts[service] = NearbyHost(
                        id: service, name: displayName, address: "\(address):\(port.rawValue)", deviceId: deviceId
                    )
                    publish()
                }
                finish(service)
            case .failed, .cancelled:
                finish(service)
            default:
                break
            }
        }
        resolving[service] = connection
        connection.start(queue: .main)
    }

    private func finish(_ service: String) {
        resolving.removeValue(forKey: service)?.cancel()
    }

    private func publish() {
        onChange?(hosts.values.sorted { $0.name < $1.name })
    }

    private func serviceName(_ endpoint: NWEndpoint) -> String? {
        if case .service(let name, _, _, _) = endpoint { return name }
        return nil
    }

    private func record(_ result: NWBrowser.Result) -> NWTXTRecord? {
        if case .bonjour(let record) = result.metadata { return record }
        return nil
    }
}
