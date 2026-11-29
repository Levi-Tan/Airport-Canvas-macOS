// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "AirportCanvas",
    platforms: [.macOS(.v14)],
    targets: [
        .systemLibrary(name: "AirportCore", path: "macOS/Bridge"),
        .executableTarget(
            name: "AirportCanvas", dependencies: ["AirportCore"], path: "macOS/Sources",
            linkerSettings: [
                .unsafeFlags(["-L", "target/release"]),
                .linkedLibrary("airport_canvas_core"),
                .linkedFramework("AppKit"), .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"), .linkedLibrary("resolv")
            ]
        )
    ]
)
