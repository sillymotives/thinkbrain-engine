//! Strict, bounded, pure-Rust in-memory ZIP reader and deterministic writer.
//!
//! Zero filesystem access, `#![forbid(unsafe_code)]`, hard decompression-byte
//! caps via `miniz_oxide::inflate::decompress_to_vec_with_limit`, CRC-32
//! verification via `crc32fast`, and fail-closed rejection of duplicates,
//! directories, encrypted entries, special Unix modes, path traversal, ZIP64,
//! and compression bombs.

use crate::{PackageError, PackageErrorCode};
use std::collections::BTreeMap;

const EOCD_SIG: u32 = 0x0605_4b50;
const CD_SIG: u32 = 0x0201_4b50;
const LFH_SIG: u32 = 0x0403_4b50;

const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;
const FLAG_ENCRYPTED: u16 = 0x0001;
const FLAG_DATA_DESCRIPTOR: u16 = 0x0008;

/// DOS date/time for `1980-01-01 00:00:00` (deterministic ZIP timestamp).
const FIXED_DOS_TIME: u16 = 0;
const FIXED_DOS_DATE: u16 = (1 << 5) | 1; // year 1980 (0), month 1, day 1
/// Unix regular file mode `0o100644` shifted to upper 16 bits of external attributes.
const UNIX_REGULAR_FILE_ATTR: u32 = 0o100644 << 16;

pub(crate) const MAX_COMPRESSION_RATIO: usize = 50;
pub(crate) const COMPRESSION_RATIO_MIN_BYTES: usize = 4_096;

#[derive(Debug, Clone)]
pub(crate) struct ZipEntryMeta {
    pub(crate) name: String,
    pub(crate) method: u16,
    pub(crate) flags: u16,
    pub(crate) crc32: u32,
    pub(crate) compressed_size: usize,
    pub(crate) uncompressed_size: usize,
    pub(crate) local_header_offset: usize,
}

pub(crate) struct StrictZip<'a> {
    raw: &'a [u8],
    entries: BTreeMap<String, ZipEntryMeta>,
}

impl<'a> StrictZip<'a> {
    pub(crate) fn parse(
        raw: &'a [u8],
        max_entries: usize,
        malformed_code: PackageErrorCode,
    ) -> Result<Self, PackageError> {
        if raw.len() < 22 {
            return Err(PackageError::new(
                malformed_code,
                "archive is smaller than the minimum ZIP end-of-central-directory record",
            ));
        }
        // Require the EOCD with zero trailing comment or appended garbage at the exact end.
        let eocd_off = raw.len() - 22;
        if read_u32(raw, eocd_off) != EOCD_SIG {
            return Err(PackageError::new(
                malformed_code,
                "missing ZIP end-of-central-directory signature (trailing data or ZIP comments are forbidden)",
            ));
        }
        let disk_num = read_u16(raw, eocd_off + 4);
        let cd_disk = read_u16(raw, eocd_off + 6);
        let entries_on_disk = read_u16(raw, eocd_off + 8);
        let total_entries = read_u16(raw, eocd_off + 10);
        let cd_size = read_u32(raw, eocd_off + 12) as usize;
        let cd_offset = read_u32(raw, eocd_off + 16) as usize;
        let comment_len = read_u16(raw, eocd_off + 20);

        if disk_num != 0
            || cd_disk != 0
            || entries_on_disk != total_entries
            || comment_len != 0
            || total_entries == u16::MAX
            || cd_size == u32::MAX as usize
            || cd_offset == u32::MAX as usize
        {
            return Err(PackageError::new(
                malformed_code,
                "multi-disk, commented, or ZIP64 archives are forbidden",
            ));
        }
        let total_entries = usize::from(total_entries);
        if total_entries > max_entries {
            return Err(PackageError::new(
                PackageErrorCode::EntryCountExceeded,
                format!("ZIP entry count {total_entries} exceeds limit {max_entries}"),
            ));
        }
        let cd_end = cd_offset
            .checked_add(cd_size)
            .ok_or_else(|| PackageError::new(malformed_code, "central directory overflow"))?;
        if cd_end != eocd_off {
            return Err(PackageError::new(
                malformed_code,
                "central directory bounds do not match end-of-central-directory offset",
            ));
        }

        let mut entries = BTreeMap::new();
        let mut pos = cd_offset;
        for _ in 0..total_entries {
            if pos + 46 > cd_end || read_u32(raw, pos) != CD_SIG {
                return Err(PackageError::new(
                    malformed_code,
                    "truncated or invalid central directory header",
                ));
            }
            let version_made_by = read_u16(raw, pos + 4);
            let flags = read_u16(raw, pos + 8);
            let method = read_u16(raw, pos + 10);
            let crc32 = read_u32(raw, pos + 16);
            let comp_u32 = read_u32(raw, pos + 20);
            let uncomp_u32 = read_u32(raw, pos + 24);
            let name_len = usize::from(read_u16(raw, pos + 28));
            let extra_len = usize::from(read_u16(raw, pos + 30));
            let cmt_len = usize::from(read_u16(raw, pos + 32));
            let ext_attr = read_u32(raw, pos + 38);
            let local_off_u32 = read_u32(raw, pos + 42);

            if comp_u32 == u32::MAX || uncomp_u32 == u32::MAX || local_off_u32 == u32::MAX {
                return Err(PackageError::new(
                    malformed_code,
                    "ZIP64 entry sizes or offsets are forbidden",
                ));
            }
            let name_start = pos + 46;
            let name_end = name_start + name_len;
            let next_pos = name_end + extra_len + cmt_len;
            if next_pos > cd_end {
                return Err(PackageError::new(
                    malformed_code,
                    "central directory entry extends past central directory",
                ));
            }
            let name = std::str::from_utf8(&raw[name_start..name_end])
                .map_err(|_| {
                    PackageError::new(PackageErrorCode::InvalidUtf8, "non-UTF-8 ZIP path")
                })?
                .to_owned();

            validate_zip_entry_meta(&name, flags, method, version_made_by, ext_attr)?;
            if entries.contains_key(&name) {
                return Err(PackageError::new(
                    PackageErrorCode::DuplicateArchiveEntry,
                    format!("duplicate ZIP entry {name:?}"),
                ));
            }

            entries.insert(
                name.clone(),
                ZipEntryMeta {
                    name,
                    method,
                    flags,
                    crc32,
                    compressed_size: comp_u32 as usize,
                    uncompressed_size: uncomp_u32 as usize,
                    local_header_offset: local_off_u32 as usize,
                },
            );
            pos = next_pos;
        }
        if pos != cd_end {
            return Err(PackageError::new(
                malformed_code,
                "trailing bytes inside central directory",
            ));
        }

        Ok(Self { raw, entries })
    }

    pub(crate) fn entry_names(&self) -> Vec<&str> {
        self.entries.keys().map(String::as_str).collect()
    }

    pub(crate) fn entry_meta(&self, name: &str) -> Option<&ZipEntryMeta> {
        self.entries.get(name)
    }

    pub(crate) fn read_entry(
        &self,
        name: &str,
        max_bytes: usize,
        malformed_code: PackageErrorCode,
    ) -> Result<Vec<u8>, PackageError> {
        let meta = self.entries.get(name).ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidEnvelopeStructure,
                format!("missing required ZIP entry {name:?}"),
            )
        })?;
        if meta.uncompressed_size > max_bytes {
            return Err(PackageError::new(
                PackageErrorCode::SizeLimitExceeded,
                format!(
                    "ZIP entry {name:?} size {} exceeds limit {max_bytes}",
                    meta.uncompressed_size
                ),
            ));
        }
        if meta.uncompressed_size >= COMPRESSION_RATIO_MIN_BYTES {
            let denom = meta.compressed_size.max(1);
            if meta.uncompressed_size / denom > MAX_COMPRESSION_RATIO {
                return Err(PackageError::new(
                    PackageErrorCode::CompressionBomb,
                    format!(
                        "ZIP entry {name:?} exceeds {MAX_COMPRESSION_RATIO}x compression ratio"
                    ),
                ));
            }
        }

        let off = meta.local_header_offset;
        if off + 30 > self.raw.len() || read_u32(self.raw, off) != LFH_SIG {
            return Err(PackageError::new(
                malformed_code,
                format!("invalid local file header for {name:?}"),
            ));
        }
        let local_flags = read_u16(self.raw, off + 6);
        let local_method = read_u16(self.raw, off + 8);
        let local_crc = read_u32(self.raw, off + 14);
        let local_comp = read_u32(self.raw, off + 18) as usize;
        let local_uncomp = read_u32(self.raw, off + 22) as usize;
        let local_name_len = usize::from(read_u16(self.raw, off + 26));
        let local_extra_len = usize::from(read_u16(self.raw, off + 28));

        if local_flags & FLAG_ENCRYPTED != 0 {
            return Err(PackageError::new(
                PackageErrorCode::EncryptedEntry,
                format!("encrypted local entry {name:?} is forbidden"),
            ));
        }
        if local_method != meta.method {
            return Err(PackageError::new(
                malformed_code,
                format!("local/central compression method mismatch for {name:?}"),
            ));
        }
        if meta.flags & FLAG_DATA_DESCRIPTOR == 0
            && (local_crc != meta.crc32
                || local_comp != meta.compressed_size
                || local_uncomp != meta.uncompressed_size)
        {
            return Err(PackageError::new(
                malformed_code,
                format!("local/central size or CRC mismatch for {name:?}"),
            ));
        }
        let name_start = off + 30;
        let data_start = name_start
            .checked_add(local_name_len)
            .and_then(|v| v.checked_add(local_extra_len))
            .ok_or_else(|| PackageError::new(malformed_code, "local header overflow"))?;
        let data_end = data_start
            .checked_add(meta.compressed_size)
            .ok_or_else(|| PackageError::new(malformed_code, "compressed payload overflow"))?;
        if data_end > self.raw.len() {
            return Err(PackageError::new(
                malformed_code,
                format!("truncated payload data for {name:?}"),
            ));
        }
        if &self.raw[name_start..name_start + local_name_len] != meta.name.as_bytes() {
            return Err(PackageError::new(
                malformed_code,
                format!("local/central filename mismatch for {name:?}"),
            ));
        }

        let compressed_slice = &self.raw[data_start..data_end];
        let data = match meta.method {
            METHOD_STORED => {
                if compressed_slice.len() != meta.uncompressed_size {
                    return Err(PackageError::new(
                        malformed_code,
                        format!("stored entry {name:?} compressed/uncompressed length mismatch"),
                    ));
                }
                compressed_slice.to_vec()
            }
            METHOD_DEFLATED => {
                miniz_oxide::inflate::decompress_to_vec_with_limit(compressed_slice, max_bytes)
                    .map_err(|err| match err.status {
                        miniz_oxide::inflate::TINFLStatus::HasMoreOutput => PackageError::new(
                            PackageErrorCode::SizeLimitExceeded,
                            format!("decompressed {name:?} exceeded hard cap {max_bytes}"),
                        ),
                        _ => PackageError::new(
                            malformed_code,
                            format!("invalid DEFLATE stream in {name:?}"),
                        ),
                    })?
            }
            _ => {
                return Err(PackageError::new(
                    PackageErrorCode::UnsupportedCompression,
                    format!("unsupported compression method {} in {name:?}", meta.method),
                ));
            }
        };

        if data.len() != meta.uncompressed_size {
            return Err(PackageError::new(
                PackageErrorCode::ContentSizeMismatch,
                format!(
                    "actual size {} != declared {} for {name:?}",
                    data.len(),
                    meta.uncompressed_size
                ),
            ));
        }
        if data.len() >= COMPRESSION_RATIO_MIN_BYTES {
            let denom = meta.compressed_size.max(1);
            if data.len() / denom > MAX_COMPRESSION_RATIO {
                return Err(PackageError::new(
                    PackageErrorCode::CompressionBomb,
                    format!("decompressed {name:?} exceeds {MAX_COMPRESSION_RATIO}x ratio"),
                ));
            }
        }
        let actual_crc = crc32fast::hash(&data);
        if actual_crc != meta.crc32 {
            return Err(PackageError::new(
                malformed_code,
                format!("CRC-32 mismatch for {name:?}"),
            ));
        }
        Ok(data)
    }
}

fn validate_zip_entry_meta(
    name: &str,
    flags: u16,
    method: u16,
    version_made_by: u16,
    ext_attr: u32,
) -> Result<(), PackageError> {
    if name.is_empty() || name.ends_with('/') {
        return Err(PackageError::new(
            PackageErrorCode::DirectoryEntryForbidden,
            format!("directory entry forbidden: {name:?}"),
        ));
    }
    if name.starts_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains("..")
        || name.contains("//")
        || name.chars().any(|c| c.is_control())
    {
        return Err(PackageError::new(
            PackageErrorCode::PathEscape,
            format!("disallowed ZIP entry path: {name:?}"),
        ));
    }
    if flags & FLAG_ENCRYPTED != 0 {
        return Err(PackageError::new(
            PackageErrorCode::EncryptedEntry,
            format!("encrypted ZIP entry forbidden: {name:?}"),
        ));
    }
    if method != METHOD_STORED && method != METHOD_DEFLATED {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedCompression,
            format!("unsupported compression method {method} in {name:?}"),
        ));
    }
    // Check Unix file mode when created on Unix (host OS == 3).
    let host_os = version_made_by >> 8;
    if host_os == 3 {
        let mode = (ext_attr >> 16) & 0xFFFF;
        let file_type = mode & 0o170000;
        if file_type != 0 && file_type != 0o100000 {
            return Err(PackageError::new(
                PackageErrorCode::SpecialFileForbidden,
                format!("non-regular Unix file mode 0o{mode:o} in {name:?}"),
            ));
        }
    }
    Ok(())
}

/// Write a deterministic ZIP archive (fixed timestamp `1980-01-01 00:00:00`,
/// Unix `0o100644`, no comments, `STORED` or raw `DEFLATED` level 6).
pub(crate) fn write_deterministic_zip(
    entries: &[(&str, &[u8])],
    deflate: bool,
) -> Result<Vec<u8>, PackageError> {
    let with_modes: Vec<(&str, &[u8], bool)> = entries
        .iter()
        .map(|&(name, data)| (name, data, deflate))
        .collect();
    write_deterministic_zip_with_modes(&with_modes)
}

/// Write a deterministic ZIP archive with per-entry compression selection
/// (`deflate = true` for text payloads, `deflate = false` for stored binary audio).
pub(crate) fn write_deterministic_zip_with_modes(
    entries: &[(&str, &[u8], bool)],
) -> Result<Vec<u8>, PackageError> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for &(name, data, deflate) in entries {
        let name_bytes = name.as_bytes();
        if name_bytes.len() > u16::MAX as usize {
            return Err(PackageError::new(
                PackageErrorCode::PathEscape,
                "ZIP entry name too long",
            ));
        }
        let crc = crc32fast::hash(data);
        let (method, payload): (u16, Vec<u8>) = if deflate {
            (
                METHOD_DEFLATED,
                miniz_oxide::deflate::compress_to_vec(data, 6),
            )
        } else {
            (METHOD_STORED, data.to_vec())
        };
        let local_offset = u32::try_from(out.len()).map_err(|_| {
            PackageError::new(PackageErrorCode::SizeLimitExceeded, "ZIP offset overflow")
        })?;
        let comp_len = u32::try_from(payload.len()).map_err(|_| {
            PackageError::new(PackageErrorCode::SizeLimitExceeded, "ZIP size overflow")
        })?;
        let uncomp_len = u32::try_from(data.len()).map_err(|_| {
            PackageError::new(PackageErrorCode::SizeLimitExceeded, "ZIP size overflow")
        })?;
        let name_len = name_bytes.len() as u16;

        // Local file header
        push_u32(&mut out, LFH_SIG);
        push_u16(&mut out, 20); // version needed: 2.0
        push_u16(&mut out, 0); // general purpose flags
        push_u16(&mut out, method);
        push_u16(&mut out, FIXED_DOS_TIME);
        push_u16(&mut out, FIXED_DOS_DATE);
        push_u32(&mut out, crc);
        push_u32(&mut out, comp_len);
        push_u32(&mut out, uncomp_len);
        push_u16(&mut out, name_len);
        push_u16(&mut out, 0); // extra length
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&payload);

        // Central directory header
        push_u32(&mut central, CD_SIG);
        push_u16(&mut central, (3 << 8) | 20); // Unix + 2.0
        push_u16(&mut central, 20);
        push_u16(&mut central, 0);
        push_u16(&mut central, method);
        push_u16(&mut central, FIXED_DOS_TIME);
        push_u16(&mut central, FIXED_DOS_DATE);
        push_u32(&mut central, crc);
        push_u32(&mut central, comp_len);
        push_u32(&mut central, uncomp_len);
        push_u16(&mut central, name_len);
        push_u16(&mut central, 0); // extra
        push_u16(&mut central, 0); // comment
        push_u16(&mut central, 0); // disk start
        push_u16(&mut central, 0); // internal attr
        push_u32(&mut central, UNIX_REGULAR_FILE_ATTR);
        push_u32(&mut central, local_offset);
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = u32::try_from(out.len()).map_err(|_| {
        PackageError::new(PackageErrorCode::SizeLimitExceeded, "ZIP offset overflow")
    })?;
    let cd_size = u32::try_from(central.len())
        .map_err(|_| PackageError::new(PackageErrorCode::SizeLimitExceeded, "ZIP size overflow"))?;
    let count = u16::try_from(entries.len()).map_err(|_| {
        PackageError::new(PackageErrorCode::EntryCountExceeded, "too many ZIP entries")
    })?;
    out.extend_from_slice(&central);

    // End of central directory
    push_u32(&mut out, EOCD_SIG);
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, count);
    push_u16(&mut out, count);
    push_u32(&mut out, cd_size);
    push_u32(&mut out, cd_offset);
    push_u16(&mut out, 0);
    Ok(out)
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}
