# Fight Night Round 3 Recomp Launcher

**CachyOS Edition**

This is a simple launcher for the original [Fight Night Round 3 Recomp](https://github.com/djultra64/Fight-Night-Round-3-Recomp) by [djultra64](https://github.com/djultra64). The recomp, patches and game work are theirs. This repo only wraps that work in one Rust GUI launcher so it is easier to set up and play on CachyOS Linux.

No recomp work is claimed here. Please star and support the [original project](https://github.com/djultra64/Fight-Night-Round-3-Recomp).

## What it does

- One executable GUI launcher for the Linux recomp payload
- Verifies your supported USA ISO by SHA-256 and extracts game data
- Saves graphics, controls and folder settings
- Locks play to 720p and 30 FPS, with original, 1x, 2x or 4x filtering and optional FXAA
- Sets X11, disables the RenderDoc capture layer and auto hides the cursor when the game runs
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

## Credit and license

Original recomp project and code: [djultra64](https://github.com/djultra64), BSD-3-Clause. This launcher wrapper is also BSD-3-Clause. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Fight Night Round 3 and its assets belong to their rights holders. This project is not affiliated with or endorsed by EA or 2K.
