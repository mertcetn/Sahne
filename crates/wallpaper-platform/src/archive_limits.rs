//! Bounded archive path validation, decompression limits, and RAII staging cleanup.
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wallpaper_format::{Diagnostic, ErrorCode, MAX_ENTRIES, MAX_FILE_BYTES, RelativePath};

/// Strict limits applied when unpacking archive entries before package validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecompressionLimits {
    pub max_entries: usize,
    pub max_compressed_bytes: usize,
    pub max_uncompressed_bytes: usize,
    pub max_total_uncompressed_bytes: usize,
    pub max_expansion_ratio: usize,
}

impl Default for DecompressionLimits {
    fn default() -> Self {
        Self {
            max_entries: MAX_ENTRIES,
            max_compressed_bytes: MAX_FILE_BYTES,
            max_uncompressed_bytes: MAX_FILE_BYTES,
            max_total_uncompressed_bytes: 64 * 1024 * 1024,
            max_expansion_ratio: 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveError {
    Diagnostic(Diagnostic),
    DecompressionBudgetExceeded,
    ExpansionRatioExceeded,
    CorruptCompressedStream,
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(diag) => write!(f, "{diag}"),
            Self::DecompressionBudgetExceeded => {
                write!(
                    f,
                    "Archive entry exceeded decompression byte or entry budget"
                )
            }
            Self::ExpansionRatioExceeded => {
                write!(
                    f,
                    "Archive entry exceeded maximum decompression expansion ratio"
                )
            }
            Self::CorruptCompressedStream => {
                write!(
                    f,
                    "Archive compressed stream ended unexpectedly or was malformed"
                )
            }
        }
    }
}

impl std::error::Error for ArchiveError {}

/// Validates archive entry paths against traversal, reserved names, case collisions,
/// and file/directory prefix conflicts before unpacking any payloads.
pub fn validate_archive_paths(raw_paths: &[&str]) -> Result<Vec<RelativePath>, ArchiveError> {
    if raw_paths.len() > MAX_ENTRIES {
        return Err(ArchiveError::Diagnostic(Diagnostic {
            code: ErrorCode::BudgetExceeded,
            entry_index: None,
            line_column: None,
            field: None,
        }));
    }
    let mut parsed = Vec::with_capacity(raw_paths.len());
    let mut folded = BTreeSet::<String>::new();

    for (index, raw) in raw_paths.iter().enumerate() {
        let path = RelativePath::parse(raw).map_err(|mut diag| {
            diag.entry_index = Some(index);
            ArchiveError::Diagnostic(diag)
        })?;
        let key = path.as_str().to_ascii_lowercase();
        if !folded.insert(key.clone()) {
            return Err(ArchiveError::Diagnostic(Diagnostic {
                code: ErrorCode::CaseCollision,
                entry_index: Some(index),
                line_column: None,
                field: None,
            }));
        }
        let mut parent = key.as_str();
        while let Some((prefix, _)) = parent.rsplit_once('/') {
            if folded.contains(prefix) {
                return Err(ArchiveError::Diagnostic(Diagnostic {
                    code: ErrorCode::PathConflict,
                    entry_index: Some(index),
                    line_column: None,
                    field: None,
                }));
            }
            parent = prefix;
        }
        let prefix = format!("{key}/");
        if folded
            .range(prefix.clone()..)
            .next()
            .is_some_and(|existing| existing.starts_with(&prefix))
        {
            return Err(ArchiveError::Diagnostic(Diagnostic {
                code: ErrorCode::PathConflict,
                entry_index: Some(index),
                line_column: None,
                field: None,
            }));
        }
        parsed.push(path);
    }

    Ok(parsed)
}

/// Tracks cumulative uncompressed output across multiple archive entries and unpacks
/// `(count, byte)` RLE-framed test/container streams within `DecompressionLimits`.
#[derive(Debug)]
pub struct BoundedDecompressor {
    limits: DecompressionLimits,
    total_uncompressed_bytes: usize,
    entries_unpacked: usize,
}

impl BoundedDecompressor {
    pub fn new(limits: DecompressionLimits) -> Self {
        Self {
            limits,
            total_uncompressed_bytes: 0,
            entries_unpacked: 0,
        }
    }

    pub fn total_uncompressed_bytes(&self) -> usize {
        self.total_uncompressed_bytes
    }

    /// Unpacks a bounded `(run_length: u8, byte: u8)` pair stream while enforcing
    /// compressed size, per-entry uncompressed size, total uncompressed size, and ratio caps.
    pub fn unpack_rle_entry(
        &mut self,
        compressed: &[u8],
        declared_uncompressed_len: usize,
    ) -> Result<Vec<u8>, ArchiveError> {
        if self.entries_unpacked >= self.limits.max_entries
            || compressed.len() > self.limits.max_compressed_bytes
            || declared_uncompressed_len > self.limits.max_uncompressed_bytes
        {
            return Err(ArchiveError::DecompressionBudgetExceeded);
        }
        let next_total = self
            .total_uncompressed_bytes
            .checked_add(declared_uncompressed_len)
            .ok_or(ArchiveError::DecompressionBudgetExceeded)?;
        if next_total > self.limits.max_total_uncompressed_bytes {
            return Err(ArchiveError::DecompressionBudgetExceeded);
        }

        let ratio_cap = compressed
            .len()
            .max(1)
            .saturating_mul(self.limits.max_expansion_ratio);
        if declared_uncompressed_len > ratio_cap {
            return Err(ArchiveError::ExpansionRatioExceeded);
        }
        if !compressed.len().is_multiple_of(2) {
            return Err(ArchiveError::CorruptCompressedStream);
        }

        let mut out = Vec::with_capacity(declared_uncompressed_len);
        for &[count_byte, value] in compressed.as_chunks::<2>().0 {
            let count = count_byte as usize;
            if count == 0 {
                return Err(ArchiveError::CorruptCompressedStream);
            }
            let new_len = out
                .len()
                .checked_add(count)
                .ok_or(ArchiveError::DecompressionBudgetExceeded)?;
            if new_len > self.limits.max_uncompressed_bytes || new_len > ratio_cap {
                return Err(ArchiveError::ExpansionRatioExceeded);
            }
            out.resize(new_len, value);
        }

        if out.len() != declared_uncompressed_len {
            return Err(ArchiveError::CorruptCompressedStream);
        }
        self.total_uncompressed_bytes = next_total;
        self.entries_unpacked += 1;
        Ok(out)
    }
}

/// RAII staging directory that deletes all temporary files when dropped, including on error.
#[derive(Debug)]
pub struct TempStagingDir {
    path: PathBuf,
}

impl TempStagingDir {
    pub fn create(prefix: &str) -> io::Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(Self { path: dir })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempStagingDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
