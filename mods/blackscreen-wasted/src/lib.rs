//! Blackscreen Wasted: a black, silent screen from death until respawn.

use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

// Native hashes for title 1.0.2.1, as used by Wasted Extender.
const H_PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const H_IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const H_GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;

/// Stay black this long after respawn, to cover the transition.
const RESPAWN_HOLD: Duration = Duration::from_millis(1000);

#[derive(Default)]
struct State {
    /// Set once the player has been seen alive, so loading screens are ignored.
    armed: bool,
    alive_since: Option<Instant>,
}

struct BlackWasted {
    host: Host,
    black: AtomicBool,
    state: Mutex<State>,
    audio: Mutex<Option<(Sender<bool>, JoinHandle<()>)>>,
}

/// Finds this game's audio streams with `pactl` and mutes or unmutes them.
fn set_muted(muted: bool) -> Result<(), String> {
    let out = Command::new("pactl")
        .env("LC_ALL", "C") // keep the output in English for parsing
        .args(["list", "sink-inputs"])
        .output()
        .map_err(|e| format!("cannot run pactl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);

    let mut found = false;
    for block in text.split("Sink Input #").skip(1) {
        if !block.contains("node.name = \"pengvin-audio\"") {
            continue;
        }
        let Some(index) = block.lines().next() else {
            continue;
        };
        let status = Command::new("pactl")
            .args([
                "set-sink-input-mute",
                index.trim(),
                if muted { "1" } else { "0" },
            ])
            .status()
            .map_err(|e| format!("cannot run pactl: {e}"))?;
        found |= status.success();
    }
    if found {
        Ok(())
    } else {
        Err("no audio stream found for this game".to_owned())
    }
}

impl BlackWasted {
    fn mute(&self, muted: bool) {
        if let Ok(audio) = self.audio.lock()
            && let Some((tx, _)) = audio.as_ref()
        {
            let _ = tx.send(muted);
        }
    }

    /// `None` when there is no player ped to ask about.
    fn player_dead(&self) -> Option<bool> {
        // SAFETY: called from the script tick thread with native-correct cells.
        unsafe {
            let n = self.host.natives();
            let ped = n.call::<2>(H_PLAYER_PED_ID, &[])?;
            if ped == [0, 0] {
                return None;
            }
            let dying = n
                .call::<1>(H_IS_PED_DEAD_OR_DYING, &[ped[0], ped[1], 1])
                .is_some_and(|r| r[0] & 0xFF != 0);
            let health = n.call::<1>(H_GET_ENTITY_HEALTH, &[ped[0], ped[1]])?;
            Some(dying || (health[0] as i64 as i32) <= 0)
        }
    }
}

impl NativeMod for BlackWasted {
    const HAS_OVERLAY: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        // pactl runs on its own thread so the game never waits for it.
        let (tx, rx) = channel::<bool>();
        let worker = thread::spawn(move || {
            for muted in rx {
                if let Err(e) = set_muted(muted) {
                    host.log(LogLevel::Warn, &format!("audio: {e}"));
                }
            }
        });
        Ok(Self {
            host,
            black: AtomicBool::new(false),
            state: Mutex::new(State::default()),
            audio: Mutex::new(Some((tx, worker))),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        host.log(LogLevel::Info, "black-wasted ready");
        Ok(())
    }

    fn tick(&self, _frame: u32, _dt: f64, _player_ready: bool) {
        let Some(dead) = self.player_dead() else {
            return;
        };
        let Ok(mut state) = self.state.lock() else {
            return;
        };

        if dead {
            state.alive_since = None;
            if state.armed && !self.black.swap(true, Ordering::AcqRel) {
                self.mute(true);
                self.host.log(LogLevel::Info, "death: black and muted");
            }
            return;
        }

        if !state.armed {
            state.armed = true;
            // Clears a mute left behind if the game closed while you were dead.
            self.mute(false);
        }
        if self.black.load(Ordering::Acquire) {
            let since = *state.alive_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= RESPAWN_HOLD {
                self.black.store(false, Ordering::Release);
                self.mute(false);
                self.host.log(LogLevel::Info, "respawn: restored");
            }
        }
    }

    fn overlay(&self, surface: &Overlay) {
        if self.black.load(Ordering::Acquire) {
            surface.rect(
                0.0,
                0.0,
                surface.width,
                surface.height,
                [0.0, 0.0, 0.0, 1.0],
                0.0,
            );
        }
    }

    fn shutdown(&self) {
        self.black.store(false, Ordering::Release);
        self.mute(false);
        let audio = self.audio.lock().ok().and_then(|mut a| a.take());
        if let Some((tx, worker)) = audio {
            drop(tx); // ends the worker loop after the queued unmute
            let _ = worker.join();
        }
    }
}

declare_mod!(BlackWasted);
