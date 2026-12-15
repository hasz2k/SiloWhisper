// swift-tools-version: 6.0
// Pomocnik SiloWhisper: transkrypcja EN/DE silnikiem Apple (SpeechAnalyzer, macOS 26+).
import PackageDescription

let package = Package(
    name: "apple-speech",
    platforms: [.macOS("26.0")],
    targets: [.executableTarget(name: "apple-speech", path: "Sources/apple-speech")]
)
