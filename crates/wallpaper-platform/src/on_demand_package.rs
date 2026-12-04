//! Decoupled on-demand package index for gigabyte-scale packages.
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};

use wallpaper_format::{
    Diagnostic, ErrorCode, MAX_ENTRIES, MAX_FILE_BYTES, MAX_MANIFEST_BYTES, Manifest, RelativePath,
};

/// Descriptor for an indexed package entry stored in a seekable container or directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedEntry {
    pub path: RelativePath,
    pub offset: u64,
    pub byte_len: u64,
}

/// Validated metadata index for a package whose total installed size may exceed RAM
/// (e.g., gigabyte-scale media packages), loading approved entries on demand via bounded reads.
#[derive(Debug)]
pub struct OnDemandPackageIndex {
    manifest: Manifest,
    total_installed_bytes: u64,
    resident_index_bytes: usize,
    entries: BTreeMap<RelativePath, IndexedEntry>,
}

impl OnDemandPackageIndex {
    /// Builds and validates an on-demand index from `(relative_path, offset, byte_len)` metadata
    /// and a seekable reader from which only `manifest.json` is read eagerly.
    pub fn from_metadata<R: Read + Seek>(
        reader: &mut R,
        raw_entries: Vec<(String, u64, u64)>,
    ) -> Result<Self, OnDemandError> {
        if raw_entries.len() > MAX_ENTRIES {
            return Err(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::BudgetExceeded,
                entry_index: None,
                line_column: None,
                field: None,
            }));
        }

        let mut entries = BTreeMap::new();
        let mut folded = BTreeMap::<String, usize>::new();
        let mut total_installed_bytes = 0u64;

        for (index, (raw_path, offset, byte_len)) in raw_entries.into_iter().enumerate() {
            let path = RelativePath::parse(&raw_path).map_err(|mut diag| {
                diag.entry_index = Some(index);
                OnDemandError::Diagnostic(diag)
            })?;
            let key = path.as_str().to_ascii_lowercase();
            if folded.contains_key(&key) {
                return Err(OnDemandError::Diagnostic(Diagnostic {
                    code: ErrorCode::CaseCollision,
                    entry_index: Some(index),
                    line_column: None,
                    field: None,
                }));
            }
            let mut parent = key.as_str();
            while let Some((prefix, _)) = parent.rsplit_once('/') {
                if folded.contains_key(prefix) {
                    return Err(OnDemandError::Diagnostic(Diagnostic {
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
                .is_some_and(|(existing, _)| existing.starts_with(&prefix))
            {
                return Err(OnDemandError::Diagnostic(Diagnostic {
                    code: ErrorCode::PathConflict,
                    entry_index: Some(index),
                    line_column: None,
                    field: None,
                }));
            }
            folded.insert(key, index);
            total_installed_bytes = total_installed_bytes
                .checked_add(byte_len)
                .ok_or(OnDemandError::SizeOverflow)?;
            entries.insert(
                path.clone(),
                IndexedEntry {
                    path,
                    offset,
                    byte_len,
                },
            );
        }

        let manifest_path =
            RelativePath::parse("manifest.json").map_err(OnDemandError::Diagnostic)?;
        let manifest_entry = entries
            .get(&manifest_path)
            .ok_or(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::MissingManifest,
                entry_index: None,
                line_column: None,
                field: None,
            }))?
            .clone();
        if manifest_entry.byte_len > MAX_MANIFEST_BYTES as u64 {
            return Err(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::BudgetExceeded,
                entry_index: None,
                line_column: None,
                field: Some("manifest.json"),
            }));
        }

        let manifest_bytes = read_bounded_slice(
            reader,
            manifest_entry.offset,
            manifest_entry.byte_len,
            MAX_MANIFEST_BYTES,
        )?;
        let resident_index_bytes = manifest_bytes.len();
        let manifest = Manifest::parse(&manifest_bytes).map_err(OnDemandError::Diagnostic)?;

        if !entries.contains_key(manifest.entry()) {
            return Err(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::MissingSource,
                entry_index: None,
                line_column: None,
                field: Some("entry"),
            }));
        }
        if let Some(script) = manifest.script()
            && !entries.contains_key(script)
        {
            return Err(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::MissingSource,
                entry_index: None,
                line_column: None,
                field: Some("script"),
            }));
        }

        Ok(Self {
            manifest,
            total_installed_bytes,
            resident_index_bytes,
            entries,
        })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn total_installed_bytes(&self) -> u64 {
        self.total_installed_bytes
    }

    pub fn resident_index_bytes(&self) -> usize {
        self.resident_index_bytes
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Loads an approved entry on demand through a bounded read (`<= max_read_bytes <= MAX_FILE_BYTES`).
    pub fn load_entry<R: Read + Seek>(
        &self,
        reader: &mut R,
        path: &RelativePath,
        max_read_bytes: usize,
    ) -> Result<Vec<u8>, OnDemandError> {
        let entry = self
            .entries
            .get(path)
            .ok_or(OnDemandError::Diagnostic(Diagnostic {
                code: ErrorCode::MissingSource,
                entry_index: None,
                line_column: None,
                field: None,
            }))?;
        let cap = max_read_bytes.min(MAX_FILE_BYTES);
        read_bounded_slice(reader, entry.offset, entry.byte_len, cap)
    }
}

fn read_bounded_slice<R: Read + Seek>(
    reader: &mut R,
    offset: u64,
    declared_len: u64,
    max_bytes: usize,
) -> Result<Vec<u8>, OnDemandError> {
    if declared_len > max_bytes as u64 {
        return Err(OnDemandError::ReadBudgetExceeded);
    }
    let len = usize::try_from(declared_len).map_err(|_| OnDemandError::ReadBudgetExceeded)?;
    reader
        .seek(SeekFrom::Start(offset))
        .map_err(OnDemandError::Io)?;
    let mut buf = Vec::with_capacity(len.min(64 * 1024));
    reader
        .take(declared_len)
        .read_to_end(&mut buf)
        .map_err(OnDemandError::Io)?;
    if buf.len() != len {
        return Err(OnDemandError::UnexpectedEof);
    }
    Ok(buf)
}

#[derive(Debug)]
pub enum OnDemandError {
    Diagnostic(Diagnostic),
    Io(io::Error),
    ReadBudgetExceeded,
    UnexpectedEof,
    SizeOverflow,
}

impl std::fmt::Display for OnDemandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(diag) => write!(f, "{diag}"),
            Self::Io(err) => write!(f, "On-demand I/O failed: {err}"),
            Self::ReadBudgetExceeded => write!(f, "On-demand entry read exceeded active budget"),
            Self::UnexpectedEof => write!(f, "On-demand entry ended before declared byte length"),
            Self::SizeOverflow => write!(f, "Package installed size overflowed u64"),
        }
    }
}

impl std::error::Error for OnDemandError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sparse seekable stream simulating a >2 GiB package without allocating 2 GiB of RAM.
    struct SparseGigabyteStream {
        slices: Vec<(u64, Vec<u8>)>,
        total_len: u64,
        pos: u64,
    }

    impl Read for SparseGigabyteStream {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.total_len || out.is_empty() {
                return Ok(0);
            }
            for (start, data) in &self.slices {
                let end = *start + data.len() as u64;
                if self.pos >= *start && self.pos < end {
                    let offset = (self.pos - *start) as usize;
                    let avail = (data.len() - offset).min(out.len());
                    out[..avail].copy_from_slice(&data[offset..offset + avail]);
                    self.pos += avail as u64;
                    return Ok(avail);
                }
            }
            let avail = ((self.total_len - self.pos) as usize).min(out.len());
            out[..avail].fill(0);
            self.pos += avail as u64;
            Ok(avail)
        }
    }

    impl Seek for SparseGigabyteStream {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            let next = match pos {
                SeekFrom::Start(offset) => offset,
                SeekFrom::End(delta) => (self.total_len as i64 + delta) as u64,
                SeekFrom::Current(delta) => (self.pos as i64 + delta) as u64,
            };
            self.pos = next;
            Ok(self.pos)
        }
    }

    #[test]
    fn loads_approved_entries_from_two_gib_package_with_tiny_resident_memory() {
        let manifest = br#"{"formatVersion":1,"apiVersion":1,"id":"gigabyte-scene","name":"Gigabyte Scene","entry":"index.html","preferredFps":60,"permissions":[]}"#.to_vec();
        let html = b"<html><body><div id='hero'></div></body></html>".to_vec();
        let two_gib: u64 = 2 * 1024 * 1024 * 1024;

        let mut stream = SparseGigabyteStream {
            slices: vec![(0, manifest.clone()), (4096, html.clone())],
            total_len: 8192 + two_gib,
            pos: 0,
        };

        let entries = vec![
            ("manifest.json".to_owned(), 0, manifest.len() as u64),
            ("index.html".to_owned(), 4096, html.len() as u64),
            ("assets/archive-pack.bin".to_owned(), 8192, two_gib),
        ];

        let index =
            OnDemandPackageIndex::from_metadata(&mut stream, entries).expect("index 2 GiB package");
        assert!(index.total_installed_bytes() >= two_gib);
        assert!(index.resident_index_bytes() < 4096);

        let entry_path = RelativePath::parse("index.html").expect("valid path");
        let loaded = index
            .load_entry(&mut stream, &entry_path, 64 * 1024)
            .expect("load small html entry");
        assert_eq!(loaded, html);

        let big_path = RelativePath::parse("assets/archive-pack.bin").expect("valid path");
        let err = index
            .load_entry(&mut stream, &big_path, MAX_FILE_BYTES)
            .expect_err("must reject 2 GiB single-entry read");
        assert!(matches!(err, OnDemandError::ReadBudgetExceeded));
    }
}
