# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-19

First release under the new name, rewritten from the Python app Valorant Res Changer.

### Changed

- Renamed from Valorant Res Changer to Valorant Resolution Changer.
- Rewritten in Rust. It's now one `.exe` that doesn't need Python, and it starts faster.
- New interface with dark and light themes, a bar showing the current display mode, tabs, and the aspect ratio under every resolution.
- New app icon.
- GPU detection and opening the GPU software run in the background, so the window doesn't freeze while they work.

### Added

- An About tab with the version, links to the repository and issue tracker, an update check, and a button that opens the data folder.
- Valorant setup steps in the Help tab.
- If you add a resolution in your GPU driver while the app is open, the app sees it without a restart.
- You can type a resolution with Arabic-Indic digits.

### Fixed

- A custom stretched resolution for the hotkey stays saved after a restart. It used to reset to 1920x1080.
- Broken entries in `config.json` are skipped instead of crashing the app.

Settings from the Python app carry over. On first run, `config.json` is copied from `%LOCALAPPDATA%\Valorant Res Changer` to `%LOCALAPPDATA%\Valorant Resolution Changer`.

[1.0.0]: https://github.com/oMoath/valorant-resolution-changer/releases/tag/v1.0.0
