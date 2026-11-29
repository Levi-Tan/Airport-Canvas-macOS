# Development continuation

The user requested an ongoing autonomous macOS port of Airport Canvas, with an Apple-native UI, limited targeted testing, the original GPL-3.0-only license, and public GitHub releases. The user also explicitly allowed opening new Codex chats to continue the work.

## Current state: 0.7.0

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

1. Apron geometry shipped in 0.6: five vehicle presets, bridge composite with analytic hatch exclusion around the home circle, transfer dashed rows, temporary wait perimeter labels, 76 catalog entries. New `core/src/apron_markings.rs` is a child module of markings; shared hatch clipping serves base templates too. `core/examples/apron.rs` generates Examples/Apron-Markings.ACP and checks ink clearance. Native targeted check: AIRPORT_CANVAS_VERIFY=/tmp/apron-check AIRPORT_CANVAS_VERIFY_APRON=1 <app binary>. Still missing apron kit placement/grouping and full latest stand15 constraints; independent A/B/C/D catalog tools reuse current native stand geometry. Specialized font outlines remain incomplete. Do not claim standards certification.
2. Layered PSD/PPTX, transparent backgrounds and five-mode ZIP shipped in 0.4 via `macOS/Sources/LayeredExport.swift`. Layers are adjacent object paint runs (preserves stack order), cropped RGBA; PPTX layers are picture objects. SVG already embeds calibrated bitmap data with rotation and opacity; README's stale limitation was corrected in 0.5. Native check: AIRPORT_CANVAS_VERIFY=/tmp/export-check AIRPORT_CANVAS_VERIFY_LAYERED=1 <app binary>.
3. Version 0.7: core/src/bounds.rs computes painted bounds including stroked geometry, rotated labels and reference images; scene.export_bounds adds 2% padding clamped to 1–100 m, shared by native formats and SVG. ChartConfiguration reads/writes original chart_f8 fields and preserves unknown keys, with native-only layout options retained separately; adds A5 and auto-aspect paper. Existing upstream chart fields take priority over legacy Mac duplicates so Windows changes are visible. Targeted apron check now verifies small export frame, chart import/save, A5 landscape and original-chart.pdf. Still missing interactive general export crop and full upstream page layout.
4. Fill remaining lighting configurations, reverse guidance branches, logical segment editing, compound stands and bound child objects.

Keep README's limitations honest; do not label the port feature-complete until these gaps are actually closed. Prefer a coherent feature batch, targeted verification, a new tagged preview release, and installation on the Mac. Check GitHub Actions after pushes; `macos-15` is supported, `macos-14` has been retired. Do not include SSH credentials or local authentication helper scripts in the repository.
