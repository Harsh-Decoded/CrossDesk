import AudioToolbox

/// The sound that waits for the loudspeakers: a few small pieces, because what waits here comes late. iOS follows
/// by itself when headphones are plugged in.
final class WaitingSound {
    private let queue: AudioQueueRef
    private let room: Room
    private let pieceSize: Int
    private var isStarted = false

    private static let pieces = 4
    /// Far longer than all pieces take.
    private static let patience = DispatchTimeInterval.milliseconds(500)

    /// A piece has at most `pieceSize` bytes. A second has 48 000 samples for each ear, with 16 bits each.
    init(pieceSize: Int) throws {
        var format = AudioStreamBasicDescription(
            mSampleRate: 48_000, mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kLinearPCMFormatFlagIsSignedInteger | kLinearPCMFormatFlagIsPacked,
            mBytesPerPacket: 4, mFramesPerPacket: 1, mBytesPerFrame: 4,
            mChannelsPerFrame: 2, mBitsPerChannel: 16, mReserved: 0
        )
        let room = Room()
        let threads = DispatchQueue(label: "com.crossdesk.sound", qos: .userInteractive)
        var newQueue: AudioQueueRef?
        let status = AudioQueueNewOutputWithDispatchQueue(&newQueue, &format, 0, threads) { _, played in
            room.add(played)
        }
        guard status == noErr, let newQueue else { throw cannotPlay(status) }
        queue = newQueue
        self.room = room
        self.pieceSize = pieceSize
        // If this fails, `deinit` gives everything back.
        for _ in 0..<Self.pieces {
            var piece: AudioQueueBufferRef?
            let status = AudioQueueAllocateBuffer(queue, UInt32(pieceSize), &piece)
            guard status == noErr, let piece else { throw cannotPlay(status) }
            room.add(piece)
        }
    }

    deinit {
        AudioQueueDispose(queue, true)
    }

    /// Waits until there is room for it. False if nothing is played at the moment.
    func add(_ sound: Data) throws -> Bool {
        guard let piece = room.take(within: Self.patience) else { return false }
        let size = min(sound.count, pieceSize)
        sound.withUnsafeBytes { bytes in
            if let start = bytes.baseAddress { piece.pointee.mAudioData.copyMemory(from: start, byteCount: size) }
        }
        piece.pointee.mAudioDataByteSize = UInt32(size)
        try check(AudioQueueEnqueueBuffer(queue, piece, 0, nil))
        if !isStarted { try check(AudioQueueStart(queue, nil)) }
        isStarted = true
        return true
    }
}

private func check(_ status: OSStatus) throws {
    if status != noErr { throw cannotPlay(status) }
}

private func cannotPlay(_ status: OSStatus) -> PhoneError {
    .Failed(reason: "iOS cannot play the sound (\(status)).")
}

/// The pieces that were played and can be filled again. iOS gives them back on a thread of its own.
private final class Room: @unchecked Sendable {
    private let count = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private var pieces: [AudioQueueBufferRef] = []

    func add(_ piece: AudioQueueBufferRef) {
        lock.withLock { pieces.append(piece) }
        count.signal()
    }

    func take(within time: DispatchTimeInterval) -> AudioQueueBufferRef? {
        guard count.wait(timeout: .now() + time) == .success else { return nil }
        return lock.withLock { pieces.popLast() }
    }
}
