import AVFoundation
import CoreMedia

/// Shows H.264 frames from the core on an AVSampleBufferDisplayLayer (hardware decoding).
final class VideoRenderer: @unchecked Sendable {
    let layer = AVSampleBufferDisplayLayer()

    private let queue = DispatchQueue(label: "com.crossdesk.video")
    // Used on `queue` only.
    private var format: CMVideoFormatDescription?
    private var size: CGSize?
    private var onSize: @MainActor (CGSize) -> Void = { _ in }
    private var onNeedKeyframe: () -> Void = {}

    init() {
        layer.videoGravity = .resizeAspect
    }

    /// The core may be the last to let go, on a thread of its own. A layer ends on the main thread.
    deinit {
        DispatchQueue.main.async { [layer] in _ = layer }
    }

    /// Pictures can come before the session page is ready to hear about them.
    func start(onSize: @escaping @MainActor (CGSize) -> Void, onNeedKeyframe: @escaping () -> Void) {
        queue.async {
            self.onSize = onSize
            self.onNeedKeyframe = onNeedKeyframe
            if let size = self.size { DispatchQueue.main.async { onSize(size) } }
        }
    }

    func render(_ frame: FfiFrame) {
        queue.async { [weak self] in self?.show(frame) }
    }

    private func tellSize(_ frame: FfiFrame) {
        let size = CGSize(width: Int(frame.width), height: Int(frame.height))
        guard size != self.size else { return }
        self.size = size
        let onSize = onSize
        DispatchQueue.main.async { onSize(size) }
    }

    private func show(_ frame: FfiFrame) {
        let units = AnnexB.split(frame.data)
        if frame.keyframe, let newFormat = Self.format(from: units) {
            format = newFormat
        }
        guard let format else {
            onNeedKeyframe()
            return
        }
        tellSize(frame)
        let pictureUnits = units.filter {
            let type = AnnexB.nalType($0)
            return type != AnnexB.sequenceParameterSet && type != AnnexB.pictureParameterSet
        }
        guard let sample = Self.sample(AnnexB.lengthPrefixed(pictureUnits), format: format) else { return }
        if layer.status == .failed {
            layer.flush()
            onNeedKeyframe()
        }
        layer.enqueue(sample)
    }

    private static func format(from units: [Data]) -> CMVideoFormatDescription? {
        guard let sps = units.first(where: { AnnexB.nalType($0) == AnnexB.sequenceParameterSet }),
              let pps = units.first(where: { AnnexB.nalType($0) == AnnexB.pictureParameterSet }) else {
            return nil
        }
        var format: CMVideoFormatDescription?
        let status = sps.withUnsafeBytes { spsBytes in
            pps.withUnsafeBytes { ppsBytes -> OSStatus in
                guard let spsPointer = spsBytes.bindMemory(to: UInt8.self).baseAddress,
                      let ppsPointer = ppsBytes.bindMemory(to: UInt8.self).baseAddress else {
                    return kCMFormatDescriptionError_InvalidParameter
                }
                return CMVideoFormatDescriptionCreateFromH264ParameterSets(
                    allocator: kCFAllocatorDefault,
                    parameterSetCount: 2,
                    parameterSetPointers: [spsPointer, ppsPointer],
                    parameterSetSizes: [sps.count, pps.count],
                    nalUnitHeaderLength: 4,
                    formatDescriptionOut: &format
                )
            }
        }
        return status == noErr ? format : nil
    }

    private static func sample(_ payload: Data, format: CMVideoFormatDescription) -> CMSampleBuffer? {
        guard !payload.isEmpty else { return nil }
        var block: CMBlockBuffer?
        guard CMBlockBufferCreateWithMemoryBlock(
            allocator: kCFAllocatorDefault, memoryBlock: nil, blockLength: payload.count,
            blockAllocator: kCFAllocatorDefault, customBlockSource: nil, offsetToData: 0,
            dataLength: payload.count, flags: 0, blockBufferOut: &block
        ) == noErr, let block else { return nil }

        let copied = payload.withUnsafeBytes { bytes -> OSStatus in
            guard let base = bytes.baseAddress else { return kCMBlockBufferBadPointerParameterErr }
            return CMBlockBufferReplaceDataBytes(
                with: base, blockBuffer: block, offsetIntoDestination: 0, dataLength: payload.count
            )
        }
        guard copied == noErr else { return nil }

        var sample: CMSampleBuffer?
        var sizes = [payload.count]
        guard CMSampleBufferCreateReady(
            allocator: kCFAllocatorDefault, dataBuffer: block, formatDescription: format,
            sampleCount: 1, sampleTimingEntryCount: 0, sampleTimingArray: nil,
            sampleSizeEntryCount: 1, sampleSizeArray: &sizes, sampleBufferOut: &sample
        ) == noErr, let sample else { return nil }

        // Live video: show each frame as soon as it is decoded.
        if let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true),
           CFArrayGetCount(attachments) > 0 {
            let dictionary = unsafeBitCast(CFArrayGetValueAtIndex(attachments, 0), to: CFMutableDictionary.self)
            CFDictionarySetValue(
                dictionary,
                Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
                Unmanaged.passUnretained(kCFBooleanTrue).toOpaque()
            )
        }
        return sample
    }
}
