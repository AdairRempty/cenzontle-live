//! What sounds at each moment, with or without the voice. Several can take turns, and each one can come out a little higher or
//! lower, so that the same one does not get tiring. The ones of the app are not files: they are calculated when they play, so
//! they belong to nobody else and there is nobody to credit.

use crate::audio::make_wav;
use crate::games::random;
use crate::paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::Path;

const MAX_SOUNDS: usize = 10;
const RATE: u32 = 22_050;
/// How much higher or lower it can come out, by what is chosen in `vary`.
const TONES: [f64; 3] = [0.0, 0.06, 0.25];

/// Moments that can have their own, besides the rules.
pub const MOMENTS: [&str; 21] = [
    "chat",
    "gift",
    "follow",
    "share",
    "likes",
    "subscription",
    "join",
    "goal_diamonds",
    "goal_likes",
    "goal_followers",
    "goal_gift",
    "end",
    "raffle",
    "poll",
    "prediction",
    "race",
    "wheel",
    "duel",
    "auction",
    "quiz",
    "quiz_nobody",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Sounds {
    /// Uploaded files, or those of the app with ":" in front, such as ":bell". No file can be called that.
    pub files: Vec<String>,
    /// One after another; otherwise at random, never the same twice in a row.
    pub in_order: bool,
    /// 0: always the same tone; 1: a little different each time; 2: very different.
    pub vary: u8,
    /// On top of the general one.
    pub volume: u8,
    /// Instead of the voice.
    pub only: bool,
}

impl Default for Sounds {
    fn default() -> Self {
        Sounds { files: vec![], in_order: false, vary: 0, volume: 100, only: false }
    }
}

impl Sounds {
    pub fn normalize(&mut self) {
        self.files.retain(|f| !f.trim().is_empty());
        self.files.truncate(MAX_SOUNDS);
        self.vary = self.vary.min(TONES.len() as u8 - 1);
        self.volume = self.volume.min(100);
        // Without any sound there would be nothing left.
        self.only &= !self.files.is_empty();
    }

    /// `last`: which one came out the last time, for each `who`.
    pub fn pick(&self, last: &mut HashMap<String, usize>, who: &str) -> Option<Clip> {
        let n = self.files.len();
        let i = match (n, last.get(who)) {
            (0, _) => return None,
            (1, _) => 0,
            (_, None) if self.in_order => 0,
            (_, None) => random(n),
            (_, Some(before)) if self.in_order => (before + 1) % n,
            (_, Some(before)) => (before % n + 1 + random(n - 1)) % n,
        };
        if n > 1 {
            last.insert(who.into(), i);
        }
        let reach = TONES[usize::from(self.vary).min(TONES.len() - 1)];
        // As far up as down, as the ear hears it.
        let pitch = (1.0 + reach).powf(random(2001) as f64 / 1000.0 - 1.0);
        Some(Clip { file: self.files[i].clone(), volume: self.volume, pitch })
    }
}

/// One of them, ready to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub file: String,
    pub volume: u8,
    pub pitch: f64,
}

impl Clip {
    /// The WAV, if it still exists.
    pub fn read(&self) -> Option<Vec<u8>> {
        if let Some(name) = self.file.strip_prefix(':') {
            return synthesize(name).map(|s| make_wav(&s, RATE));
        }
        // The name comes from the panel, which only offers uploaded files.
        std::fs::read(paths::files().join(Path::new(&self.file).file_name()?)).ok()
    }
}

/// Adds a tone to `out` that fades out. `shape`: how loud each harmonic is.
fn tone(out: &mut Vec<f64>, start: f64, seconds: f64, from: f64, to: f64, shape: &[f64], fade: f64) {
    let (first, count, rate) = ((start * f64::from(RATE)) as usize, (seconds * f64::from(RATE)) as usize, f64::from(RATE));
    out.resize(out.len().max(first + count), 0.0);
    let mut phase = 0.0;
    for i in 0..count {
        let (t, done) = (i as f64 / rate, i as f64 / count as f64);
        phase += TAU * (from + (to - from) * done) / rate;
        // Neither the start nor the end can click.
        let level = (t / 0.004).min(1.0) * (-t * fade).exp() * ((1.0 - done) * 20.0).min(1.0);
        out[first + i] += level * shape.iter().zip(1..).map(|(a, n)| a * (phase * f64::from(n)).sin()).sum::<f64>();
    }
}

fn synthesize(name: &str) -> Option<Vec<i16>> {
    const SOFT: [f64; 2] = [1.0, 0.2];
    const BRASS: [f64; 5] = [1.0, 0.6, 0.45, 0.25, 0.12];
    let out = &mut Vec::new();
    match name {
        // A bell is not in tune with itself: that is what makes it a bell.
        "bell" => {
            for (ratio, level, fade) in [(1.0, 1.0, 3.0), (2.0, 0.5, 4.0), (2.76, 0.4, 6.0), (5.4, 0.2, 10.0)] {
                tone(out, 0.0, 1.4, 660.0 * ratio, 660.0 * ratio, &[level], fade);
            }
        }
        // Rising coins, metal on metal; the last one keeps ringing. Not two notes: those of a famous game have an owner.
        "coin" => {
            for (i, base) in [1480.0, 1661.0, 1976.0, 2217.0, 2637.0, 3322.0].into_iter().enumerate() {
                let (long, slower) = if i == 5 { (0.7, 0.6) } else { (0.35, 1.6) };
                for (ratio, level, fade) in [(1.0, 0.8, 9.0), (1.47, 0.35, 11.0), (2.09, 0.45, 10.0), (2.56, 0.25, 14.0), (3.31, 0.2, 18.0)] {
                    tone(out, i as f64 * 0.06, long, base * ratio, base * ratio, &[level], fade * slower);
                }
            }
        }
        "chime" => {
            for (i, note) in [523.3, 659.3, 784.0, 1046.5].into_iter().enumerate() {
                tone(out, i as f64 * 0.09, 0.7, note, note, &SOFT, 5.0);
            }
        }
        // Its own tune: it goes down before going up.
        "fanfare" => {
            for (start, long, notes) in [
                (0.0, 0.12, [440.0, 370.0, 293.7]),
                (0.13, 0.12, [370.0, 293.7, 220.0]),
                (0.26, 0.24, [493.9, 392.0, 293.7]),
                (0.52, 0.12, [440.0, 329.6, 277.2]),
                (0.65, 0.75, [587.3, 440.0, 370.0]),
            ] {
                notes.into_iter().for_each(|n| tone(out, start, long, n, n, &BRASS, 1.2));
            }
        }
        "pop" => tone(out, 0.0, 0.12, 320.0, 900.0, &SOFT, 12.0),
        // A roll on a snare and its hit. With notes in tune it would not be a drum: it is almost all noise.
        "drums" => {
            for i in 0..9 {
                snare(out, f64::from(i) * 0.045, 0.3 + f64::from(i) * 0.05, 55.0);
            }
            snare(out, 0.42, 1.5, 17.0);
        }
        // Minor notes going down, like those of a music box: in tune and without sliding.
        "sad" => {
            for (start, note) in [(0.0, 659.3), (0.2, 523.3), (0.4, 440.0)] {
                tone(out, start, 0.75, note, note, &[1.0, 0.08, 0.18], 5.0);
            }
        }
        // A small group: with more people, the claps melt into a noise. Each one has their own pace, hands and distance.
        "applause" => {
            for _ in 0..12 {
                let part = |from: f64, to: f64| from + (to - from) * random(1000) as f64 / 1000.0;
                let (hands, level, pace, leaves) = (part(950.0, 1900.0), part(0.4, 1.0), part(0.18, 0.26), part(1.2, 1.8));
                let mut start = part(0.0, 0.25);
                while start < leaves {
                    let now = level * part(0.75, 1.0) * (1.0 - (start / 2.0).powi(3));
                    // Two hands do not touch all at once.
                    hiss(out, start, 0.045, (hands, hands * 0.45), now, 90.0);
                    hiss(out, start + 0.004, 0.03, (hands * 1.6, hands * 0.6), now * 0.5, 160.0);
                    start += pace * part(0.92, 1.08);
                }
            }
        }
        _ => return None,
    }
    even_out(out);
    Some(out.iter().map(|s| (s * 32_767.0) as i16).collect())
}

/// The skin of a drum, whose tones are not in tune with each other and drop in an instant, and the wires under it.
fn snare(out: &mut Vec<f64>, start: f64, level: f64, fade: f64) {
    const PITCH: f64 = 185.0;
    hiss(out, start, 0.25, (3200.0, 5000.0), level * 1.6, fade);
    for (ratio, part, faster) in [(1.0, 1.0, 1.0), (1.59, 0.6, 1.5), (2.14, 0.4, 2.0), (2.65, 0.3, 2.6), (3.16, 0.2, 3.2)] {
        tone(out, start, 0.3, PITCH * ratio * 1.25, PITCH * ratio * 0.8, &[level * 0.35 * part], 45.0 * faster);
    }
    hiss(out, start, 0.012, (3000.0, 4000.0), level * 0.42, 300.0);
}

/// Adds a noise that fades out, with only what sounds around a pitch: `(centre, width)`, in Hz.
fn hiss(out: &mut Vec<f64>, start: f64, seconds: f64, (centre, width): (f64, f64), level: f64, fade: f64) {
    let (first, count, rate) = ((start * f64::from(RATE)) as usize, (seconds * f64::from(RATE)) as usize, f64::from(RATE));
    out.resize(out.len().max(first + count), 0.0);
    let (turn, narrow) = (TAU * centre / rate, (TAU * centre / rate).sin() * width / centre / 2.0);
    let (b, a1, a2) = (narrow / (1.0 + narrow), -2.0 * turn.cos() / (1.0 + narrow), (1.0 - narrow) / (1.0 + narrow));
    let (mut noise, mut x, mut y) = (random(usize::MAX) as u32 | 1, [0.0; 2], [0.0; 2]);
    for (i, sample) in out[first..].iter_mut().take(count).enumerate() {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (t, left) = (i as f64 / rate, 1.0 - i as f64 / count as f64);
        let now = f64::from(noise >> 16) / 32_768.0 - 1.0;
        let heard = b * (now - x[1]) - a1 * y[0] - a2 * y[1];
        (x, y) = ([now, x[0]], [heard, y[0]]);
        *sample += heard * level * (t / 0.001).min(1.0) * (-t * fade).exp() * (left * 10.0).min(1.0);
    }
}

/// All of them sound equally loud. It is measured as television does (ITU-R BS.1770): the ear hears high notes better, so they
/// weigh more, and what counts is the loudest 0.4 seconds, not a single peak.
fn even_out(out: &mut [f64]) {
    const LOUDNESS: f64 = -17.0;
    // Its high shelf filter, for this RATE.
    let k = (std::f64::consts::PI * 1681.97 / f64::from(RATE)).tan();
    let (high, middle, q) = (1.584_86, 1.258_72, k / 0.707_18);
    let a0 = 1.0 + q + k * k;
    let b = [(high + middle * q + k * k) / a0, 2.0 * (k * k - high) / a0, (high - middle * q + k * k) / a0];
    let a = [2.0 * (k * k - 1.0) / a0, (1.0 - q + k * k) / a0];
    let (mut x, mut y) = ([0.0; 2], [0.0; 2]);
    let energy: Vec<f64> = out
        .iter()
        .map(|&now| {
            let heard = b[0] * now + b[1] * x[0] + b[2] * x[1] - a[0] * y[0] - a[1] * y[1];
            (x, y) = ([now, x[0]], [heard, y[0]]);
            heard * heard
        })
        .collect();
    let window = RATE as usize * 2 / 5;
    let loudest = energy.chunks(window / 4).map(|c| c.iter().sum::<f64>()).collect::<Vec<_>>();
    let loudest = (0..loudest.len()).map(|i| loudest[i..].iter().take(4).sum::<f64>()).fold(1e-9, f64::max) / window as f64;
    let gain = 10f64.powf((LOUDNESS + 0.691 - 10.0 * loudest.log10()) / 20.0);
    // The few peaks that would not fit are rounded, not cut.
    out.iter_mut().for_each(|s| {
        let v = *s * gain;
        *s = if v.abs() > 0.7 { v.signum() * (0.7 + 0.25 * ((v.abs() - 0.7) / 0.25).tanh()) } else { v };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Audio;

    fn several(in_order: bool) -> Sounds {
        Sounds { files: ["a.wav", "b.wav", "c.wav"].map(String::from).to_vec(), in_order, vary: 1, ..Default::default() }
    }

    #[test]
    fn they_take_turns() {
        let last = &mut HashMap::new();
        let mut next = |s: &Sounds| s.pick(last, "goal").unwrap().file;
        assert_eq!([(); 4].map(|_| next(&several(true))), ["a.wav", "b.wav", "c.wav", "a.wav"]);
        let mut before = String::from("a.wav");
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let now = next(&several(false));
            assert_ne!(now, before);
            seen.insert(now.clone());
            before = now;
        }
        assert_eq!(seen.len(), 3);
        // Erasing some in the meantime does not matter.
        let one = Sounds { files: vec!["z.wav".into()], ..Default::default() };
        assert_eq!((next(&one).as_str(), Sounds::default().pick(&mut HashMap::new(), "x")), ("z.wav", None));
    }

    #[test]
    fn the_tone_varies_only_if_asked() {
        let tones = |vary| -> Vec<f64> { (0..300).map(|_| Sounds { vary, ..several(false) }.pick(&mut HashMap::new(), "x").unwrap().pitch).collect() };
        assert!(tones(0).iter().all(|t| *t == 1.0));
        for (vary, reach) in [(1, 1.06), (2, 1.25)] {
            let t = tones(vary);
            assert!(t.iter().all(|t| (1.0 / reach - 0.001..=reach + 0.001).contains(t)));
            assert!(t.iter().any(|t| *t < 1.0) && t.iter().any(|t| *t > 1.0));
        }
    }

    #[test]
    fn nonsense_is_tidied() {
        let mut s = Sounds { files: vec![" ".into()], vary: 9, volume: 200, only: true, in_order: true };
        s.normalize();
        assert_eq!(s, Sounds { in_order: true, vary: 2, ..Default::default() });
    }

    #[test]
    fn all_sound_equally_loud() {
        let evened = |size: f64, pitch: f64| {
            let mut out = vec![];
            tone(&mut out, 0.0, 1.0, pitch, pitch, &[size], 0.0);
            even_out(&mut out);
            out.iter().fold(0.0, |m: f64, s| m.max(s.abs()))
        };
        assert!((evened(0.01, 500.0) - evened(3.0, 500.0)).abs() < 0.001);
        // A steady note of 1 kHz at -17: what the standard says, with its filter included.
        assert!((20.0 * evened(1.0, 1000.0).log10() - (-17.0 + 3.0)).abs() < 0.3, "{}", evened(1.0, 1000.0));
        // The ear hears high notes louder.
        assert!(evened(1.0, 5000.0) < evened(1.0, 500.0) * 0.8);
        for name in ["bell", "coin", "chime", "fanfare", "pop", "drums", "sad", "applause"] {
            let peak = synthesize(name).unwrap().iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((9_000..=31_200).contains(&peak), "{name}: {peak}");
        }
    }

    #[test]
    fn those_of_the_app_play() {
        for name in ["bell", "coin", "chime", "fanfare", "pop", "drums", "sad", "applause"] {
            let wav = Clip { file: format!(":{name}"), volume: 100, pitch: 1.0 }.read().unwrap();
            let long = Audio::new(wav.clone(), 100, 1.0).unwrap().duration.as_secs_f64();
            assert!((0.1..3.0).contains(&long), "{name}: {long}");
            let high = Audio::new(wav, 100, 1.25).unwrap().duration.as_secs_f64();
            assert!((long / high - 1.25).abs() < 0.01, "{name}: {long} {high}");
        }
        assert!(Clip { file: ":nothing".into(), volume: 100, pitch: 1.0 }.read().is_none());
        assert!(Clip { file: "../config.json".into(), volume: 100, pitch: 1.0 }.read().is_none());
    }
}
