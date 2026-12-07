<img width="1560" height="1370" alt="Screenshot_20261130_201214" src="https://github.com/user-attachments/assets/440dd1a2-ad2f-4769-b7fd-76bdcd105399" />

# Fight Night Round 3 Recomp Launcher

**CachyOS Edition**

![No ROMs or dumped assets](docs/disclaimer-red.svg)

<span style="color:#d32f2f">**Disclaimer: We do not share ROMs, provide ROM downloads, or provide assets dumped from ROMs. This repository contains launcher code only, based on djultra64's original project. You must supply your own game copy, ISO, game data, UI assets and recomp payload.**</span>

This is a simple launcher for the original [Fight Night Round 3 Recomp](https://github.com/djultra64/Fight-Night-Round-3-Recomp) by [djultra64](https://github.com/djultra64). The recomp, patches and game work are theirs. This repo only wraps that work in one Rust GUI launcher so it is easier to set up and play on CachyOS Linux.

No recomp work is claimed here. Please star and support the [original project](https://github.com/djultra64/Fight-Night-Round-3-Recomp).

## What it does

- One executable GUI launcher for the Linux recomp payload
- Verifies your supported USA ISO by SHA-256 and extracts game data
- Saves graphics, controls and folder settings
- Locks play to 720p and 30 FPS, with original, 1x, 2x or 4x filtering and optional FXAA
- Sets X11, disables the RenderDoc capture layer and auto hides the cursor when the game runs
- Checks GitHub releases for launcher updates and can download/apply the update from the GUI
- Includes safe save tools: automatic backup before cheats, backup restore, and a save snapshot/diff helper
- Includes a money cheat (no ratings cheat): Xbox 360 MC02 career/profile saves (confirmed layout + MC02 rehash) and PS3/RPCS3 raw `PROFILES` saves
- Keeps saves, settings, logs and caches outside the executable

## What you need

- CachyOS x86_64 with Vulkan 1.3 and X11 or XWayland
- Python 3.12+
- Your own supported USA Xbox 360 copy of Fight Night Round 3
- About 5 GiB free for extracted game data and caches

Supported ISO SHA-256:

```text
dc8ae0c22f3b95efc8b54cb5ff04e7682f9dc2785f54ecb6f489af7019dd0623
```

Steam Deck should be similar to CachyOS, but it has not been tested by this project.

## Use

1. Download `FNR3-Launcher-CachyOS-x86_64` from Releases.
2. Make it executable: `chmod +x FNR3-Launcher-CachyOS-x86_64`
3. Run it: `./FNR3-Launcher-CachyOS-x86_64`
4. Pick your ISO and game data folder, save settings, then start the game.

The launcher does not download game data. No full game data, ISO or XEX is included.

## Build from source

The source tree contains launcher code only. Game assets, ISO files and the original recomp payload are not included.

1. Download the Linux recomp package from the original project and extract it.
2. Put its files in `payload/` at the repo root, or set `FNR3_PAYLOAD_DIR` to that folder.
3. Supply your own UI assets and generate the raw background:

   ```bash
   python3 tools/prepare_assets.py /path/to/EA05_Body.ttf /path/to/EA05_Title.ttf /path/to/background.png
   ```

   Pillow is required for PNG conversion.

4. Build:

   ```bash
   cargo build --release
   ```

The build reads `payload/` through `.cargo/config.toml`. Nothing is downloaded by this repo.

## Credit and license

Original recomp project and code: [djultra64](https://github.com/djultra64), BSD-3-Clause. This launcher wrapper is also BSD-3-Clause. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Fight Night Round 3 and its assets belong to their rights holders. This project is not affiliated with or endorsed by EA or 2K.

[![Watch 2 hours of gameplay on YouTube](https://img.youtube.com/vi/vxsfMDVzeBA/hqdefault.jpg)](https://youtu.be/vxsfMDVzeBA)
