# Blackscreen Wasted

A PengVIn mod for GTA VI that replaces the Wasted screen with a black, silent screen.

## What it does

- Covers the screen in black as soon as your character dies.
- Mutes the game's audio.
- Restores picture and sound about one second after you respawn.

## Requirements

- PengVIn on Linux, running title version 1.0.2.1
- PipeWire or PulseAudio, with the `pactl` command

## Installation

1. Copy `mod.toml` and `libblackscreen_wasted.so` into `~/.local/share/PengVIn/mods/blackscreen-wasted/`. If you use another mods folder, copy them there.
2. In the PengVIn Launcher, open **Mods** and enable **Blackscreen Wasted**.
3. Restart the game.

Disable other mods that change the death sequence, such as Wasted Extender.

## Building from source

From the repository root:

```sh
cargo build --release -p blackscreen-wasted
```

The library is written to `target/release/libblackscreen_wasted.so`, and `mod.toml` is in `mods/blackscreen-wasted/`.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| The mod doesn't appear or load | Check its status in the Launcher's **Mods** tab. |
| The screen is black but you still hear sound | Check that `pactl` works, then look for `audio:` lines in `.pengvin/logs/blackscreen-wasted.log` inside your mods folder. |
| The game stays muted | Unmute it in your system's volume mixer. |

## How it works

The mod checks on each game tick whether the player is dead, draws a black overlay, and uses `pactl` to mute the `pengvin-audio` stream. It doesn't patch or hook the game's memory.