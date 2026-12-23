import CoreText
import SwiftUI
import UIKit

/// The fonts of the brand: files of its folder, or fonts that iOS has. Otherwise the system's font.
struct BrandFonts {
    private struct Face {
        let family: String
        /// 0 is a variable font, which has every weight.
        let weight: UInt16
        let descriptor: CTFontDescriptor
    }

    /// A font that is ready to draw, and how high one line of it is.
    struct Ready {
        let font: Font
        let lineHeight: CGFloat
    }

    private static let weightAxis = 0x7767_6874 // "wght"
    private static let regular: UInt16 = 400
    private static let semibold: UInt16 = 600

    private let faces: [Face]
    private let text: String?
    private let heading: String?

    init(files: [FontFile], text: String?, heading: String?) {
        faces = files.compactMap { file in
            guard let descriptor = CTFontManagerCreateFontDescriptorFromData(file.data as CFData) else { return nil }
            return Face(family: file.family, weight: file.weight, descriptor: descriptor)
        }
        self.text = text
        self.heading = heading
    }

    func font(for style: TextStyle, size: CGFloat) -> Ready {
        let family = style.isHeading ? heading : text
        guard let descriptor = family.flatMap({ descriptor(of: $0, isBold: style.isBold) }) else {
            let weight: UIFont.Weight = style.isBold ? .semibold : .regular
            return Ready(
                font: .system(size: size, weight: style.isBold ? .semibold : .regular),
                lineHeight: UIFont.systemFont(ofSize: size, weight: weight).lineHeight
            )
        }
        let font = CTFontCreateWithFontDescriptor(descriptor, size, nil)
        let lineHeight = CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font)
        return Ready(font: Font(font), lineHeight: lineHeight)
    }

    private func descriptor(of family: String, isBold: Bool) -> CTFontDescriptor? {
        let wanted = isBold ? Self.semibold : Self.regular
        let own = faces.filter { $0.family == family }
        if let variable = own.first(where: { $0.weight == 0 }) {
            return CTFontDescriptorCreateCopyWithVariation(
                variable.descriptor, Self.weightAxis as CFNumber, CGFloat(wanted)
            )
        }
        let nearest = own.min { abs(Int($0.weight) - Int(wanted)) < abs(Int($1.weight) - Int(wanted)) }
        return nearest?.descriptor ?? Self.systemDescriptor(of: family, isBold: isBold)
    }

    /// A font that comes with iOS, or nil if it has none with this name.
    private static func systemDescriptor(of family: String, isBold: Bool) -> CTFontDescriptor? {
        let traits = [kCTFontWeightTrait: isBold ? UIFont.Weight.semibold.rawValue : UIFont.Weight.regular.rawValue]
        let attributes = [kCTFontFamilyNameAttribute: family, kCTFontTraitsAttribute: traits] as [CFString: Any]
        let descriptor = CTFontDescriptorCreateWithAttributes(attributes as CFDictionary)
        let mustMatch = Set([kCTFontFamilyNameAttribute]) as CFSet
        return CTFontDescriptorCreateMatchingFontDescriptor(descriptor, mustMatch)
    }
}
