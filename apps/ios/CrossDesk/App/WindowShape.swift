import SwiftUI

/// How the window is held, and how much of its lower end belongs to the system.
struct WindowShape: Equatable {
    /// The phone is held sideways, or the window on a tablet is wide.
    var isSideways = false
    var systemBottom: CGFloat = 0
}

extension WindowShape {
    /// `inside` is the part of the window that the system leaves free.
    init(inside: CGSize, system: EdgeInsets) {
        let width = inside.width + system.leading + system.trailing
        let height = inside.height + system.top + system.bottom
        self.init(isSideways: width > height, systemBottom: system.bottom)
    }
}

extension View {
    /// Tells the shape of the window. The keyboard does not change it, so it does not turn the page.
    func onWindowShape(_ tell: @escaping (WindowShape) -> Void) -> some View {
        background {
            GeometryReader { window in
                let shape = WindowShape(inside: window.size, system: window.safeAreaInsets)
                Color.clear
                    .onAppear { tell(shape) }
                    .onChange(of: shape, perform: tell)
            }
            .ignoresSafeArea(.keyboard)
        }
    }
}
