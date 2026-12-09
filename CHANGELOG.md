# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

<!-- next-header -->
## [Unreleased] - ReleaseDate

## [0.9.1] - 2026-12-09

### Changed
- Update yanked pin-project-lite to 0.2.19

### Documentation
- Drop 0.8.0 entries repeated in the 0.9.0 changelog

## [0.9.0] - 2026-12-09

### Added
- Group processes by name with summed CPU and memory
- Remember process view and refresh interval across restarts

## [0.8.0] - 2026-12-04

### Added
- Remember process sort across restarts

### Changed
- Exclude docs from crate package

## [0.7.0] - 2026-11-17

### Added
- Add shortcut to toggle PID column

### Changed
- Render process commands in white

## [0.6.0] - 2026-11-05

### Added
- Add disk and network IO panel

### Changed
- Run tests with cargo-nextest
- Run nextest on Linux only

## [0.5.0] - 2026-10-30

### Added
- Toggle full command line vs program name with `p`
- Keep process rankings stationary unless following
- Btop-style process colors
- Install toppy executable as tp

### Changed
- Ignore .claude directory

### Fixed
- List processes, not threads, on Linux
- Make process monitoring and terminal handling reliable
- Make selected process rows readable and full-width
- Keep process rows uniformly bright

## [0.4.0] - 2026-07-25

### Added
- Remember CPU per-core view across restarts

## [0.3.0] - 2026-06-16

### Changed
- Enable LTO, single codegen unit, strip, panic=abort
- Cache command strings + lowercase keys, narrow startup refresh
- Drain child lists into TreeNode instead of cloning them
- Cache the flattened tree on App and only rebuild in tree mode
- Render meter bars straight into the ratatui Buffer
- Tighter width math in row renderers + truncate_to_width fast path
- Handle input before redrawing, and coalesce queued events

### Documentation
- Refresh footprint numbers after the perf stack

## [0.2.0] - 2026-06-13

### Changed
- Add a terminal screenshot to the README.
- Replace generated README screenshot with a real capture.
- Document crates.io install as the primary README path.
- Release scripts
- Refine project description and add crates.io repository metadata.
- Updated readme

## [0.1.0] - 2026-06-13

### Added
- Initial release: colorful terminal system monitor (CPU, memory, swap, process table)
- Process sorting, filtering, kill menu, tree view, and help overlay
- Makefile for build, install, test, and lint workflows

### Changed
- Collapse CPU panel to a single average row by default (`c` expands per-core bars)
- Polish meters, status bar, and help overlay with a richer color theme
- Right-align memory and swap used/total labels in meter suffixes

### Fixed
- README clone URL points at the GitHub repository
- CPU meter closing bracket layout when percentage is shown inside the bar

### Documentation
- README footprint notes for release binary size and idle RSS

<!-- next-url -->
[Unreleased]: https://github.com/cesarferreira/toppy/compare/v0.9.1...HEAD
[0.9.1]: https://github.com/cesarferreira/toppy/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/cesarferreira/toppy/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/cesarferreira/toppy/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/cesarferreira/toppy/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/cesarferreira/toppy/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/cesarferreira/toppy/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/cesarferreira/toppy/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/cesarferreira/toppy/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/cesarferreira/toppy/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/cesarferreira/toppy/releases/tag/v0.1.0
