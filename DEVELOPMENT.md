# Development continuation

The user requested an ongoing autonomous macOS port of Airport Canvas, with an Apple-native UI, limited targeted testing, the original GPL-3.0-only license, and public GitHub releases. The user also explicitly allowed opening new Codex chats to continue the work.

## Current state: 0.10.0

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
- `cargo test` has six focused checks. Optional `AIRPORT_CANVAS_VERIFY=/tmp/output 'dist/Airport Canvas.app/Contents/MacOS/AirportCanvas'` checks real AppKit rendering and exports.
- Both the showcase and a Mac-saved ACP passed the original `AirportScene` validator in Windows Python with the upstream directory on `sys.path`. This requires existing `shapely` and `numpy`, not PySide6. Python is not an app runtime dependency.

## 0.10 validation and release

- Rust `rounded()` now ports upstream `curve_model.rounded_nodes` + adaptive de Casteljau cubic evaluation (0.03 m tolerance, 0.49 leg clamp, 175° near-reversal and coincident-vertex fallbacks), upgrading both custom remote stand exits and rounded polyline taxiways/stands.
- Rust `stands.rs` exposes `exit_handles` in `render` output plus atomic undoable `move_exit_handle`, `insert_exit_vertex`, and `remove_exit_vertex` ops, and `snap_axis` supports `taxi_only` filtering.
- AppKit `Canvas.swift` draws cyan-bordered white square exit handles in Nodes mode (matching upstream `#008da5`), supports dragging the automatic `FORK` handle or custom `exit_vertices69` handles with live dashed preview, snaps the last custom exit vertex to taxiway centerlines with a `#35bbd3` snap ring (detaching when dragged away), and adds right-click insert/delete exit vertex actions.
- Added 7th Rust unit test (`circular_smoothing_and_exit_handle_editing`) and extended `AIRPORT_CANVAS_VERIFY_EXIT=1` to verify fork/vertex handles, taxiway snap, insert/delete, and undo.

## 0.9 validation and release

- Rust remote exits port stand15 automatic geometry: stop-local fork, station-based parent attachment, left/right/both tangent cubic arms, custom exit_vertices69 endpoints snapped to the parent. Custom corners use the existing approximate rounded curve.
- Native stand inspector offers exit binding at a clicked taxiway station, unbind and an exit settings sheet (direction, station, automatic/custom fork and custom local vertices). Applying a sheet is one replace-asset undo checkpoint. Exit canvas handles remain pending.
- Split remaps exit_asset/exit_station; duplicate maps copied parents and detaches external exit parents; deleting a parent clears its exit references. Entry binding remains independent.
- Examples/Remote-Exits.ACP has four bound stands (both, left, right, drawn). Upstream AirportScene loaded both the example and Mac-saved ACP: 6 assets / 4 exit bindings, with upstream exit path counts 3/2/2/1.
- Six Rust checks passed, including geometry, parent changes, split remapping, undo/redo and ACP roundtrip. Targeted AppKit exit check and 167-object general native verification passed at /tmp/airport-09-exits-final and /tmp/airport-09-general-final; PNG inspected. Run targeted check with AIRPORT_CANVAS_VERIFY_EXIT=1.
- Both 0.8 main/tag GitHub Actions completed successfully. Cleaned only Cargo build artifacts after disk-full; final release build and native checks succeeded with about 2.8 GiB free.

## 0.8 validation and release

- Five Rust checks passed, including complete footprint containment around a boolean hole and kit undo/redo.
- Actual AppKit kit verification passed for a rotated 14-component kit, group selection/rotation/ungroup undo, independent duplicate groups, small-apron skipping and PNG/PDF/SVG/ACP export. Outputs: Mac `/tmp/airport-08-kit-final`.
- General native verification passed: 167-object ACP roundtrip, five PNG/SVG modes, PDF, chart layout, GIF, showcase and hole selection. Outputs: `/tmp/airport-08-general`.
- `Examples/Apron-Kit.ACP` was accepted by the upstream Python `AirportScene` model (15 assets, 1 group). Visual kit PNG inspected; specialized apron lettering is still approximate.
- Version 0.7 main/tag Actions both completed successfully.

## Next substantive work

1. Apron geometry shipped in 0.6: five vehicle presets, bridge composite with analytic hatch exclusion around the home circle, transfer dashed rows, temporary wait perimeter labels, 76 catalog entries. New `core/src/apron_markings.rs` is a child module of markings; shared hatch clipping serves base templates too. `core/examples/apron.rs` generates Examples/Apron-Markings.ACP and checks ink clearance. Native targeted check: AIRPORT_CANVAS_VERIFY=/tmp/apron-check AIRPORT_CANVAS_VERIFY_APRON=1 <app binary>. Apron kit placement/grouping shipped in 0.8; still missing full latest stand15 constraints; independent A/B/C/D catalog tools reuse current native stand geometry. Specialized font outlines remain incomplete. Do not claim standards certification.
2. Layered PSD/PPTX, transparent backgrounds and five-mode ZIP shipped in 0.4 via `macOS/Sources/LayeredExport.swift`. Layers are adjacent object paint runs (preserves stack order), cropped RGBA; PPTX layers are picture objects. SVG already embeds calibrated bitmap data with rotation and opacity; README's stale limitation was corrected in 0.5. Native check: AIRPORT_CANVAS_VERIFY=/tmp/export-check AIRPORT_CANVAS_VERIFY_LAYERED=1 <app binary>.
3. Version 0.7: core/src/bounds.rs computes painted bounds including stroked geometry, rotated labels and reference images; scene.export_bounds adds 2% padding clamped to 1–100 m, shared by native formats and SVG. ChartConfiguration reads/writes original chart_f8 fields and preserves unknown keys, with native-only layout options retained separately; adds A5 and auto-aspect paper. Existing upstream chart fields take priority over legacy Mac duplicates so Windows changes are visible. Targeted apron check now verifies small export frame, chart import/save, A5 landscape and original-chart.pdf. Still missing interactive general export crop and full upstream page layout.
4. Version 0.8: core/src/apron_kit.rs ports 14-component candidate placement with first-edge orientation and complete footprint/region containment (handles concavities and boolean holes), created/skipped results and a single undo checkpoint. Uses original groups/container_id fields; native Airport menu offers kit creation, grouping, select group members and ungroup. Duplicating grouped objects copies their organizational ancestors; deleting a parent detaches surviving hierarchy children. File menu includes Apron-Kit.ACP. Targeted native check: AIRPORT_CANVAS_VERIFY=/tmp/kit-check AIRPORT_CANVAS_VERIFY_KIT=1 <app binary>. Candidate placement is not a reviewed/approved apron plan.
5. Version 0.10 completes remote stand exit canvas handles (fork + custom vertices, taxiway snap/detach, insert/delete) and circular fillet smoothing parity with upstream `curve_model`. Next focus: compound stands, bound child constraints, reverse guidance branches, logical segment editing, remaining lighting configurations, specialized font outlines, general export crop and full upstream chart page layout.

Keep README's limitations honest; do not label the port feature-complete until these gaps are actually closed. Prefer a coherent feature batch, targeted verification, a new tagged preview release, and installation on the Mac. Check GitHub Actions after pushes; `macos-15` is supported, `macos-14` has been retired. Do not include SSH credentials or local authentication helper scripts in the repository.
