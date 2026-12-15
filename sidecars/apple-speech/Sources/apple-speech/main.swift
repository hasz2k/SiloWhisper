// ai-transkrypt-apple-speech check <locale>            -> stdout: ok | unsupported | needs-download
// ai-transkrypt-apple-speech transcribe <wav> <locale>  -> stdout: JSON {"segments":[...]}, stderr: "progress N"
// Pola JSON jak TranscriptSegment/TranscriptWord w src-tauri/src/commands/transcribe.rs.
import AVFoundation
import CoreMedia
import Foundation
import Speech

struct Word: Encodable { let start_ms: UInt64; let end_ms: UInt64; let text: String; let p: Float }
struct Segment: Encodable { let start_ms: UInt64; let end_ms: UInt64; let text: String; let words: [Word] }
struct Output: Encodable { let segments: [Segment] }

func ms(_ t: CMTime) -> UInt64 { t.isNumeric && t.seconds > 0 ? UInt64((t.seconds * 1000).rounded()) : 0 }

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("\(message)\n".utf8))
    exit(1)
}

@available(macOS 26.0, *)
func supported(_ id: String) async -> Locale? {
    await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: id))
}

@available(macOS 26.0, *)
func check(_ id: String) async -> String {
    guard let locale = await supported(id) else { return "unsupported" }
    let installed = await SpeechTranscriber.installedLocales
    let tag = locale.identifier(.bcp47)
    return installed.contains { $0.identifier(.bcp47) == tag } ? "ok" : "needs-download"
}

@available(macOS 26.0, *)
func transcribe(path: String, id: String) async throws -> Output {
    guard let locale = await supported(id) else { fail("Język \(id) nie jest obsługiwany przez silnik Apple.") }
    let transcriber = SpeechTranscriber(
        locale: locale,
        transcriptionOptions: [],
        reportingOptions: [],
        attributeOptions: [.audioTimeRange, .transcriptionConfidence]
    )
    if let request = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
        try await request.downloadAndInstall()
    }
    let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
    let total = Double(file.length) / file.processingFormat.sampleRate
    let analyzer = SpeechAnalyzer(modules: [transcriber])

    let collector = Task { () throws -> [Segment] in
        var segments: [Segment] = []
        var lastPercent = -1
        for try await result in transcriber.results {
            let text = String(result.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
            var words: [Word] = []
            for run in result.text.runs {
                guard let range = run.audioTimeRange else { continue }
                let w = String(result.text[run.range].characters).trimmingCharacters(in: .whitespacesAndNewlines)
                if w.isEmpty { continue }
                let p = Float(run.transcriptionConfidence ?? 1)
                words.append(Word(start_ms: ms(range.start), end_ms: ms(range.end), text: w, p: p))
            }
            if !text.isEmpty {
                segments.append(Segment(start_ms: ms(result.range.start), end_ms: ms(result.range.end), text: text, words: words))
            }
            if total > 0 {
                let percent = min(100, Int(result.range.end.seconds / total * 100))
                if percent != lastPercent {
                    lastPercent = percent
                    FileHandle.standardError.write(Data("progress \(percent)\n".utf8))
                }
            }
        }
        return segments
    }

    if let last = try await analyzer.analyzeSequence(from: file) {
        try await analyzer.finalizeAndFinish(through: last)
    } else {
        await analyzer.cancelAndFinishNow()
    }
    return Output(segments: try await collector.value)
}

@available(macOS 26.0, *)
func run(_ args: [String]) async {
    switch (args.count, args.count > 1 ? args[1] : "") {
    case (3, "check"):
        print(await check(args[2]))
    case (4, "transcribe"):
        do {
            let out = try await transcribe(path: args[2], id: args[3])
            let data = try JSONEncoder().encode(out)
            FileHandle.standardOutput.write(data)
            FileHandle.standardOutput.write(Data("\n".utf8))
        } catch {
            fail("Błąd silnika Apple: \(error.localizedDescription)")
        }
    default:
        fail("Użycie: ai-transkrypt-apple-speech check <locale> | transcribe <plik.wav> <locale>")
    }
}

let args = CommandLine.arguments
if #available(macOS 26.0, *) {
    await run(args)
} else if args.count >= 2 && args[1] == "check" {
    print("unsupported")
} else {
    fail("Silnik Apple wymaga macOS 26 lub nowszego.")
}
