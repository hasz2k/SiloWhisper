// swift-tools-version: 6.0
// Pomocnik SiloWhisper: transkrypcja EN/DE silnikiem Apple (SpeechAnalyzer, macOS 26+).
import PackageDescription

let package = Package(
    name: "apple-speech",
    platforms: [.macOS(.v13)],  // uruchamia się też na starszym macOS i odpowiada „unsupported”
    targets: [.executableTarget(name: "apple-speech", path: "Sources/apple-speech")]
)
