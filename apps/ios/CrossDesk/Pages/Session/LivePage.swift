import SwiftUI

/// The screen of the other device. The tools are below it, or at its side when the window is wide,
/// so that a wide screen gets the full height.
struct LivePage: View {
    @ObservedObject var live: LiveSession
    @ObservedObject var input: RemoteInputController
    let window: WindowShape
    @Environment(\.style) private var style

    private var isSideways: Bool { window.isSideways }

    var body: some View {
        // One layout for both, so that the picture and the keyboard stay when the phone is turned.
        let layout = isSideways
            ? AnyLayout(HStackLayout(spacing: 0))
            : AnyLayout(VStackLayout(spacing: 0))
        layout {
            if !isSideways { SessionHeader(live: live) }
            VStack(spacing: 0) {
                RemoteStage(live: live, isSideways: isSideways)
                if isSideways && live.showsKeys { ExtraKeysBar(keys: live.keys) }
            }
            .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
            if isSideways {
                SideTools(live: live, input: input)
            } else {
                footer
            }
        }
        .disabled(live.showsMore)
        .overlay {
            if live.showsMore { MoreSheet(live: live, isSideways: isSideways) }
        }
        .systemPages(of: live)
        .statusBarHidden(isSideways)
        .persistentSystemOverlays(.hidden)
        .keepsScreenOn(hasPicture: live.pictureSize != nil)
        .onAppear { announce("\(live.remote.name). \(live.codeText)") }
        // Says when the person there takes control away or gives it back.
        .onChange(of: live.codeText) { announce($0) }
        .onReceive(live.fileNews) { announce($0) }
    }

    private var footer: some View {
        VStack(spacing: 0) {
            if live.showsKeys { ExtraKeysBar(keys: live.keys) }
            if live.canControl && live.remote.isPhone {
                HStack(spacing: 4) { PhoneButtons(live: live, isSlim: false) }
                    .padding(.horizontal, 12)
                    .padding(.top, 6)
            }
            HStack(spacing: 4) { SessionTools(live: live, input: input, isSlim: false) }
                .padding(.horizontal, 12)
                .padding(.top, 6)
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Session tools")
        }
        .padding(.bottom, max(0, 18 - window.systemBottom))
        .frame(maxWidth: .infinity)
        .foregroundColor(style.frameColor(\.ink))
        .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
    }
}

/// Which device this is, the code both screens show, and the way out.
private struct SessionHeader: View {
    @ObservedObject var live: LiveSession
    @Environment(\.style) private var style

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 0) {
                Text(live.remote.name)
                    .lineLimit(1)
                    .textStyle(.name)
                    .accessibilityAddTraits(.isHeader)
                Text(live.codeText)
                    .textStyle(.small)
                    .foregroundColor(style.frameColor(\.muted))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button(action: live.disconnect) {
                Text("Disconnect")
                    .textStyle(.strong)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 6)
                    .frame(minHeight: 44)
                    .foregroundColor(style.frameColor(\.onMain))
                    .background(style.frameColor(\.main))
                    .clipShape(RoundedRectangle(cornerRadius: style.round))
            }
            .buttonStyle(Pressable())
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .padding(.bottom, 8)
        .foregroundColor(style.frameColor(\.ink))
        .background(style.frameColor(\.bg), ignoresSafeAreaEdges: .all)
        // Larger text would leave no room for the name and little for the picture.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
    }
}

/// The picture on a dark ground, which is the same in every brand.
private struct RemoteStage: View {
    @ObservedObject var live: LiveSession
    let isSideways: Bool

    var body: some View {
        RemotePicture(live: live)
            .padding(.vertical, live.remote.isPhone ? 12 : 0)
            .background(Color(argb: 0xFF26_292B), ignoresSafeAreaEdges: .all)
            .overlay {
                if live.pictureSize == nil {
                    Text("Waiting for the first picture").textStyle(.body).foregroundColor(Color(argb: 0xFFE8_E9EA))
                }
            }
            .overlay {
                GeometryReader { picture in
                    SessionFiles(live: live, isSideways: isSideways)
                        // The person has to see the folder there that the files go to.
                        .frame(maxHeight: picture.size.height / 2, alignment: .bottom)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                }
            }
    }
}
