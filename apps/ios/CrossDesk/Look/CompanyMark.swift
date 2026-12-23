import SwiftUI

/// The company at the top: its symbol with its name, or a wide logo by itself.
struct CompanyMark: View {
    @Environment(\.style) private var style

    private static let logoHeight: CGFloat = 26
    private static let widestLogo: CGFloat = 230

    var body: some View {
        let look = style.design.look
        if let logo = look.logo, logo.isWide {
            let scale = min(Self.widestLogo / logo.width, Self.logoHeight / logo.height)
            drawing(logo)
                .frame(width: logo.width * scale, height: logo.height * scale)
                .frame(minHeight: Self.logoHeight)
                .accessibilityElement()
                .accessibilityLabel(look.company)
                .accessibilityAddTraits(.isHeader)
        } else {
            HStack(spacing: 12) {
                if let logo = look.logo {
                    drawing(logo)
                        .frame(width: Self.logoHeight, height: Self.logoHeight)
                        .accessibilityHidden(true)
                }
                Text(look.company)
                    .lineLimit(2)
                    .textStyle(.company)
                    .accessibilityAddTraits(.isHeader)
            }
        }
    }

    private func drawing(_ logo: LogoPicture) -> some View {
        ZStack {
            ForEach(style.design.logo, id: \.self) { shape in
                Drawing(steps: shape.steps, grid: CGSize(width: logo.width, height: logo.height))
                    .fill(style.frameColor(\.link), style: FillStyle(eoFill: shape.evenOdd))
            }
        }
    }
}
