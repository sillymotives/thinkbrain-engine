//! Bounded, pure-Rust binary audio validation and metadata extraction for `.tbp` v2.
//!
//! Supported formats (AUDIO-001A contract):
//! - `audio/wav`  (`audio/<asset_id>.wav`)  — RIFF/WAVE uncompressed PCM (8/16/24-bit)
//! - `audio/ogg`  (`audio/<asset_id>.ogg`)  — Ogg Vorbis (`OggS` + `\x01vorbis` BOS + EOS granule)
//! - `audio/opus` (`audio/<asset_id>.opus`) — Ogg Opus (`OggS` + `OpusHead` BOS + EOS granule)
//!
//! Zero external decoding dependencies, `#![forbid(unsafe_code)]`, checked arithmetic
//! throughout, and independent validation of actual binary headers against manifest claims.

use crate::{PackageError, PackageErrorCode};
use serde::Serialize;

pub const AUDIO_WAV_MEDIA_TYPE: &str = "audio/wav";
pub const AUDIO_OGG_MEDIA_TYPE: &str = "audio/ogg";
pub const AUDIO_OPUS_MEDIA_TYPE: &str = "audio/opus";

/// Maximum number of audio assets admitted inside a single `.tbp` v2 package.
pub const MAX_AUDIO_ASSETS: usize = 64;
/// Maximum byte size of a single audio asset (4 MiB).
pub const MAX_SINGLE_AUDIO_BYTES: usize = 4 * 1024 * 1024;
/// Maximum aggregate byte size of all audio assets in a single `.tbp` v2 package (24 MiB).
pub const MAX_TOTAL_AUDIO_BYTES: usize = 24 * 1024 * 1024;
/// Maximum decoded playback duration per audio asset (10 minutes).
pub const MAX_AUDIO_DURATION_SECONDS: u64 = 600;
pub const MAX_AUDIO_DURATION_MS: u64 = MAX_AUDIO_DURATION_SECONDS * 1_000;
pub const MIN_AUDIO_SAMPLE_RATE: u32 = 8_000;
pub const MAX_AUDIO_SAMPLE_RATE: u32 = 48_000;
pub const MAX_AUDIO_CHANNELS: u16 = 2;
const MAX_ASSET_ID_BYTES: usize = 64;
const MAX_OGG_PAGES: usize = 65_536;
const MAX_WAV_CHUNKS: usize = 128;

const FORBIDDEN_AUDIO_MAGIC_PREFIXES: &[&[u8]] = &[
    b"\x7fELF",
    b"PK\x03\x04",
    b"dex\n",
    b"\xca\xfe\xba\xbe",
    b"\x00asm",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"MZ",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioFormat {
    Wav,
    OggVorbis,
    OggOpus,
}

impl AudioFormat {
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Wav => AUDIO_WAV_MEDIA_TYPE,
            Self::OggVorbis => AUDIO_OGG_MEDIA_TYPE,
            Self::OggOpus => AUDIO_OPUS_MEDIA_TYPE,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::OggVorbis => "ogg",
            Self::OggOpus => "opus",
        }
    }

    pub fn from_media_type(media_type: &str) -> Result<Self, PackageError> {
        match media_type {
            AUDIO_WAV_MEDIA_TYPE => Ok(Self::Wav),
            AUDIO_OGG_MEDIA_TYPE => Ok(Self::OggVorbis),
            AUDIO_OPUS_MEDIA_TYPE => Ok(Self::OggOpus),
            other => Err(PackageError::new(
                PackageErrorCode::UnsupportedMediaType,
                format!(
                    "unsupported audio media_type {other:?} (supported: {AUDIO_WAV_MEDIA_TYPE}, {AUDIO_OGG_MEDIA_TYPE}, {AUDIO_OPUS_MEDIA_TYPE})"
                ),
            )),
        }
    }
}

/// Input specification for packing a single audio asset into a `.tbp` v2 archive.
#[derive(Debug, Clone, Copy)]
pub struct AudioAssetSpec<'a> {
    pub asset_id: &'a str,
    pub media_type: &'a str,
    pub bytes: &'a [u8],
}

/// Verified metadata extracted directly from an authenticated audio container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioAssetMeta {
    pub asset_id: String,
    pub path: String,
    pub media_type: String,
    pub size_bytes: usize,
    pub sha256: String,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Container-level properties returned by [`validate_audio_bytes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedAudioInfo {
    pub format: AudioFormat,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Validate a stable audio asset identifier (`^[a-z0-9][a-z0-9_-]{0,63}$`).
pub fn is_valid_audio_asset_id(id: &str) -> bool {
    let b = id.as_bytes();
    if b.is_empty() || b.len() > MAX_ASSET_ID_BYTES {
        return false;
    }
    if !(b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return false;
    }
    b.iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

/// Build the canonical `.tbp` v2 inventory path for an audio asset (`audio/<asset_id>.<ext>`).
pub fn canonical_audio_path(asset_id: &str, format: AudioFormat) -> Result<String, PackageError> {
    if !is_valid_audio_asset_id(asset_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("invalid audio asset_id {asset_id:?}"),
        ));
    }
    Ok(format!("audio/{asset_id}.{}", format.extension()))
}

/// Validate an inventory `path` and `media_type` for `role == "audio"`, returning `(asset_id, format)`.
pub fn parse_audio_inventory_path(
    path: &str,
    media_type: &str,
) -> Result<(String, AudioFormat), PackageError> {
    if path.starts_with('/')
        || path.contains('\\')
        || path.contains("..")
        || path.contains('\0')
    {
        return Err(PackageError::new(
            PackageErrorCode::PathEscape,
            format!("illegal audio asset path {path:?}"),
        ));
    }
    let format = AudioFormat::from_media_type(media_type)?;
    let Some(filename) = path.strip_prefix("audio/") else {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("audio inventory path {path:?} must live directly under \"audio/\""),
        ));
    };
    if filename.contains('/') {
        return Err(PackageError::new(
            PackageErrorCode::PathEscape,
            format!("nested subdirectories are forbidden in audio path {path:?}"),
        ));
    }
    let expected_suffix = format!(".{}", format.extension());
    let Some(asset_id) = filename.strip_suffix(&expected_suffix) else {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!(
                "audio path {path:?} extension does not match media_type {media_type:?} (expected *{expected_suffix})"
            ),
        ));
    };
    if !is_valid_audio_asset_id(asset_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("invalid audio asset_id {asset_id:?} in path {path:?}"),
        ));
    }
    Ok((asset_id.to_owned(), format))
}

/// Independently validate actual audio file bytes against the declared format and resource limits.
pub fn validate_audio_bytes(
    format: AudioFormat,
    bytes: &[u8],
    path: &str,
) -> Result<ValidatedAudioInfo, PackageError> {
    if bytes.is_empty() {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("audio asset {path:?} is empty"),
        ));
    }
    if bytes.len() > MAX_SINGLE_AUDIO_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "audio asset {path:?} size {} exceeds single-asset limit {MAX_SINGLE_AUDIO_BYTES}",
                bytes.len()
            ),
        ));
    }
    for prefix in FORBIDDEN_AUDIO_MAGIC_PREFIXES {
        if bytes.starts_with(prefix) {
            return Err(PackageError::new(
                PackageErrorCode::ForbiddenBinaryContent,
                format!("audio asset {path:?} starts with forbidden non-audio magic header"),
            ));
        }
    }

    match format {
        AudioFormat::Wav => validate_wav_pcm(bytes, path),
        AudioFormat::OggVorbis => validate_ogg(bytes, path, false),
        AudioFormat::OggOpus => validate_ogg(bytes, path, true),
    }
}

fn validate_wav_pcm(bytes: &[u8], path: &str) -> Result<ValidatedAudioInfo, PackageError> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("audio asset {path:?} is not a valid RIFF/WAVE header"),
        ));
    }
    let riff_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let expected_total = riff_size.checked_add(8).ok_or_else(|| {
        PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("WAV RIFF length overflow in {path:?}"),
        )
    })?;
    if expected_total != bytes.len() {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!(
                "WAV RIFF declared total size {expected_total} != actual {} in {path:?}",
                bytes.len()
            ),
        ));
    }

    let mut offset: usize = 12;
    let mut chunks_seen: usize = 0;
    let mut fmt_info: Option<(u16, u32, u16)> = None; // (channels, sample_rate, block_align)
    let mut data_size: Option<usize> = None;

    while offset < bytes.len() {
        chunks_seen += 1;
        if chunks_seen > MAX_WAV_CHUNKS {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("WAV chunk count exceeds limit in {path:?}"),
            ));
        }
        let header_end = offset.checked_add(8).ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("WAV chunk offset overflow in {path:?}"),
            )
        })?;
        if header_end > bytes.len() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("truncated WAV subchunk header in {path:?}"),
            ));
        }
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let data_end = header_end.checked_add(chunk_len).ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("WAV chunk length overflow in {path:?}"),
            )
        })?;
        if data_end > bytes.len() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("WAV chunk exceeds file bounds in {path:?}"),
            ));
        }
        let chunk_data = &bytes[header_end..data_end];
        if chunk_id == b"fmt " {
            if fmt_info.is_some() {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("duplicate WAV fmt chunk in {path:?}"),
                ));
            }
            if chunk_len < 16 {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("truncated WAV fmt chunk in {path:?}"),
                ));
            }
            let audio_format = u16::from_le_bytes([chunk_data[0], chunk_data[1]]);
            let channels = u16::from_le_bytes([chunk_data[2], chunk_data[3]]);
            let sample_rate =
                u32::from_le_bytes([chunk_data[4], chunk_data[5], chunk_data[6], chunk_data[7]]);
            let byte_rate =
                u32::from_le_bytes([chunk_data[8], chunk_data[9], chunk_data[10], chunk_data[11]]);
            let block_align = u16::from_le_bytes([chunk_data[12], chunk_data[13]]);
            let bits_per_sample = u16::from_le_bytes([chunk_data[14], chunk_data[15]]);

            if audio_format != 1 {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!(
                        "WAV {path:?} uses unsupported format tag {audio_format} (only uncompressed PCM format 1 is supported)"
                    ),
                ));
            }
            if channels == 0 || channels > MAX_AUDIO_CHANNELS {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("WAV {path:?} channel count {channels} out of bounds (1..={MAX_AUDIO_CHANNELS})"),
                ));
            }
            if !(MIN_AUDIO_SAMPLE_RATE..=MAX_AUDIO_SAMPLE_RATE).contains(&sample_rate) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!(
                        "WAV {path:?} sample_rate {sample_rate} out of bounds ({MIN_AUDIO_SAMPLE_RATE}..={MAX_AUDIO_SAMPLE_RATE})"
                    ),
                ));
            }
            if !matches!(bits_per_sample, 8 | 16 | 24) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("WAV {path:?} bits_per_sample {bits_per_sample} unsupported (expected 8, 16, or 24)"),
                ));
            }
            let expected_align = channels.checked_mul(bits_per_sample / 8).ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidAudio, "WAV block_align overflow")
            })?;
            let expected_byte_rate = sample_rate
                .checked_mul(u32::from(expected_align))
                .ok_or_else(|| {
                    PackageError::new(PackageErrorCode::InvalidAudio, "WAV byte_rate overflow")
                })?;
            if block_align != expected_align || byte_rate != expected_byte_rate {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("contradictory WAV fmt block_align/byte_rate in {path:?}"),
                ));
            }
            fmt_info = Some((channels, sample_rate, block_align));
        } else if chunk_id == b"data" {
            if data_size.is_some() {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("duplicate WAV data chunk in {path:?}"),
                ));
            }
            data_size = Some(chunk_len);
        }

        // RIFF chunks are word-aligned (padded by 1 byte if chunk_len is odd).
        let padded_end = if chunk_len % 2 == 1 {
            data_end.checked_add(1).ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidAudio, "WAV pad offset overflow")
            })?
        } else {
            data_end
        };
        if padded_end > bytes.len() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("truncated WAV pad byte in {path:?}"),
            ));
        }
        offset = padded_end;
    }

    let (channels, sample_rate, block_align) = fmt_info.ok_or_else(|| {
        PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("WAV {path:?} missing fmt chunk"),
        )
    })?;
    let data_bytes = data_size.ok_or_else(|| {
        PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("WAV {path:?} missing data chunk"),
        )
    })?;
    if data_bytes == 0 || data_bytes % usize::from(block_align) != 0 {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("WAV {path:?} data chunk length {data_bytes} invalid for block_align {block_align}"),
        ));
    }
    let frames = (data_bytes / usize::from(block_align)) as u64;
    let duration_ms = frames
        .checked_mul(1_000)
        .and_then(|v| v.checked_div(u64::from(sample_rate)))
        .ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidAudio, "WAV duration overflow")
        })?;
    if duration_ms == 0 || duration_ms > MAX_AUDIO_DURATION_MS {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "WAV {path:?} duration {duration_ms} ms out of bounds (1..={MAX_AUDIO_DURATION_MS})"
            ),
        ));
    }
    Ok(ValidatedAudioInfo {
        format: AudioFormat::Wav,
        duration_ms,
        sample_rate,
        channels,
    })
}

fn validate_ogg(
    bytes: &[u8],
    path: &str,
    expect_opus: bool,
) -> Result<ValidatedAudioInfo, PackageError> {
    if bytes.len() < 47 || &bytes[0..4] != b"OggS" {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("audio asset {path:?} is not a valid Ogg container"),
        ));
    }

    let mut offset: usize = 0;
    let mut page_count: usize = 0;
    let mut stream_serial: Option<u32> = None;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut granule_clock: u32 = 0;
    let mut pre_skip: u64 = 0;
    let mut saw_eos = false;
    let mut max_granule: u64 = 0;

    while offset < bytes.len() {
        page_count += 1;
        if page_count > MAX_OGG_PAGES {
            return Err(PackageError::new(
                PackageErrorCode::SizeLimitExceeded,
                format!("Ogg page count exceeds limit in {path:?}"),
            ));
        }
        let header_end = offset.checked_add(27).ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidAudio, "Ogg header offset overflow")
        })?;
        if header_end > bytes.len() || &bytes[offset..offset + 4] != b"OggS" {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("malformed Ogg page capture pattern at offset {offset} in {path:?}"),
            ));
        }
        if bytes[offset + 4] != 0 {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("unsupported Ogg framing version in {path:?}"),
            ));
        }
        let header_type = bytes[offset + 5];
        let granule = u64::from_le_bytes([
            bytes[offset + 6],
            bytes[offset + 7],
            bytes[offset + 8],
            bytes[offset + 9],
            bytes[offset + 10],
            bytes[offset + 11],
            bytes[offset + 12],
            bytes[offset + 13],
        ]);
        let serial = u32::from_le_bytes([
            bytes[offset + 14],
            bytes[offset + 15],
            bytes[offset + 16],
            bytes[offset + 17],
        ]);
        let seg_count = usize::from(bytes[offset + 26]);
        let seg_table_end = header_end.checked_add(seg_count).ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidAudio, "Ogg segment table overflow")
        })?;
        if seg_table_end > bytes.len() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("truncated Ogg segment table in {path:?}"),
            ));
        }
        let mut body_len: usize = 0;
        for &seg in &bytes[header_end..seg_table_end] {
            body_len = body_len.checked_add(usize::from(seg)).ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidAudio, "Ogg body length overflow")
            })?;
        }
        let page_end = seg_table_end.checked_add(body_len).ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidAudio, "Ogg page end overflow")
        })?;
        if page_end > bytes.len() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidAudio,
                format!("truncated Ogg page body in {path:?}"),
            ));
        }
        let body = &bytes[seg_table_end..page_end];

        if page_count == 1 {
            if header_type & 0x02 == 0 {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("first Ogg page missing BOS flag in {path:?}"),
                ));
            }
            stream_serial = Some(serial);
            if expect_opus {
                if body.len() < 19 || &body[0..8] != b"OpusHead" {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Opus {path:?} missing OpusHead identification header"),
                    ));
                }
                if body[8] != 1 {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Opus {path:?} unsupported OpusHead version {}", body[8]),
                    ));
                }
                channels = u16::from(body[9]);
                pre_skip = u64::from(u16::from_le_bytes([body[10], body[11]]));
                let input_rate = u32::from_le_bytes([body[12], body[13], body[14], body[15]]);
                if channels == 0 || channels > MAX_AUDIO_CHANNELS {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Opus {path:?} channel count {channels} out of bounds"),
                    ));
                }
                if input_rate != 0 && !(MIN_AUDIO_SAMPLE_RATE..=MAX_AUDIO_SAMPLE_RATE).contains(&input_rate) {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Opus {path:?} input_sample_rate {input_rate} out of bounds"),
                    ));
                }
                sample_rate = if input_rate == 0 { 48_000 } else { input_rate };
                granule_clock = 48_000;
            } else {
                if body.len() < 30 || &body[0..7] != b"\x01vorbis" {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Vorbis {path:?} missing Vorbis identification header"),
                    ));
                }
                let vorbis_version = u32::from_le_bytes([body[7], body[8], body[9], body[10]]);
                if vorbis_version != 0 {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Vorbis {path:?} unsupported version {vorbis_version}"),
                    ));
                }
                channels = u16::from(body[11]);
                sample_rate = u32::from_le_bytes([body[12], body[13], body[14], body[15]]);
                let framing_flag = body[29];
                if framing_flag & 0x01 == 0 {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Vorbis {path:?} missing framing bit"),
                    ));
                }
                if channels == 0 || channels > MAX_AUDIO_CHANNELS {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Vorbis {path:?} channel count {channels} out of bounds"),
                    ));
                }
                if !(MIN_AUDIO_SAMPLE_RATE..=MAX_AUDIO_SAMPLE_RATE).contains(&sample_rate) {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidAudio,
                        format!("Ogg Vorbis {path:?} sample_rate {sample_rate} out of bounds"),
                    ));
                }
                granule_clock = sample_rate;
            }
        } else {
            if stream_serial != Some(serial) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("multiplexed multi-stream Ogg files are forbidden in {path:?}"),
                ));
            }
            if saw_eos {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("chained Ogg streams after EOS are forbidden in {path:?}"),
                ));
            }
        }

        if granule != u64::MAX {
            if granule < max_granule {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidAudio,
                    format!("non-monotonic Ogg granule position in {path:?}"),
                ));
            }
            max_granule = granule;
        }
        if header_type & 0x04 != 0 {
            saw_eos = true;
        }
        offset = page_end;
    }

    if !saw_eos {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAudio,
            format!("Ogg stream {path:?} missing EOS page"),
        ));
    }
    let samples = max_granule.saturating_sub(pre_skip);
    let duration_ms = samples
        .checked_mul(1_000)
        .and_then(|v| v.checked_div(u64::from(granule_clock)))
        .ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidAudio, "Ogg duration overflow")
        })?;
    if duration_ms == 0 || duration_ms > MAX_AUDIO_DURATION_MS {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "Ogg {path:?} duration {duration_ms} ms out of bounds (1..={MAX_AUDIO_DURATION_MS})"
            ),
        ));
    }

    Ok(ValidatedAudioInfo {
        format: if expect_opus {
            AudioFormat::OggOpus
        } else {
            AudioFormat::OggVorbis
        },
        duration_ms,
        sample_rate,
        channels,
    })
}
