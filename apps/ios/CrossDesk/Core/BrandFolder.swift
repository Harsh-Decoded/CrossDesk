import Foundation

/// The folder "Brand" inside the app: brand.json with the logo and the fonts of a company.
/// CrossDesk itself has none, then the core uses its own brand.
final class BrandFolder: PhoneFiles {
    private let folder: URL?

    init(folder: URL? = Bundle.main.url(forResource: "Brand", withExtension: nil)) {
        self.folder = folder
    }

    func read(fileName: String) -> Data? {
        guard let folder else { return nil }
        return try? Data(contentsOf: folder.appendingPathComponent(fileName))
    }
}
