//! 16-bit PCM WAV: creating it, measuring it and playing it on this computer.

use crate::queue::Queue;
use std::time::Duration;

/// How many times per second the volume is measured to move the avatar's mouth.
pub const LEVELS_PER_SECOND: usize = 20;

pub struct Audio {
    pub wav: Vec<u8>,
    pub duration: Duration,
    /// Volume from 0 to 100 at each moment.
    pub level: Vec<u8>,
    /// What its "fmt " block says, and where the samples start.
    #[cfg(windows)]
    format: [u8; 16],
    #[cfg(windows)]
    start: usize,
}

pub fn make_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let bytes = (samples.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + bytes as usize);
    w.extend(b"RIFF");
    w.extend((36 + bytes).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    w.extend(sample_rate.to_le_bytes());
    w.extend((sample_rate * 2).to_le_bytes());
    w.extend(b"\x02\0\x10\0data");
    w.extend(bytes.to_le_bytes());
    w.extend(samples.iter().flat_map(|m| m.to_le_bytes()));
    w
}

/// With the same number of samples per second, which every device can play. `frame`: the bytes of one moment in all channels.
fn resampled(audio: &[u8], frame: usize, pitch: f64) -> Vec<u8> {
    let (frames, channels) = (audio.len() / frame, frame / 2);
    let sample = |i: usize, channel: usize| {
        let at = i.min(frames - 1) * frame + channel * 2;
        f64::from(i16::from_le_bytes([audio[at], audio[at + 1]]))
    };
    let count = if frames == 0 { 0 } else { (frames as f64 / pitch) as usize };
    let mut out = Vec::with_capacity(count * frame);
    for n in 0..count {
        let place = n as f64 * pitch;
        let (i, part) = (place as usize, place.fract());
        for c in 0..channels {
            let v = sample(i, c) * (1.0 - part) + sample(i + 1, c) * part;
            out.extend((v as i16).to_le_bytes());
        }
    }
    out
}

impl Audio {
    /// Applies the volume (0 to 100) and the pitch, where 2.0 is twice as high and as fast, and measures it. None if it is not a 16-bit PCM WAV.
    pub fn new(mut wav: Vec<u8>, volume: u8, pitch: f64) -> Option<Self> {
        let number = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
            return None;
        }
        let (mut i, mut bytes_per_second, mut frame) = (12, 0, 2);
        #[cfg(windows)]
        let mut format = [0; 16];
        loop {
            let header = wav.get(i..i + 8)?;
            let (block, size) = ([header[0], header[1], header[2], header[3]], number(&header[4..]) as usize);
            i += 8;
            if &block == b"fmt " {
                let f = wav.get(i..i + 16)?;
                if (f[0], f[14]) != (1, 16) {
                    return None;
                }
                bytes_per_second = number(&f[8..]) as usize;
                frame = usize::from(f[12]).max(2);
                #[cfg(windows)]
                format.copy_from_slice(f);
            } else if &block == b"data" {
                // espeak-ng writes a fake size because it does not know how much it will generate.
                let length = size.min(wav.len() - i) / 2 * 2;
                wav.truncate(i + length);
                let length = if pitch == 1.0 {
                    length
                } else {
                    let sounds = resampled(&wav[i..], frame, pitch);
                    wav.truncate(i);
                    wav.extend(&sounds);
                    sounds.len()
                };
                wav[i - 4..i].copy_from_slice(&(length as u32).to_le_bytes());
                let total = (wav.len() - 8) as u32;
                wav[4..8].copy_from_slice(&total.to_le_bytes());
                break;
            }
            i = i.checked_add(size)?.checked_add(size % 2)?;
        }
        if bytes_per_second == 0 {
            return None;
        }
        let audio = &mut wav[i..];
        let peaks: Vec<u16> = audio
            .chunks((bytes_per_second / LEVELS_PER_SECOND).max(2) / 2 * 2)
            .map(|t| t.as_chunks().0.iter().map(|m| i16::from_le_bytes(*m).unsigned_abs()).max().unwrap_or(0))
            .collect();
        let max = u32::from(peaks.iter().copied().max().unwrap_or(0).max(1));
        if volume < 100 {
            for m in audio.as_chunks_mut().0 {
                let v = i32::from(i16::from_le_bytes(*m)) * i32::from(volume) / 100;
                *m = (v as i16).to_le_bytes();
            }
        }
        let duration = Duration::from_secs_f64(audio.len() as f64 / bytes_per_second as f64);
        Some(Audio {
            level: peaks.iter().map(|p| (u32::from(*p) * 100 / max) as u8).collect(),
            duration,
            #[cfg(windows)]
            format,
            #[cfg(windows)]
            start: i,
            wav,
        })
    }
}

/// Plays on this computer; returns when it ends or when the queue asks to skip it.
///
/// winmm and not MediaPlayer, which loads the whole Media Foundation. And not its `PlaySound` either: it does not
/// say when it ends, and headphones or a card that take long to start lost the last word.
#[cfg(windows)]
pub fn play(audio: &Audio, queue: &Queue) -> Result<(), String> {
    use std::time::Instant;
    use windows::Win32::Media::Audio::*;
    use windows::core::PSTR;
    /// How much longer than its duration it may take. Only in case the device is unplugged halfway.
    const MARGIN: Duration = Duration::from_secs(4);
    const HEADER: u32 = size_of::<WAVEHDR>() as u32;
    let [channels, block, bits] = [2, 12, 14].map(|i| u16::from_le_bytes([audio.format[i], audio.format[i + 1]]));
    let [rate, bytes_per_second] = [4, 8].map(|i| u32::from_le_bytes([0, 1, 2, 3].map(|n| audio.format[i + n])));
    let format = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: channels,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: bytes_per_second,
        nBlockAlign: block,
        wBitsPerSample: bits,
        cbSize: 0,
    };
    // Some devices swallow the end: let them swallow silence.
    // An uploaded sound can say anything about itself.
    let silence = vec![0u8; bytes_per_second.min(2_000_000) as usize / 5 / usize::from(block.max(1)) * usize::from(block)];
    let mut parts =
        [&audio.wav[audio.start..], &silence].map(|b| WAVEHDR { lpData: PSTR(b.as_ptr().cast_mut()), dwBufferLength: b.len() as u32, ..Default::default() });
    let mut device = HWAVEOUT::default();
    // SAFETY: the sound, the silence and their headers outlive the device, which is closed here. Windows only reads
    // the buffers, and writes `dwFlags`, which is why it is read as volatile.
    unsafe {
        let r = waveOutOpen(Some(&mut device), WAVE_MAPPER, &format, None, None, CALLBACK_NULL);
        if r != 0 {
            return Err(format!("Windows has no sound output available ({r})"));
        }
        for part in &mut parts {
            waveOutPrepareHeader(device, part, HEADER);
            waveOutWrite(device, part, HEADER);
        }
        let limit = Instant::now() + audio.duration + MARGIN;
        let mut cut = queue.playing(audio.duration);
        while !cut && (&raw const parts[1].dwFlags).read_volatile() & WHDR_DONE == 0 && Instant::now() < limit {
            cut = queue.playing(Duration::from_millis(20));
        }
        waveOutReset(device);
        for part in &mut parts {
            waveOutUnprepareHeader(device, part, HEADER);
        }
        waveOutClose(device);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn play(audio: &Audio, queue: &Queue) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let folder = crate::paths::config();
    let file = folder.join(format!("playing-{}.wav", std::process::id()));
    std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&file, &audio.wav)).map_err(|e| e.to_string())?;
    let mut failure = String::from("a player is missing: install pipewire, pulseaudio-utils or alsa-utils");
    // PipeWire, PulseAudio and ALSA: almost every desktop Linux ships at least one.
    for (program, args) in [("pw-play", &[][..]), ("paplay", &[]), ("aplay", &["-q"])] {
        let process = Command::new(program).args(args).arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        let Ok(mut process) = process else { continue };
        match wait(&mut process, queue) {
            Ok(true) => {
                failure.clear();
                break;
            }
            Ok(false) => failure = format!("{program} could not play the audio"),
            Err(e) => failure = e.to_string(),
        }
    }
    _ = std::fs::remove_file(file);
    if failure.is_empty() { Ok(()) } else { Err(failure) }
}

/// Waits for it to finish, or cuts it if the queue asks. Returns whether it went well.
#[cfg(not(windows))]
fn wait(process: &mut std::process::Child, queue: &Queue) -> std::io::Result<bool> {
    loop {
        if let Some(state) = process.try_wait()? {
            return Ok(state.success());
        }
        if queue.playing(Duration::from_millis(50)) {
            process.kill()?;
            process.wait()?;
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_and_adjusts_the_volume() {
        // Half a second of silence and half at constant volume.
        let samples: Vec<i16> = (0..1000).map(|i| if i < 500 { 0 } else { 1000 }).collect();
        let a = Audio::new(make_wav(&samples, 1000), 50, 1.0).unwrap();
        assert_eq!(a.duration, Duration::from_secs(1));
        assert_eq!((a.level.len(), a.level[0], a.level[19]), (20, 0, 100));
        assert!(a.wav.ends_with(&500i16.to_le_bytes()));
    }

    #[test]
    fn fixes_the_fake_size_and_rejects_the_rest() {
        let good = make_wav(&[1, 2, 3], 8000);
        let mut rare = good.clone();
        rare[40..44].copy_from_slice(&0x7fff_f000u32.to_le_bytes());
        assert_eq!(Audio::new(rare, 100, 1.0).unwrap().wav, good);
        for n in 0..44 {
            assert!(Audio::new(good[..n].to_vec(), 100, 1.5).is_none());
        }
        assert!(Audio::new(b"ID3 esto es un mp3, no un wav.......................".to_vec(), 100, 1.0).is_none());
    }
}
