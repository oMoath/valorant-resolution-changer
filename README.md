<p align="center">
  <img src="assets/logo.png" width="96" alt="Valorant Resolution Changer logo">
</p>

<h1 align="center">Valorant Resolution Changer</h1>

<p align="center">
  One-click display resolution switcher for Windows, built for stretched resolutions in Valorant.
</p>

<p align="center">
  <a href="https://github.com/oMoath/valorant-resolution-changer/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/oMoath/valorant-resolution-changer?label=release"></a>
  <a href="https://github.com/oMoath/valorant-resolution-changer/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/oMoath/valorant-resolution-changer/actions/workflows/ci.yml/badge.svg"></a>
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-blue">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green"></a>
</p>

<p align="center">
  <img src="docs/screenshot.png" width="420" alt="Valorant Resolution Changer main window">
</p>

Switch your screen resolution with one click or one key. It was made for stretched
resolutions in Valorant, but it works with any game or app. The whole thing is one
small `.exe` written in Rust, so there's nothing to install.

## Features

- 14 preset resolutions (16:9, 4:3, 5:4 and others). The one you're on is highlighted.
- Type any resolution your GPU driver supports. The last six are saved as buttons, and you can right-click one to remove it.
- A hotkey (F1–F12, Insert, Home and a few others) switches between your native and stretched resolution, even while the game has focus.
- Your refresh rate stays the same. If the driver won't accept it at the new resolution, the app tries again without it.
- If your driver doesn't have a resolution yet, the app opens NVIDIA Control Panel, AMD Software or Intel Graphics Software, whichever matches your GPU, so you can add it.
- If you close the app while the hotkey has you on stretched, it switches you back to native.
- Dark and light themes, and a button that checks GitHub for a new version.

## Download

Get `ValorantResolutionChanger.exe` from the [latest release](https://github.com/oMoath/valorant-resolution-changer/releases/latest) and run it. Each release lists a SHA-256 checksum in `SHA256SUMS.txt`.

Requires Windows 10 or 11 (64-bit).

## Using it with Valorant

### One-time setup

1. If you have more than one monitor, open **Device Manager › Monitors** and disable every monitor listed there.
2. In Valorant's video settings, set the aspect ratio method to **Fill**.

### Every match

1. Stay on your native resolution (for example 1920×1080) during agent select and the loading screen.
2. Once you're fully loaded into the game, click your stretched resolution or press your hotkey.
3. Do it again next match, because loading into a new game puts you back on native.

### Hotkey

Open the **Hotkey** tab, pick a key and your native and stretched resolutions, then press **Start hotkey**. From then on the key switches between the two, even in game. Press **Stop hotkey** to turn it off.

### Custom resolutions

The app can only switch to resolutions your GPU driver already knows about. If one gives an error, register it with your driver first:

| GPU | Where |
| --- | --- |
| NVIDIA | NVIDIA Control Panel › Display › Change Resolution › Customize › Create Custom Resolution |
| AMD | AMD Software › Display › Custom Resolutions › Create New |
| Intel | Intel Graphics Software › Display › General › Resolution › + (create custom profile) |

Then type it in the **Custom** box, for example `1440x1080`.

## Troubleshooting

<details>
<summary><b>"Resolution not found"</b></summary>

Windows can only switch to resolutions your GPU driver has registered, and this one isn't on the list yet. Use the button in the popup to open your graphics software and add it as a custom resolution (see the table above).
</details>

<details>
<summary><b>Nothing happens when I click a button</b></summary>

Try running the app as administrator.
</details>

<details>
<summary><b>Black bars or the screen looks wrong after switching</b></summary>

Make sure Valorant's aspect ratio method is **Fill**, and switch only after you're fully loaded into the match. Switching too early gives you black bars.
</details>

<details>
<summary><b>"Could not register F6, it may be in use"</b></summary>

Another program already owns that key. Pick a different key in the Hotkey tab.
</details>

Settings and the log are stored in `%LOCALAPPDATA%\Valorant Resolution Changer` (**About › Open data folder**).

## Building from source

You need [Rust](https://rustup.rs) 1.95 or newer. The default MSVC toolchain needs the
*Desktop development with C++* workload from Visual Studio Build Tools.

```powershell
git clone https://github.com/oMoath/valorant-resolution-changer.git
cd valorant-resolution-changer
cargo build --release
# -> target\release\valorant-resolution-changer.exe
```

Run the checks the CI runs:

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The icon is drawn in code (`src/icon.rs`). After changing it, regenerate `assets/icon.ico` and `assets/logo.png` with `cargo run --example gen_icon`.

### Project layout

| Path | What it does |
| --- | --- |
| `src/main.rs` | Entry point: single-instance check and window setup |
| `src/app.rs` | The user interface |
| `src/display.rs` | Reading and changing the display mode (Win32 `ChangeDisplaySettingsW`) |
| `src/hotkey.rs` | Global hotkey listener (`RegisterHotKey`) |
| `src/config.rs` | `config.json` settings and the log file |
| `src/gpu.rs` | GPU vendor detection and opening the vendor's control panel |
| `src/update.rs` | Update check against GitHub releases |
| `src/theme.rs`, `src/icon.rs` | Colours, fonts and the app icon |

### Releasing

Bump `version` in `Cargo.toml`, update `CHANGELOG.md`, then push a matching tag:

```powershell
git tag v1.0.0
git push origin v1.0.0
```

The [release workflow](.github/workflows/release.yml) builds the exe and publishes the GitHub release.

## Contributing

Bug reports and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and license

Made by Moath. Based on [QuickRes](https://github.com/lxzydev/QuickRes) by lxzy. Released under the [MIT License](LICENSE).

Valorant Resolution Changer is not affiliated with or endorsed by Riot Games. Valorant is a trademark of Riot Games, Inc. The app only changes Windows display settings and never reads or touches the game.
