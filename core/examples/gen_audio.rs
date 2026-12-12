//! Deterministic offline PCM16 48 kHz mono WAV generator for `assets/audio/`.

use std::f32::consts::TAU;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

const SAMPLE_RATE: u32 = 48_000;

fn write_wav_mono_pcm16(path: &Path, samples: &[f32]) -> std::io::Result<()> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;

    let mut out = File::create(path)?;
    out.write_all(b"RIFF")?;
    out.write_all(&riff_size.to_le_bytes())?;
    out.write_all(b"WAVE")?;

    // fmt  chunk
    out.write_all(b"fmt ")?;
    out.write_all(&16u32.to_le_bytes())?; // PCM subchunk size
    out.write_all(&1u16.to_le_bytes())?; // PCM format
    out.write_all(&1u16.to_le_bytes())?; // mono
    out.write_all(&SAMPLE_RATE.to_le_bytes())?;
    out.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?; // byte rate
    out.write_all(&2u16.to_le_bytes())?; // block align
    out.write_all(&16u16.to_le_bytes())?; // bits per sample

    // data chunk
    out.write_all(b"data")?;
    out.write_all(&data_bytes.to_le_bytes())?;
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let q = (clamped * 32767.0).round() as i16;
        out.write_all(&q.to_le_bytes())?;
    }
    Ok(())
}

fn envelope_fade(idx: usize, total: usize, attack_samples: usize, release_samples: usize) -> f32 {
    let att = if idx < attack_samples && attack_samples > 0 {
        idx as f32 / attack_samples as f32
    } else {
        1.0
    };
    let rem = total.saturating_sub(idx);
    let rel = if rem <= release_samples && release_samples > 0 {
        rem as f32 / release_samples as f32
    } else {
        1.0
    };
    att.min(rel)
}

fn gen_retro_beep() -> Vec<f32> {
    let total = (SAMPLE_RATE as usize * 40) / 1000; // 40 ms
    let attack = (SAMPLE_RATE as usize * 2) / 1000;
    let release = (SAMPLE_RATE as usize * 6) / 1000;
    let freq = 1180.0f32;

    (0..total)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let phase = (t * freq).fract();
            // Crisp band-limited Nokia-style pulse (fundamental + 3rd + 5th harmonics).
            let tone = (TAU * phase).sin()
                + 0.30 * (3.0 * TAU * phase).sin()
                + 0.14 * (5.0 * TAU * phase).sin();
            let env = envelope_fade(i, total, attack, release);
            tone * 0.42 * env
        })
        .collect()
}

fn gen_soft_click() -> Vec<f32> {
    let total = (SAMPLE_RATE as usize * 32) / 1000; // 32 ms
    let attack = (SAMPLE_RATE as usize) / 1000;
    let mut phase = 0.0f32;

    (0..total)
        .map(|i| {
            let u = i as f32 / total as f32;
            let freq = 520.0 - 260.0 * u;
            phase += freq / SAMPLE_RATE as f32;
            let wave = (TAU * phase).sin() + 0.18 * (2.0 * TAU * phase).sin();
            let env = if i < attack {
                i as f32 / attack as f32
            } else {
                (-5.5 * u).exp() * (1.0 - u)
            };
            wave * 0.55 * env
        })
        .collect()
}

fn gen_check_error() -> Vec<f32> {
    let pulse = (SAMPLE_RATE as usize * 45) / 1000; // 45 ms
    let gap = (SAMPLE_RATE as usize * 45) / 1000; // 45 ms
    let total = pulse * 2 + gap; // 135 ms
    let attack = (SAMPLE_RATE as usize * 2) / 1000;
    let release = (SAMPLE_RATE as usize * 8) / 1000;

    let mut samples = vec![0.0f32; total];
    let mut write_pulse = |start: usize, freq: f32| {
        for i in 0..pulse {
            let t = i as f32 / SAMPLE_RATE as f32;
            let wave = (TAU * freq * t).sin() + 0.25 * (TAU * freq * 1.5 * t).sin();
            let env = envelope_fade(i, pulse, attack, release);
            samples[start + i] = wave * 0.50 * env;
        }
    };
    write_pulse(0, 240.0);
    write_pulse(pulse + gap, 195.0);
    samples
}

fn gen_win_jingle() -> Vec<f32> {
    // 4-note ascending chime: C5, E5, G5, C6
    let notes = [
        (523.25f32, 105usize),
        (659.25f32, 105usize),
        (783.99f32, 105usize),
        (1046.50f32, 205usize),
    ];
    let total_ms: usize = notes.iter().map(|&(_, d)| d).sum();
    let total = (SAMPLE_RATE as usize * total_ms) / 1000;
    let attack = (SAMPLE_RATE as usize * 4) / 1000;
    let mut out = vec![0.0f32; total];

    let mut offset = 0usize;
    for &(freq, dur_ms) in &notes {
        let len = (SAMPLE_RATE as usize * dur_ms) / 1000;
        let release = len / 2;
        for i in 0..len {
            let idx = offset + i;
            if idx >= out.len() {
                break;
            }
            let t = i as f32 / SAMPLE_RATE as f32;
            let wave = (TAU * freq * t).sin() + 0.20 * (2.0 * TAU * freq * t).sin();
            let env = envelope_fade(i, len, attack, release);
            out[idx] += wave * 0.42 * env;
        }
        offset += len;
    }
    out
}

fn main() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let audio_dir = manifest.parent().unwrap().join("assets/audio");
    fs::create_dir_all(&audio_dir).expect("create assets/audio");

    let clips = [
        ("retro_beep.wav", gen_retro_beep()),
        ("soft_click.wav", gen_soft_click()),
        ("check_error.wav", gen_check_error()),
        ("win_jingle.wav", gen_win_jingle()),
    ];

    let mut total_bytes = 0usize;
    for (name, samples) in clips {
        let path = audio_dir.join(name);
        write_wav_mono_pcm16(&path, &samples).expect("write wav");
        let len = fs::metadata(&path).unwrap().len() as usize;
        total_bytes += len;
        println!(
            "wrote {} ({len} bytes, {} samples)",
            path.display(),
            samples.len()
        );
    }
    println!("total audio assets: {total_bytes} bytes");
}
