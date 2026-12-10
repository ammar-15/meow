# macOS (Apple Silicon): Setup, Presets and First Test

> **Status: experimental and untested on a Mac.** Everything here was written
> without a Mac to run it on. The steps marked **(check)** are the first things
> to confirm on real hardware. Please report what you find, with logs.

LarpCity runs on a Mac the way it runs on Linux: the normal **Windows**
`larp.exe` runs under **Wine**. On Apple Silicon this involves three layers:

- **Rosetta 2** runs the x86-64 code, both larp's and the game's. The game's
  code runs natively inside larp's process, so the whole process has to be
  x86-64.
- **Wine** provides the Windows APIs.
- A **D3D12-to-Metal layer** inside that Wine (for example Apple's D3DMetal)
  runs larp's D3D12 work on the Mac's GPU.

Nothing Mac-specific is built: you use the same release zip as Windows. What is
Mac-specific is the memory preset larp picks when it sees it runs on macOS, the
`larp-mac.sh` launcher, and this guide.

## What you need

| | Minimum | Notes |
|---|---|---|
| Mac | Apple Silicon M1 with **8 GB** | 16 GB is much more comfortable. Intel Macs are not covered. |
| macOS | A version where Rosetta 2 runs AVX2 code **(check)** | `./larp-mac.sh doctor` shows what Rosetta reports. |
| Wine | A macOS Wine with a D3D12-to-Metal layer (D3DMetal / Game Porting Toolkit, or CrossOver) **(check)** | Not shipped with LarpCity. D3DMetal is Apple's closed-source component with its own licence terms. |
| Disk | The game folder, plus about 10 GB for `cache/` | The first start writes a large shader cache. |
| Game | Your own unpacked copy (`game_scarlett_master.exe` + `.rpf` files) | Same as on Windows. |

The game needs **ray tracing** (DXR). larp stops with exit code `78`
(`host device: unsupported GPU`) when the D3D12 layer reports none. Whether
your Mac's D3D12-to-Metal layer reports DXR is one of the first things to check
**(check)**.

## Setup

1. Install Rosetta 2: `softwareupdate --install-rosetta --agree-to-license`.
2. Install a macOS Wine that includes D3DMetal, following that project's own
   instructions. Note which one you used, and its version.
3. Unpack the latest **Windows FULL** release zip into a folder, for example
   `~/Larp`. The zip's `.cmd` files are not used on a Mac.
4. Copy [`docs/launchers/macos/larp-mac.sh`](launchers/macos/larp-mac.sh) into
   that folder (next to `bin/`) and make it runnable: `chmod +x larp-mac.sh`.
   If macOS blocks downloaded files, clear the quarantine flag on the folder:
   `xattr -dr com.apple.quarantine ~/Larp`.
5. If your Wine program isn't on `PATH` as `wine64` or `wine`, set
   `LARP_WINE=/path/to/wine64`. The Wine prefix defaults to `~/Larp/wineprefix`
   (set `WINEPREFIX` to use another).
6. `./larp-mac.sh select-game "/path/to/your/game folder"`.

## Playing

```sh
./larp-mac.sh play            # preset by memory, keyboard + mouse
./larp-mac.sh play min pad    # 8 GB preset, Xbox prompts on a controller
./larp-mac.sh play mid ps     # 16 GB preset, PlayStation prompts
```

Input is held until the shader counter at the top reaches 100%. The first start
compiles everything, and it takes much longer on a Mac than on a PC.

## The macOS presets

When larp sees it is running on macOS (Wine reports `Darwin` as the host),
`larp run` picks a preset by the Mac's memory. `LARP_MAC_PRESET` sets it by
hand: `min`, `mid`, `high`, `auto` (the default) or `off`. The launcher passes
the preset you name.

| Preset | For | Output | Frame cap | Textures | Layer memory | `--stream-budget` / `--card-budget` | Console |
|---|---|---|---|---|---|---|---|
| `min` | 8 GB (M1) | 1080p, FSR from ⅔ (≈720p) | **24** | 2 levels down | no kept mips, 256 MB pipeline memory, orphans freed, **one host copy** (`LARP_CARD_COPIES_MB=0`) | 1200 / 3072 MB | Series S |
| `mid` | 16 GB | 1080p, FSR from ⅔ | 30 | 1 level down | 256 MB kept mips, 512 MB pipeline memory, orphans freed, 512 MB of card-side copies | 2500 / 6144 MB | Series S |
| `high` | 24 GB+ | 1440p, FSR from ⅔ | 60 | full | defaults | defaults | Series X |

**A value is only filled in where nothing else chose it.** A variable you set
yourself wins, and so does an option saved in `settings.ini` from the **F10**
menu (it applies from the next start). So you can raise or lower anything in
F10 and the preset stays out of the way. A `--stream-budget` or
`--card-budget` on the command line, or one chosen in the menu, also wins. The
launcher only picks the console (Series S/X).

The presets never turn ray tracing off. The first lines of `play.log` say which
preset was used and exactly what it set (`settings       mac preset: ...`).

### Why these values

- **Memory is shared.** On an M1 the GPU and the CPU use the same RAM, and macOS
  keeps 2–3 GB of it. An 8 GB Mac leaves about 5–6 GB for the game and larp
  together.
- **One copy of title buffers (`LARP_CARD_COPIES_MB=0`).** On a PC larp keeps a
  second copy of big game buffers in the graphics card's memory, up to 1 GB plus
  twins for buffers that shaders write. On unified memory that second copy sits
  in the same RAM, so `min` keeps only the one copy. The log's
  `host device: memory architecture` line shows whether the D3D12 layer reports
  unified memory (`uma=true`).
- **1080p from about 720p.** The game outputs 1080p and draws at two thirds of
  that, then upscales. If FSR doesn't work on Metal **(check)**, set
  `LARP_UPSCALER=off`: the game's own upscaler also draws at two thirds of the
  output.
- **24 fps** is a cap on what the game aims for, which leaves headroom on a base
  M1. F10's frame-rate menu offers 30/40/60, and choosing one there replaces the
  24.

## First test on a Mac (send back the results)

Run these in order and stop at the first that fails. Each step's log is in
`logs/`.

1. **Machine and stack:** `./larp-mac.sh doctor`. Send the whole output: macOS
   version, chip, memory, whether Rosetta reports **AVX2**, the Wine version,
   and whether `larp.exe config` ran. An *illegal instruction* crash here
   points at AVX/AVX2 under Rosetta.
2. **Imports:** `./larp-mac.sh larp census "Z:\path\to\game" --missing`. It
   should print a summary (this checks that larp's own code runs under
   Rosetta + Wine).
3. **D3D12 device and shaders:** `./larp-mac.sh shader-test`. This makes a real
   D3D12 device and builds the game's pipelines on Metal without starting the
   game. Note the counts it prints (translated, validated, pipelines made,
   failed). Many failed pipelines mean the D3D12-to-Metal layer rejects larp's
   shaders.
4. **First frame:** `./larp-mac.sh play min`. Note how long the shader counter
   takes to reach 100%. Before starting, open Activity Monitor → Memory, and
   note *Memory Used*, *Memory Pressure* (green/yellow/red) and *Swap Used* at
   the game's menu and after 5 minutes of play.
   - Exit code `78` (no ray tracing): try once with `LARP_ALLOW_NO_RT=1`. The
     game may stall or crash in 3D scenes without it, so note how far it gets.
5. **FSR on Metal:** in the same run, does the picture look upscaled (sharp
   HUD, softer 3D)? Does `play.log` say FSR is off or failed? If it does, try
   again with `LARP_UPSCALER=off ./larp-mac.sh play min`.
6. **One copy vs. two:** if anything is drawn wrong (missing walls, flickering
   geometry), run once with `LARP_CARD_COPIES_MB=256 ./larp-mac.sh play min`
   and say whether it changes. Also compare memory use between the two runs.
7. **30 minutes:** play 30 minutes. Note the fps at the start and at the end (a
   MacBook Air slows down as it heats up), the worst memory pressure, and any
   stutter. Then `./larp-mac.sh zip-logs` and send the zip.

Send one line per step (pass/fail + the numbers), the terminal output of any
failure, and the zip files.

## Troubleshooting

| What you see | Try |
|---|---|
| `no Wine found` | Set `LARP_WINE` to your Wine's `wine64` program. |
| `illegal instruction` / crash right at start | Rosetta can't run AVX/AVX2 on this macOS version. Update macOS **(check)**. |
| Exit `78`, `unsupported GPU` | The D3D12 layer reports no DXR. See step 4 above. |
| Memory pressure red, heavy swap, stutter | Make sure the `min` preset is in use (first lines of `play.log`). Close other apps. Lower F10 → Texture detail. |
| Missing or wrong geometry | `LARP_CARD_COPIES_MB=256` or `1024` (step 6). |
| Blurry or broken picture with FSR | `LARP_UPSCALER=off`. |
| Wrong preset | `LARP_MAC_PRESET=min` (or `mid`, `high`, `off`). |
