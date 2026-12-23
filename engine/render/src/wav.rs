//! The WAV files test fixtures use: 16-bit PCM or 32-bit float.
use std::io::{self, Write};

pub struct Wav {
    pub left: Vec<f32>,
    /// Empty for mono.
    pub right: Vec<f32>,
    pub rate: f64,
}

struct Format {
    float: bool,
    channels: usize,
    rate: u32,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn format(chunk: &[u8]) -> Option<Format> {
    let float = match (u16_at(chunk, 0)?, u16_at(chunk, 14)?) {
        (3, 32) => true,
        (1, 16) => false,
        _ => return None,
    };
    let channels = usize::from(u16_at(chunk, 2)?);
    (channels > 0).then_some(Format { float, channels, rate: u32_at(chunk, 4)? })
}

pub fn read(bytes: &[u8]) -> Option<Wav> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut found = None;
    let mut at = 12;
    loop {
        let length = u32_at(bytes, at + 4)? as usize;
        let chunk = bytes.get(at + 8..)?;
        match &bytes[at..at + 4] {
            b"fmt " => found = Some(format(chunk)?),
            b"data" => {
                let Format { float, channels, rate } = found?;
                let width = if float { 4 } else { 2 };
                let samples: Vec<f32> = chunk
                    .get(..length)?
                    .chunks_exact(width)
                    .map(|sample| match *sample {
                        [a, b, c, d] => f32::from_le_bytes([a, b, c, d]),
                        [a, b] => f32::from(i16::from_le_bytes([a, b])) / 32768.0,
                        _ => 0.0,
                    })
                    .collect();
                let channel = |index: usize| {
                    samples
                        .chunks_exact(channels)
                        .filter_map(move |frame| frame.get(index).copied())
                };
                let (left, right) = (channel(0).collect(), channel(1).collect());
                return Some(Wav { left, right, rate: f64::from(rate) });
            }
            _ => {}
        }
        at += 8 + length + (length & 1);
    }
}

/// Stereo 32-bit float.
pub fn write(out: &mut impl Write, left: &[f32], right: &[f32], rate: u32) -> io::Result<()> {
    let data = (left.len() * 8) as u32;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + data).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    for field in [3u16, 2] {
        out.write_all(&field.to_le_bytes())?;
    }
    for field in [rate, rate * 8] {
        out.write_all(&field.to_le_bytes())?;
    }
    for field in [8u16, 32] {
        out.write_all(&field.to_le_bytes())?;
    }
    out.write_all(b"data")?;
    out.write_all(&data.to_le_bytes())?;
    for sample in left.iter().zip(right).flat_map(|(&l, &r)| [l, r]) {
        out.write_all(&sample.to_le_bytes())?;
    }
    Ok(())
}
