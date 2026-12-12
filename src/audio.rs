#![cfg_attr(not(has_audio), allow(dead_code))]
//! Procedurally synthesised Nordic sound effects (coins, dice clatter, horn, UI click, win/lose).
//! Decoded only after the first user gesture.

#[cfg(has_audio)]
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
#[cfg(has_audio)]
use std::sync::{Arc, Mutex};

const RATE: u32 = 22050;

#[derive(Clone, Copy)]
pub enum Sfx {
    Click,
    Coin,
    Build,
    Dice,
    Conquer,
    Win,
    Lose,
}

#[cfg(has_audio)]
struct Bank {
    click: Sound,
    coin: Sound,
    build: Sound,
    dice: Sound,
    conquer: Sound,
    win: Sound,
    lose: Sound,
}

pub struct Audio {
    pub muted: bool,
    started: bool,
    #[cfg(has_audio)]
    bank: Arc<Mutex<Option<Bank>>>,
}

impl Audio {
    pub fn new(muted: bool) -> Self {
        Audio {
            muted,
            started: false,
            #[cfg(has_audio)]
            bank: Arc::new(Mutex::new(None)),
        }
    }

    pub fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        #[cfg(has_audio)]
        {
            let slot = self.bank.clone();
            macroquad::experimental::coroutines::start_coroutine(async move {
                async fn ld(data: Vec<u8>) -> Option<Sound> {
                    load_sound_from_bytes(&data).await.ok()
                }
                let bank = Bank {
                    click: ld(wav(&synth_click())).await?,
                    coin: ld(wav(&synth_coin())).await?,
                    build: ld(wav(&synth_build())).await?,
                    dice: ld(wav(&synth_dice())).await?,
                    conquer: ld(wav(&synth_conquer())).await?,
                    win: ld(wav(&synth_win())).await?,
                    lose: ld(wav(&synth_lose())).await?,
                };
                if let Ok(mut s) = slot.lock() {
                    *s = Some(bank);
                }
                Some(())
            });
        }
    }

    pub fn set_muted(&mut self, m: bool) {
        self.muted = m;
    }

    pub fn play(&self, sfx: Sfx) {
        if self.muted {
            return;
        }
        #[cfg(has_audio)]
        {
            let Ok(bank) = self.bank.lock() else { return };
            if let Some(b) = bank.as_ref() {
                let (s, v) = match sfx {
                    Sfx::Click => (&b.click, 0.35),
                    Sfx::Coin => (&b.coin, 0.45),
                    Sfx::Build => (&b.build, 0.50),
                    Sfx::Dice => (&b.dice, 0.55),
                    Sfx::Conquer => (&b.conquer, 0.60),
                    Sfx::Win => (&b.win, 0.65),
                    Sfx::Lose => (&b.lose, 0.60),
                };
                play_sound(s, PlaySoundParams { looped: false, volume: v });
            }
        }
        #[cfg(not(has_audio))]
        let _ = sfx;
    }
}

pub fn wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn tone(dur: f32, mut f: impl FnMut(f32) -> f32) -> Vec<i16> {
    let n = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let v = f(t).clamp(-1.0, 1.0);
        out.push((v * 26000.0) as i16);
    }
    out
}

pub fn synth_click() -> Vec<i16> {
    tone(0.045, |t| {
        let env = (1.0 - t / 0.045).powi(2);
        (t * 740.0 * std::f32::consts::TAU).sin() * env * 0.5
    })
}

pub fn synth_coin() -> Vec<i16> {
    tone(0.16, |t| {
        let freq = if t < 0.06 { 987.77 } else { 1318.5 };
        let env = (1.0 - t / 0.16).powi(2);
        (t * freq * std::f32::consts::TAU).sin() * env * 0.55
    })
}

pub fn synth_build() -> Vec<i16> {
    tone(0.18, |t| {
        let freq = 260.0 + t * 880.0;
        let env = (1.0 - t / 0.18).sqrt();
        (t * freq * std::f32::consts::TAU).sin() * env * 0.45
    })
}

pub fn synth_dice() -> Vec<i16> {
    let mut seed = 0x1234_5678u32;
    tone(0.22, move |t| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
        let tap1 = (-((t - 0.02).max(0.0) * 80.0)).exp();
        let tap2 = (-((t - 0.09).max(0.0) * 85.0)).exp();
        let tap3 = (-((t - 0.16).max(0.0) * 95.0)).exp();
        noise * (tap1 + tap2 * 0.8 + tap3 * 0.6) * 0.55
    })
}

pub fn synth_conquer() -> Vec<i16> {
    tone(0.32, |t| {
        let freq = if t < 0.14 { 392.0 } else { 523.25 };
        let env = (1.0 - t / 0.32).max(0.0);
        let s1 = (t * freq * std::f32::consts::TAU).sin();
        let s2 = (t * freq * 1.5 * std::f32::consts::TAU).sin() * 0.35;
        (s1 + s2) * env * 0.5
    })
}

pub fn synth_win() -> Vec<i16> {
    tone(0.60, |t| {
        let freq = if t < 0.15 {
            523.25
        } else if t < 0.30 {
            659.25
        } else {
            783.99
        };
        let env = (1.0 - t / 0.60).max(0.0).sqrt();
        (t * freq * std::f32::consts::TAU).sin() * env * 0.55
    })
}

pub fn synth_lose() -> Vec<i16> {
    tone(0.55, |t| {
        let freq = if t < 0.25 { 329.63 } else { 246.94 };
        let env = (1.0 - t / 0.55).max(0.0);
        (t * freq * std::f32::consts::TAU).sin() * env * 0.5
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wav_header_and_samples() {
        let data = wav(&synth_coin());
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(&data[8..12], b"WAVE");
        assert!(data.len() > 100);
    }
}
