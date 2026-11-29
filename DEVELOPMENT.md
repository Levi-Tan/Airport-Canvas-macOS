# Development continuation

The user requested an ongoing autonomous macOS port of Airport Canvas, with an Apple-native UI, limited targeted testing, the original GPL-3.0-only license, and public GitHub releases. The user also explicitly allowed opening new Codex chats to continue the work.

## Current state: 0.4.0

- Windows checkout: `C:\Users\cyxba\Project\AirportCanvas`
- Upstream checkout: `C:\Users\cyxba\Project\Airport-Canvas-upstream`
- Public repository: https://github.com/Levi-Tan/Airport-Canvas-macOS
- Mac source checkout: `~/Projects/AirportCanvas`
- Installed app: `~/Applications/Airport Canvas.app`
- Build on the user's Apple Silicon Mac: `bash scripts/build-macos.sh`.
- `core/` is Rust; `macOS/Sources/` is SwiftUI/AppKit with a C ABI bridge.
- `core/src/editing.rs`: movement curves, projection, binding, polygon boolean operations and targeted tests.
- `core/src/surfaces.rs`: buffered pavement, shoulder ordering, edge interruption at neighbouring surfaces.
- `core/src/stands.rs`: A/B/C/D lead-in geometry ported from upstream GPL modules, envelope, bridge/work areas and multiple aircraft stops.
- `core/src/project.rs`: ACP serialization/restoration and canonical bitmap records. Mac-only objects are serialized to `meta.macos_objects`, not unsupported Windows asset kinds.
- `core/examples/showcase.rs` regenerates `Examples/Native-Showcase.ACP` with actual boolean geometry and movements.
- `cargo test` has three focused checks. Optional `AIRPORT_CANVAS_VERIFY=/tmp/output 'dist/Airport Canvas.app/Contents/MacOS/AirportCanvas'` checks real AppKit rendering and exports.
- Both the showcase and a Mac-saved ACP passed the original `AirportScene` validator in Windows Python with the upstream directory on `sys.path`. This requires existing `shapely` and `numpy`, not PySide6. Python is not an app runtime dependency.

## Next substantive work

1. Continue extended apron marking families and special figure variants. The 0.3 batch implements 61 base catalog templates in `core/src/markings.rs`, shared JSON defaults / editable fields, native `Markings.swift`, and an editable gallery. Still missing separate LEAD_IN_A/B/C/D catalog tools, unguided stop board, hydrant, jet-blast triangle, latest MAX_SPAN panel variant, specialized font outlines and apron_markings extensions. Do not claim standards certification.
2. Layered PSD/PPTX, transparent backgrounds and five-mode ZIP shipped in 0.4 via `macOS/Sources/LayeredExport.swift`. Layers are adjacent object paint runs (preserves stack order), cropped RGBA; PPTX layers are picture objects. PSD includes Unicode names and flattened RGBA composite. ZIP includes PNG/SVG/PDF per mode, ACP and manifest. Native check: AIRPORT_CANVAS_VERIFY=/tmp/export-check AIRPORT_CANVAS_VERIFY_LAYERED=1 <app binary>. SVG bitmap embedding and original chart configuration interoperability remain work.
3. Improve original chart layout interoperability and interactive placement/crop tools.
4. Fill remaining lighting configurations, reverse guidance branches, logical segment editing, compound stands and bound child objects.

Keep README's limitations honest; do not label the port feature-complete until these gaps are actually closed. Prefer a coherent feature batch, targeted verification, a new tagged preview release, and installation on the Mac. Check GitHub Actions after pushes; `macos-15` is supported, `macos-14` has been retired. Do not include SSH credentials or local authentication helper scripts in the repository.
