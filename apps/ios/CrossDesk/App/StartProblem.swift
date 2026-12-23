import SwiftUI

/// The app could not start. This says why, and nothing else works.
struct StartProblem: View {
    let design: Design
    let text: String

    var body: some View {
        Themed(design: design, theme: .system) {
            StartProblemPage(text: text)
        }
    }
}

private struct StartProblemPage: View {
    let text: String
    @Environment(\.style) private var style

    var body: some View {
        VStack(spacing: 0) {
            CompanyMark()
                .padding(.leading, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .pageWidth()
                .foregroundColor(style.frameColor(\.ink))
                .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
            Text(text)
                .textStyle(.body)
                .multilineTextAlignment(.center)
                .padding(24)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .foregroundColor(style.color(\.ink))
        }
        .background(style.color(\.page), ignoresSafeAreaEdges: .all)
    }
}
