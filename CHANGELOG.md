# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0](https://github.com/water-rs/chart/compare/v0.3.0...v0.4.0) - 2026-12-12

### Added

- *(accessibility)* expose chart summary and mark elements
- *(chart)* [**breaking**] draw charts with the waterui Canvas API
- [**breaking**] implement the response-geometry layout query
- port to the render-target-neutral recording contract ([#33](https://github.com/water-rs/chart/pull/33))

### Fixed

- *(chart)* skip non-finite data points instead of panicking
- *(lint)* satisfy clippy 1.99 suboptimal_flops
- repin hydrolysis to 14d5e231, m3 to fcb8b9e8; patch all registry waterkit crates to 123b0581
- *(ci)* pin the toolchain without disarming the MSRV leg ([#26](https://github.com/water-rs/chart/pull/26))

### Other

- update waterui git pin for hydrolysis-glass 0.1.0
- [**breaking**] release v0.4.0 against waterui 0.6.0
- allow waterui 0.6.x in dependency version requirements
- grant actions:read and refresh lockfile for visual-gallery
- render chart examples as #[preview] through visual-gallery
- restore hydrolysis-m3 patch branch to main
- update Cargo.lock for nami 0.14.0
- bump nami requirement to 0.14 and drop git patch
- update lockfile and Binding::container for waterui main
- Merge remote-tracking branch 'origin/main' into fix/85-into-signal
- restore split-repo patch pins to main
- update lockfile and map-gpu pin for waterui main
- point waterui and particle dependencies back to main
- combine sync/waterui-signal with sync/waterui-animation
- update lockfile and test call sites for waterui main
- import IntoSignalF32 and flatten_signal from waterui-signal
- *(deps)* remove unused block patch override
- replace apt linux-deps action with shared Nix setup-linux-deps
- adopt Angle, position builders, and grid_row from waterui
- *(chart)* [**breaking**] use theme tokens and reactive Color signals for chart colors
- *(chart)* [**breaking**] remove dead data and animation types and follow signal Animation
- *(chart)* [**breaking**] rename ViewExt-colliding builder methods
- *(canvas)* use typed OnEvent hover constructors
- *(tests)* switch a11y_state_signal calls to a11y_state
- *(axes)* use Text::font_size instead of Text::size
- bump MSRV to 1.100 matching bumped dependencies
- *(tooltip)* [**breaking**] migrate Tooltip to point CornerRadius and sync waterui
- *(charts)* drop GesturePoint import before waterui#4464
- *(axes)* use FontWeight::Bold instead of zero-arg Text::bold()
- use packages, gpu-features, and nextest-args inputs for visual-gallery
- integrate reusable visual-gallery workflow from water-rs/.github
- point waterui deps back to main
- *(deps)* depend on waterui-accessibility and waterui-interaction
- consume waterui's realized stretch axis from main
- build against the waterui revision that reads stretch axes from realized nodes
- [**breaking**] drop the View::stretch_axis overrides
- switch water-rs git dependencies and workflow refs from dev to main ([#61](https://github.com/water-rs/chart/pull/61))
- *(deps)* point migrated Batch 2 git dependencies to main ([#58](https://github.com/water-rs/chart/pull/58))
- update release-plz rev for Rust 1.100 compatibility
- release from main and retire dev ([#53](https://github.com/water-rs/chart/pull/53))
- restore the Hydrolysis test fonts from the Actions cache
- *(deps)* point migrated Batch 1 git dependencies to main ([#49](https://github.com/water-rs/chart/pull/49))
- *(chart)* derive each chart's frame from a CanvasSize
- follow the split repositories' dev again
- authenticated font downloads and cached dxc
- follow the framework's dev for response geometry
- lock the response-geometry framework branch
- follow waterui dev's toolchain floor and windows resolution
- read waterui structs through their accessors
- consume the framework and canvas from their dev branches
- keep gpu-allocator on windows 0.62 to match wgpu-hal
- lock the framework at its rebased nami 0.13 head
- lock the sibling components at their nami 0.13 heads
- [**breaking**] move to nami 0.13 and the migrated framework
- pass the release pull request's gate without CI
- [**breaking**] move the patch table to nami 0.12
- require nami 0.12
- *(deps)* pin waterui to dev at 46552dd30 ([#34](https://github.com/water-rs/chart/pull/34))
- *(deps)* pin hydrolysis, hydrolysis-m3 and video-gpu at the repinned heads
- pin cherenkov to 52236561
- install SPIRV-Tools through the shared Linux deps action
- install SPIRV-Tools for cherenkov-gpu's shader build on non-Apple legs
- repin to the Cherenkov cutover base
- repin the vello fork to the glifo canonical-location fix
- repin water-rs dependencies to merged dev heads
- repin water-rs dependencies to unified migration heads
- repin hydrolysis to accessibility import fix
- refresh lockfile for final branch revs
- repin migrated dependency branch heads
- rustfmt on migrated files
- [**breaking**] migrate to nami snapshot API
- consume the 0.5.0 framework wave from crates.io ([#25](https://github.com/water-rs/chart/pull/25))

## [0.2.0](https://github.com/water-rs/chart/compare/v0.1.0...v0.2.0) - 2026-09-11

### Added

- *(testing)* [**breaking**] quiescence-driven waits, virtual frame clock, orthogonal theme/mode, panicking interactions

### Fixed

- *(ci)* install the same Linux packages for the release preflight
- *(release)* verify registry-only package graph
- clear the pre-existing red on dev CI
- *(chart)* [**breaking**] one reactive ChartAxes and full-precision candle timestamps
- *(layout)* [**breaking**] stop losing a view's stretch axis when it is erased
- *(layout)* [**breaking**] count a column's growing children in its own height
- fix repository rule violations and refresh documentation
- fix chart transition rendering performance

### Other

- link the test graph to the waterui 0.4 release commit
- *(deps)* waterui-graphics 0.4 (and waterui-text/-testing 0.4 where used)
- resolve gpu-allocator against windows 0.62, as wgpu-hal does
- depend on the released waterui crates instead of the monorepo dev branch
- update Linux package matrix and add dxc on Windows
- setup standalone crate files, CI workflows, and release-plz
- [**breaking**] ungate Scene2D from the GPU stack and drop its Vello escape hatches
- ship the licence texts in every published crate
- clear the rustdoc warnings
- *(waterui-chart)* compile every doc example
- format audit-fix files with the workspace rustfmt
- Give the scroll region its content, and the rest of dev's red CI
- Format the workspace
- *(tests)* finish chart macro migration (readout_layout + support helper)
- *(tests)* [**breaking**] migrate hand-written builder tests to #[waterui::test]
- Use fused math in chart geometry
- Make reactivity precise across renderers
- clean up clippy warnings across the workspace
- Lean dependency graph for embedded: gpu/widgets/gestures features
- Fix Hydrolysis example rendering and macOS acceptance
- Fix chart accessibility node duplication
- Restore WaterUI CI gates and reactive map API
- reorganize the project
