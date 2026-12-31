# Frame Trap

**CH-03 // Tempo-Synced Time & Gate Engine** by Detra Audio

*Inspired by [LDER](https://x.com/respectyourLDER), who wished Ableton had Gross Beat.*

![Frame Trap UI](assets/ui_preview.png)

Frame Trap is a free, open-source tempo-synced time and volume/gate shaper for **Ableton Live, FL Studio, and REAPER**, available as **VST3** and **CLAP** on Windows, macOS (Apple Silicon and Intel), and Linux.

It records incoming audio into a tempo-locked loop buffer and plays it back through editable time curves (half-speed, reverse, stutters, tape stops, scratches) and volume/gate curves (sidechain pumps, trance gates, rhythmic chops).

## Highlights

- **252 original presets across 7 banks**: 4 Time banks (CH-03 Essentials, Combo & Glitch, Turntable & Crate, Boss Phase & Chaos) and 3 Volume/Gate banks (Sidechain & Pump, Arcade & Trance Gates, MPC & Rhythmic Chops).
- **36-slot Sanwa-style pad matrices** for Time and Volume, with instant or quantized switching.
- **MIDI slot triggering**: notes `C1-B3` select Time slots, `C4-B6` select Volume slots, with Trigger Sync.
- **Curve editor** with per-segment curve modes, hold, smooth, and tension controls, plus grid snap for straight divisions (`1/4`, `1/8`, `1/16`, `1/32`) and triplets (`1/4T`, `1/8T`, `1/16T`, `1/32T`).
- **Live CRT waveform ghost**: the real-time input waveform drawn behind the editable curve grid, with a live playhead.

## Features beyond the basics

- **Bass-Safe LR4 split** (40 to 500 Hz): keeps sub-bass clean and phase-aligned while mids and highs get time-warped or gated.
- **Clickless de-click crossfader** (0 to 25 ms): a dual read-head raised-cosine crossfade that removes clicks on sharp stutters and slot switches.
- **Flexible loop lengths**: 1/2 bar, 1 bar, 2 bars, or 4 bars.
- **HOST / FREE transport sync**: HOST (default) slaves the playhead to your DAW, so stopping playback parks the playhead and passes clean dry audio. FREE keeps running at project tempo while the transport is stopped, for playing live through the effect.
- **Salt & Pepper FX**: Tape Drive, stereo Wow & Flutter, bipolar DJ Tilt Filter, and stereo Smear diffusion.
- **Mutate**: one-click pattern variation for the current curve.

## Download

Grab the latest build from the [Releases page](https://github.com/bdtra/frame-trap/releases/latest):

| Platform | File |
| --- | --- |
| Windows x64 | `Frame-Trap-Windows-x64.zip` |
| macOS Apple Silicon | `Frame-Trap-macOS-AppleSilicon.zip` |
| macOS Intel | `Frame-Trap-macOS-Intel.zip` |
| Linux x64 | `Frame-Trap-Linux-x64.zip` |

Each zip contains `Frame Trap.vst3` and `Frame Trap.clap`.

## Install

### macOS

1. Unzip the download for your Mac (Apple Silicon or Intel).
2. Copy `Frame Trap.vst3` to `~/Library/Audio/Plug-Ins/VST3/` (or `/Library/Audio/Plug-Ins/VST3/` for all users).
3. Copy `Frame Trap.clap` to `~/Library/Audio/Plug-Ins/CLAP/` (or `/Library/Audio/Plug-Ins/CLAP/`).
4. The builds are unsigned open-source binaries, so macOS may quarantine them. Clear the quarantine flag once:

   ```sh
   xattr -cr ~/Library/Audio/Plug-Ins/VST3/"Frame Trap.vst3" ~/Library/Audio/Plug-Ins/CLAP/"Frame Trap.clap"
   ```

5. Rescan plugins in your DAW.

### Windows

1. Unzip `Frame-Trap-Windows-x64.zip`.
2. Copy `Frame Trap.vst3` to `C:\Program Files\Common Files\VST3\`.
3. Copy `Frame Trap.clap` to `C:\Program Files\Common Files\CLAP\`.
4. If Windows SmartScreen warns about the downloaded zip (the binaries are unsigned), choose to keep the file before extracting.
5. Rescan plugins in your DAW.

### Linux

1. Unzip `Frame-Trap-Linux-x64.zip`.
2. Copy `Frame Trap.vst3` to `~/.vst3/`.
3. Copy `Frame Trap.clap` to `~/.clap/`.
4. Rescan plugins in your DAW.

## Usage tips

- **Sync**: choose when a slot change takes effect (Instant, or quantized to 1/4 beat, 1 beat, or 1 bar).
- **Loop**: sets the pattern length (1/2, 1, 2, or 4 bars).
- **HOST / FREE**: see Features above.
- **Bass-Safe**: turn it on to leave the low end untouched while the highs are chopped.
- **MIDI**: route a MIDI track or controller to the plugin to switch slots from notes `C1-B3` (Time) and `C4-B6` (Volume).

## Build from source

Requirements: a recent stable [Rust](https://rustup.rs/) toolchain. On Linux, also install the GUI/audio development packages:

```sh
sudo apt-get install -y libasound2-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev pkg-config libxcb1-dev libxcb-dri2-0-dev libxcb-icccm4-dev
```

Then:

```sh
git clone https://github.com/bdtra/frame-trap.git
cd frame-trap
cargo xtask bundle frame_trap --release
```

The bundled plugins are written to `target/bundled/`.

On macOS you can build a universal (Apple Silicon + Intel) bundle with:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask bundle-universal frame_trap --release
```

Run the tests with `cargo test --lib`.

## License

MIT License, Copyright (c) 2026 Detra Audio. See [LICENSE](LICENSE).

Frame Trap is an independent project by Detra Audio and is not affiliated with or endorsed by any other plugin developer.
