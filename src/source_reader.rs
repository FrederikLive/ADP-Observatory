//! Safe, capability-relative, read-only Markdown snapshot foundation.
//! Document bytes and headings stay in memory; the serialized report contains
//! metadata only. A later, explicitly opted-in viewer may consume bounded views.
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{ErrorKind, Read},
    path::Path,
};

const MAX_DOCUMENTS: usize = 128;
const MAX_DOCUMENT_BYTES: usize = 128 * 1024;
const MAX_TOTAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_PATH_BYTES: usize = 4096;
const MAX_COMPONENTS: usize = 64;
const MAX_LINES: usize = 20_000;
const MAX_LINE_BYTES: usize = 4096;
const MAX_HEADINGS: usize = 256;

#[derive(Serialize)]
pub struct SourceInspection {
    pub status: &'static str,
    pub documents: Vec<SourceSummary>,
    pub document_limit: usize,
    pub per_document_byte_limit: usize,
    pub total_byte_limit: usize,
    pub bytes_read: usize,
    pub omitted_documents: usize,
    pub source_text_embedded: bool,
}

#[derive(Serialize)]
pub struct SourceSummary {
    pub path: String,
    pub state: &'static str,
    pub bytes: Option<usize>,
    pub sha256: Option<String>,
    pub line_count: Option<usize>,
    pub heading_count: Option<usize>,
}

#[allow(dead_code)] // Retained for the future opt-in, source-backed Explorer view.
#[derive(Debug)]
struct Heading {
    level: u8,
    title: String,
    start_line: usize,
    end_line: usize,
}

#[derive(Debug)]
struct SourceSnapshot {
    text: String,
    headings: Vec<Heading>,
    digest: String,
    line_count: usize,
}

struct Reader {
    root: Dir,
    bytes_read: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum ReadFailure {
    InvalidPath,
    Unsupported,
    Missing,
    Unsafe,
    NotFile,
    TooLarge,
    BudgetLimited,
    InvalidUtf8,
    LongLine,
    Unreadable,
}

impl ReadFailure {
    fn state(&self) -> &'static str {
        match self {
            Self::InvalidPath => "INVALID_PATH",
            Self::Unsupported => "UNSUPPORTED",
            Self::Missing => "MISSING",
            Self::Unsafe => "UNSAFE",
            Self::NotFile => "NOT_FILE",
            Self::TooLarge => "TOO_LARGE",
            Self::BudgetLimited => "LIMITED",
            Self::InvalidUtf8 => "INVALID_UTF8",
            Self::LongLine => "LONG_LINE",
            Self::Unreadable => "UNREADABLE",
        }
    }
}

impl Reader {
    fn new(root: &Path) -> Result<Self, ReadFailure> {
        let root = Dir::open_ambient_dir(root, ambient_authority())
            .map_err(|_| ReadFailure::Unreadable)?;
        Ok(Self {
            root,
            bytes_read: 0,
        })
    }

    fn read_markdown(&mut self, path: &str) -> Result<SourceSnapshot, ReadFailure> {
        let bytes = self.read_bytes(path, MAX_DOCUMENT_BYTES, MAX_TOTAL_BYTES)?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let text = String::from_utf8(bytes).map_err(|_| ReadFailure::InvalidUtf8)?;
        let line_count = text.lines().count();
        if line_count > MAX_LINES || text.lines().any(|line| line.len() > MAX_LINE_BYTES) {
            return Err(ReadFailure::LongLine);
        }
        let headings = parse_headings(&text);
        Ok(SourceSnapshot {
            text,
            headings,
            digest,
            line_count,
        })
    }

    fn read_bytes(
        &mut self,
        path: &str,
        per_file_limit: usize,
        total_limit: usize,
    ) -> Result<Vec<u8>, ReadFailure> {
        let parts = validate_path(path)?;
        if !path.to_ascii_lowercase().ends_with(".md") {
            return Err(ReadFailure::Unsupported);
        }

        // Each directory is opened relative to a held directory capability.
        // No check-then-fs::read of an ambient path is performed.
        let mut parent = self.root.try_clone().map_err(|_| ReadFailure::Unreadable)?;
        for part in &parts[..parts.len() - 1] {
            let entry = parent.symlink_metadata(part).map_err(map_io)?;
            if entry.file_type().is_symlink() {
                return Err(ReadFailure::Unsafe);
            }
            if !entry.is_dir() {
                return Err(ReadFailure::NotFile);
            }
            parent = parent.open_dir_nofollow(part).map_err(map_open)?;
        }

        let name = parts[parts.len() - 1];
        let entry = parent.symlink_metadata(name).map_err(map_io)?;
        if entry.file_type().is_symlink() {
            return Err(ReadFailure::Unsafe);
        }
        if !entry.is_file() {
            return Err(ReadFailure::NotFile);
        }
        if entry.len() > per_file_limit as u64 {
            return Err(ReadFailure::TooLarge);
        }

        let mut options = OpenOptions::new();
        options.read(true).follow(FollowSymlinks::No);
        #[cfg(unix)]
        options.nonblock(true); // Avoid a blocking special-file open before fstat.
        let file = parent.open_with(name, &options).map_err(map_open)?;
        let opened = file.metadata().map_err(map_io)?;
        if !opened.is_file() || opened.file_type().is_symlink() {
            return Err(ReadFailure::Unsafe);
        }
        if opened.len() > per_file_limit as u64 {
            return Err(ReadFailure::TooLarge);
        }
        let remaining = total_limit.saturating_sub(self.bytes_read);
        if opened.len() > remaining as u64 {
            return Err(ReadFailure::BudgetLimited);
        }

        // Read one extra byte, detecting growth during the read. Never trust
        // metadata alone and never allocate based on untrusted file lengths.
        let allowed = remaining.min(per_file_limit);
        let mut bytes = Vec::new();
        file.take((allowed + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(map_io)?;
        self.bytes_read += bytes.len().min(remaining);
        if bytes.len() > per_file_limit {
            return Err(ReadFailure::TooLarge);
        }
        if bytes.len() > remaining {
            return Err(ReadFailure::BudgetLimited);
        }
        Ok(bytes)
    }
}

fn map_io(error: std::io::Error) -> ReadFailure {
    if error.kind() == ErrorKind::NotFound {
        ReadFailure::Missing
    } else {
        ReadFailure::Unreadable
    }
}

fn map_open(error: std::io::Error) -> ReadFailure {
    if error.kind() == ErrorKind::NotFound {
        ReadFailure::Missing
    } else if error.kind() == ErrorKind::PermissionDenied {
        ReadFailure::Unreadable
    } else {
        // This includes ELOOP/Windows reparse refusal and unexpected races;
        // don't fall back to a less restrictive open.
        ReadFailure::Unsafe
    }
}

fn validate_path(path: &str) -> Result<Vec<&str>, ReadFailure> {
    if path.is_empty()
        || path.len() > MAX_PATH_BYTES
        || path.contains('\\')
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        || path.starts_with('/')
    {
        return Err(ReadFailure::InvalidPath);
    }
    let parts: Vec<_> = path.split('/').collect();
    if parts.len() > MAX_COMPONENTS
        || parts.iter().any(|p| {
            p.is_empty() || *p == "." || *p == ".." || (p.ends_with('.') || p.ends_with(' '))
        })
    {
        return Err(ReadFailure::InvalidPath);
    }
    // Windows reserves these names even with a file extension.
    if parts.iter().any(|p| {
        let stem = p.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
    }) {
        return Err(ReadFailure::InvalidPath);
    }
    Ok(parts)
}

fn parse_headings(text: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut current: Option<Heading> = None;
    for (event, range) in Parser::new(text).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some(Heading {
                    level: match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    },
                    title: String::new(),
                    start_line: line_at(text, range.start),
                    end_line: line_at(text, range.end),
                });
            }
            Event::Text(value) | Event::Code(value) if current.is_some() => {
                if let Some(heading) = &mut current {
                    let room = 256_usize.saturating_sub(heading.title.len());
                    heading
                        .title
                        .push_str(&value.chars().take(room).collect::<String>());
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(mut heading) = current.take() {
                    heading.end_line = line_at(text, range.end.saturating_sub(1));
                    if headings.len() < MAX_HEADINGS {
                        headings.push(heading);
                    }
                }
            }
            _ => {}
        }
    }
    headings
}

fn line_at(text: &str, byte_index: usize) -> usize {
    text.as_bytes()[..byte_index.min(text.len())]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1
}

/// Metadata-only footprint; never estimates tokens or determines conformance.
#[derive(Serialize)]
pub struct ContextFootprint {
    pub rule_version: &'static str,
    pub documents: Vec<FootprintEntry>,
    pub helper_directory_state: &'static str,
    pub helper_entry_limit: usize,
    pub omitted_or_unrecognized_helper_entries: usize,
    pub actual_prompt_usage: &'static str,
    pub conformance: &'static str,
}

#[derive(Serialize)]
pub struct FootprintEntry {
    pub path: String,
    pub role: &'static str,
    pub state: &'static str,
    pub observed_size_bytes: Option<u64>,
    pub exceeds_source_read_limit: Option<bool>,
}

const MAX_HELPER_ENTRIES: usize = 64;

impl Reader {
    /// Observe metadata only via held directory capabilities; no file body read.
    fn observed_size(&self, path: &str) -> Result<u64, ReadFailure> {
        let parts = validate_path(path)?;
        if !path.to_ascii_lowercase().ends_with(".md") {
            return Err(ReadFailure::Unsupported);
        }
        let mut parent = self.root.try_clone().map_err(|_| ReadFailure::Unreadable)?;
        for part in &parts[..parts.len() - 1] {
            let entry = parent.symlink_metadata(part).map_err(map_io)?;
            if entry.file_type().is_symlink() {
                return Err(ReadFailure::Unsafe);
            }
            if !entry.is_dir() {
                return Err(ReadFailure::NotFile);
            }
            parent = parent.open_dir_nofollow(part).map_err(map_open)?;
        }
        let entry = parent
            .symlink_metadata(parts[parts.len() - 1])
            .map_err(map_io)?;
        if entry.file_type().is_symlink() {
            return Err(ReadFailure::Unsafe);
        }
        if !entry.is_file() {
            return Err(ReadFailure::NotFile);
        }
        Ok(entry.len())
    }

    fn helper_candidates(&self) -> Result<(Vec<String>, usize), ReadFailure> {
        let meta = self.root.symlink_metadata(".helpers").map_err(map_io)?;
        if meta.file_type().is_symlink() {
            return Err(ReadFailure::Unsafe);
        }
        if !meta.is_dir() {
            return Err(ReadFailure::NotFile);
        }
        let folder = self.root.open_dir_nofollow(".helpers").map_err(map_open)?;
        let mut paths = Vec::new();
        let mut omitted = 0;
        for (index, entry) in folder
            .entries()
            .map_err(map_io)?
            .take(MAX_HELPER_ENTRIES + 1)
            .enumerate()
        {
            if index == MAX_HELPER_ENTRIES {
                omitted += 1; // Lower bound, not an exact unseen count.
                break;
            }
            let Ok(entry) = entry else {
                omitted += 1;
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                omitted += 1;
                continue;
            };
            let Some(id) = name.strip_suffix(".md") else {
                omitted += 1;
                continue;
            };
            if id.is_empty()
                || id.split('-').any(|part| {
                    part.is_empty()
                        || !part
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                })
            {
                omitted += 1;
                continue;
            }
            paths.push(format!(".helpers/{name}"));
        }
        paths.sort();
        Ok((paths, omitted))
    }
}

/// A bounded set of possible context inputs. Missing optional files are normal.
/// No content, actual prompt load, registration, provenance or compatibility
/// is assessed here; helper filenames are candidates, not verified installations.
pub fn inspect_footprint(root: &Path, active_contract: Option<&str>) -> ContextFootprint {
    let reader = Reader::new(root);
    let mut result = ContextFootprint {
        rule_version: "static-context-footprint-v1",
        documents: Vec::new(),
        helper_directory_state: "UNREADABLE",
        helper_entry_limit: MAX_HELPER_ENTRIES,
        omitted_or_unrecognized_helper_entries: 0,
        actual_prompt_usage: "NOT_ASSESSED",
        conformance: "NOT_ASSESSED",
    };
    let mut paths = vec![
        ("AGENTS.md".to_owned(), "ROUTER"),
        ("ADP.md".to_owned(), "CORE_FULL"),
        ("ADP.min.md".to_owned(), "CORE_COMPACT"),
        (".adp/protocol/ADP.md".to_owned(), "CORE_FULL"),
        (".adp/protocol/ADP.min.md".to_owned(), "CORE_COMPACT"),
        ("docs/STATUS.md".to_owned(), "STATUS"),
        ("docs/CONTINUITY.md".to_owned(), "CONTINUITY"),
        ("docs/PRODUCT.md".to_owned(), "CANONICAL"),
        ("docs/ARCHITECTURE.md".to_owned(), "CANONICAL"),
        ("docs/QUALITY.md".to_owned(), "CANONICAL"),
    ];
    if let Some(path) = active_contract {
        paths.push((path.to_owned(), "ACTIVE_CONTRACT"));
    }
    if let Ok(ref reader) = reader {
        match reader.helper_candidates() {
            Ok((helpers, omitted)) => {
                result.helper_directory_state = if omitted == 0 { "COMPLETE" } else { "PARTIAL" };
                result.omitted_or_unrecognized_helper_entries = omitted;
                paths.extend(helpers.into_iter().map(|path| (path, "HELPER_CANDIDATE")));
            }
            Err(failure) => {
                result.helper_directory_state = failure.state();
            }
        }
    }
    for (path, role) in paths {
        let observed = match &reader {
            Ok(reader) => reader.observed_size(&path),
            Err(_) => Err(ReadFailure::Unreadable),
        };
        let (state, size) = match observed {
            Ok(size) => ("PRESENT", Some(size)),
            Err(failure) => (failure.state(), None),
        };
        result.documents.push(FootprintEntry {
            path,
            role,
            state,
            observed_size_bytes: size,
            exceeds_source_read_limit: size.map(|n| n > MAX_DOCUMENT_BYTES as u64),
        });
    }
    result
}

/// Local byte fingerprints, not authenticated source comparisons. This has a
/// separate read budget; the static footprint remains metadata-only.
const FINGERPRINT_FILE_LIMIT: usize = 256 * 1024;
const FINGERPRINT_TOTAL_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Serialize)]
pub struct GuidanceFingerprints {
    pub rule_version: &'static str,
    pub documents: Vec<GuidanceFingerprint>,
    pub per_file_byte_limit: usize,
    pub total_byte_limit: usize,
    pub bytes_read: usize,
    pub source_comparison: &'static str,
}

#[derive(Serialize)]
pub struct GuidanceFingerprint {
    pub path: String,
    pub state: &'static str,
    pub bytes: Option<usize>,
    pub sha256: Option<String>,
}

/// Reuse the footprint's bounded candidate set; do not discover arbitrary
/// files or follow links. Hash only Core copies and Helper candidates.
pub fn inspect_guidance_fingerprints(
    root: &Path,
    footprint: &ContextFootprint,
) -> GuidanceFingerprints {
    let mut result = GuidanceFingerprints {
        rule_version: "guidance-fingerprint-v1",
        documents: Vec::new(),
        per_file_byte_limit: FINGERPRINT_FILE_LIMIT,
        total_byte_limit: FINGERPRINT_TOTAL_LIMIT,
        bytes_read: 0,
        source_comparison: "NOT_ASSESSED",
    };
    let mut reader = Reader::new(root);
    for row in footprint
        .documents
        .iter()
        .filter(|row| matches!(row.role, "CORE_FULL" | "CORE_COMPACT" | "HELPER_CANDIDATE"))
    {
        let observed = match &mut reader {
            Ok(reader) => {
                reader.read_bytes(&row.path, FINGERPRINT_FILE_LIMIT, FINGERPRINT_TOTAL_LIMIT)
            }
            Err(_) => Err(ReadFailure::Unreadable),
        };
        let (state, bytes, sha256) = match observed {
            Ok(bytes) => (
                "HASHED",
                Some(bytes.len()),
                Some(format!("{:x}", Sha256::digest(&bytes))),
            ),
            Err(failure) => (failure.state(), None, None),
        };
        result.documents.push(GuidanceFingerprint {
            path: row.path.clone(),
            state,
            bytes,
            sha256,
        });
    }
    if let Ok(reader) = reader {
        result.bytes_read = reader.bytes_read;
    }
    result
}

/// Read only named, in-root documents (bounded by count and aggregate bytes).
/// Do not serialize document contents: opt-in source export is a later feature.
pub fn inspect(root: &Path, contract_paths: impl Iterator<Item = String>) -> SourceInspection {
    // Respect work ledger order so the document limit cannot starve
    // active/recent contracts; independent context records always come first.
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for path in ["docs/STATUS.md".to_owned(), "docs/CONTINUITY.md".to_owned()]
        .into_iter()
        .chain(contract_paths)
    {
        if seen.insert(path.clone()) {
            paths.push(path);
        }
    }
    let omitted_documents = paths.len().saturating_sub(MAX_DOCUMENTS);
    let reader = Reader::new(root);
    let mut inspection = SourceInspection {
        status: "COMPLETE",
        documents: Vec::new(),
        document_limit: MAX_DOCUMENTS,
        per_document_byte_limit: MAX_DOCUMENT_BYTES,
        total_byte_limit: MAX_TOTAL_BYTES,
        bytes_read: 0,
        omitted_documents,
        source_text_embedded: false,
    };
    match reader {
        Ok(mut reader) => {
            for path in paths.into_iter().take(MAX_DOCUMENTS) {
                let record = match reader.read_markdown(&path) {
                    Ok(snapshot) => SourceSummary {
                        path,
                        state: "READABLE",
                        bytes: Some(snapshot.text.len()),
                        sha256: Some(snapshot.digest),
                        line_count: Some(snapshot.line_count),
                        heading_count: Some(snapshot.headings.len()),
                    },
                    Err(failure) => SourceSummary {
                        path,
                        state: failure.state(),
                        bytes: None,
                        sha256: None,
                        line_count: None,
                        heading_count: None,
                    },
                };
                inspection.documents.push(record);
            }
            inspection.bytes_read = reader.bytes_read;
        }
        Err(_) => {
            inspection.status = "PARTIAL";
            for path in paths.into_iter().take(MAX_DOCUMENTS) {
                inspection.documents.push(SourceSummary {
                    path,
                    state: "UNREADABLE",
                    bytes: None,
                    sha256: None,
                    line_count: None,
                    heading_count: None,
                });
            }
        }
    }
    if omitted_documents > 0
        || inspection
            .documents
            .iter()
            .any(|d| d.state != "READABLE" && d.state != "MISSING")
    {
        inspection.status = "PARTIAL";
    }
    inspection
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static NEXT_TEST_ROOT: AtomicU64 = AtomicU64::new(0);

    fn with_project(test: impl FnOnce(&Path)) {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "obs-source-{}-{id}-{}",
            std::process::id(),
            NEXT_TEST_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(root.join("docs/work")).unwrap();
        test(&root);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fingerprints_hash_exact_bytes_without_source_claims() {
        with_project(|root| {
            let path = root.join("ADP.md");
            let mut original = vec![b'x'; MAX_DOCUMENT_BYTES + 1];
            original[0] = b'\r';
            fs::write(&path, &original).unwrap();
            fs::write(
                root.join("ADP.min.md"),
                vec![b'x'; FINGERPRINT_FILE_LIMIT + 1],
            )
            .unwrap();
            let footprint = inspect_footprint(root, None);
            let report = inspect_guidance_fingerprints(root, &footprint);
            let row = report
                .documents
                .iter()
                .find(|row| row.path == "ADP.md")
                .unwrap();
            assert_eq!(row.state, "HASHED");
            assert_eq!(row.bytes, Some(original.len()));
            assert_eq!(row.sha256, Some(format!("{:x}", Sha256::digest(&original))));
            assert_eq!(report.source_comparison, "NOT_ASSESSED");
            let oversized = report
                .documents
                .iter()
                .find(|row| row.path == "ADP.min.md")
                .unwrap();
            assert_eq!(oversized.state, "TOO_LARGE");
            assert!(oversized.sha256.is_none());
            original[0] = b'\n';
            fs::write(&path, &original).unwrap();
            let changed = inspect_guidance_fingerprints(root, &footprint);
            assert_ne!(
                row.sha256,
                changed
                    .documents
                    .iter()
                    .find(|row| row.path == "ADP.md")
                    .unwrap()
                    .sha256
            );
            assert_eq!(fs::read(path).unwrap(), original);
        });
    }

    #[cfg(unix)]
    #[test]
    fn fingerprints_refuse_symlinked_core() {
        with_project(|root| {
            use std::os::unix::fs::symlink;
            fs::write(root.join("other.md"), b"outside candidate").unwrap();
            symlink(root.join("other.md"), root.join("ADP.md")).unwrap();
            let report = inspect_guidance_fingerprints(root, &inspect_footprint(root, None));
            let row = report
                .documents
                .iter()
                .find(|row| row.path == "ADP.md")
                .unwrap();
            assert_eq!(row.state, "UNSAFE");
            assert!(row.sha256.is_none());
        });
    }

    #[test]
    fn context_footprint_observes_oversized_status_without_reading_or_estimating_tokens() {
        with_project(|root| {
            let status = root.join("docs/STATUS.md");
            fs::write(&status, vec![b'x'; 306_000]).unwrap();
            fs::write(root.join("AGENTS.md"), b"router").unwrap();
            fs::create_dir(root.join(".helpers")).unwrap();
            fs::write(root.join(".helpers/director-worker-loop.md"), b"candidate").unwrap();
            let report = inspect_footprint(root, None);
            let row = report
                .documents
                .iter()
                .find(|row| row.role == "STATUS")
                .unwrap();
            assert_eq!(row.observed_size_bytes, Some(306_000));
            assert_eq!(row.exceeds_source_read_limit, Some(true));
            assert_eq!(report.helper_directory_state, "COMPLETE");
            assert!(report.documents.iter().any(|row| {
                row.role == "HELPER_CANDIDATE" && row.observed_size_bytes == Some(9)
            }));
            assert_eq!(report.actual_prompt_usage, "NOT_ASSESSED");
            assert_eq!(report.conformance, "NOT_ASSESSED");
            assert_eq!(fs::metadata(status).unwrap().len(), 306_000);
        });
    }

    #[test]
    fn context_footprint_missing_and_invalid_are_not_zero() {
        with_project(|root| {
            let report = inspect_footprint(root, Some("../outside.md"));
            assert_eq!(report.helper_directory_state, "MISSING");
            assert!(report.documents.iter().any(|row| {
                row.role == "ACTIVE_CONTRACT"
                    && row.state == "INVALID_PATH"
                    && row.observed_size_bytes.is_none()
            }));
            assert!(report.documents.iter().any(|row| {
                row.role == "STATUS"
                    && row.state == "MISSING"
                    && row.exceeds_source_read_limit.is_none()
            }));
        });
    }

    #[test]
    fn context_footprint_helper_listing_is_bounded() {
        with_project(|root| {
            fs::create_dir(root.join(".helpers")).unwrap();
            for index in 0..70 {
                fs::write(root.join(format!(".helpers/helper-{index}.md")), b"x").unwrap();
            }
            let report = inspect_footprint(root, None);
            assert_eq!(report.helper_directory_state, "PARTIAL");
            assert_eq!(
                report
                    .documents
                    .iter()
                    .filter(|row| row.role == "HELPER_CANDIDATE")
                    .count(),
                64
            );
            assert!(report.omitted_or_unrecognized_helper_entries > 0);
        });
    }

    #[cfg(unix)]
    #[test]
    fn context_footprint_refuses_symlinked_helpers_and_status() {
        with_project(|root| {
            use std::os::unix::fs::symlink;
            fs::write(root.join("outside.md"), b"outside").unwrap();
            symlink(root.join("outside.md"), root.join("docs/STATUS.md")).unwrap();
            symlink(root.join("docs"), root.join(".helpers")).unwrap();
            let report = inspect_footprint(root, None);
            assert_eq!(report.helper_directory_state, "UNSAFE");
            let row = report
                .documents
                .iter()
                .find(|row| row.role == "STATUS")
                .unwrap();
            assert_eq!(row.state, "UNSAFE");
            assert_eq!(row.observed_size_bytes, None);
        });
    }

    #[test]
    fn reads_headings_with_exact_source_lines_without_serializing_text() {
        with_project(|root| {
            let path = root.join("docs/work/WORK-É.md");
            let text = "# Purpose\n\nExample\n\n```md\n# Not a heading\n```\n\n## Acceptance criteria\n- [ ] Check\n";
            fs::write(&path, text).unwrap();
            let mut reader = Reader::new(root).unwrap();
            let result = reader.read_markdown("docs/work/WORK-É.md").unwrap();
            assert_eq!(result.headings.len(), 2);
            assert_eq!(result.headings[0].level, 1);
            assert_eq!(result.headings[0].title, "Purpose");
            assert_eq!(result.headings[0].start_line, 1);
            assert_eq!(result.headings[1].start_line, 9);
            assert_eq!(result.headings[1].title, "Acceptance criteria");
            assert_eq!(result.line_count, 10);
            let output = serde_json::to_string(&inspect(
                root,
                ["docs/work/WORK-É.md".to_owned()].into_iter(),
            ))
            .unwrap();
            assert!(!output.contains("Acceptance criteria"));
            assert!(!output.contains("Example"));
            assert!(output.contains("READABLE"));
        });
    }

    #[test]
    fn refuses_outside_paths_and_unsupported_content() {
        with_project(|root| {
            let mut reader = Reader::new(root).unwrap();
            for name in [
                "../private.md",
                "/tmp/private.md",
                "C:/private.md",
                "docs/./work.md",
                "docs//a.md",
                "docs/CON.md",
            ] {
                assert_eq!(
                    reader.read_markdown(name).unwrap_err(),
                    ReadFailure::InvalidPath
                );
            }
            assert_eq!(
                reader.read_markdown("docs/file.json").unwrap_err(),
                ReadFailure::Unsupported
            );
            assert_eq!(reader.bytes_read, 0);
        });
    }

    #[test]
    fn enforces_bounded_file_size_and_invalid_utf8() {
        with_project(|root| {
            fs::write(
                root.join("docs/work/huge.md"),
                vec![b'x'; MAX_DOCUMENT_BYTES + 1],
            )
            .unwrap();
            fs::write(root.join("docs/work/bad.md"), [0xff, 0xfe]).unwrap();
            fs::write(
                root.join("docs/work/long.md"),
                "x".repeat(MAX_LINE_BYTES + 1),
            )
            .unwrap();
            let mut reader = Reader::new(root).unwrap();
            assert_eq!(
                reader.read_markdown("docs/work/huge.md").unwrap_err(),
                ReadFailure::TooLarge
            );
            assert_eq!(
                reader.read_markdown("docs/work/bad.md").unwrap_err(),
                ReadFailure::InvalidUtf8
            );
            assert_eq!(
                reader.read_markdown("docs/work/long.md").unwrap_err(),
                ReadFailure::LongLine
            );
        });
    }

    #[test]
    fn absence_does_not_hide_other_records_or_create_missing_index() {
        with_project(|root| {
            fs::write(root.join("docs/STATUS.md"), "# Status").unwrap();
            let a = inspect(root, std::iter::empty());
            assert_eq!(a.documents.len(), 2);
            assert!(a
                .documents
                .iter()
                .any(|d| d.path == "docs/STATUS.md" && d.state == "READABLE"));
            assert!(a
                .documents
                .iter()
                .any(|d| d.path == "docs/CONTINUITY.md" && d.state == "MISSING"));
            assert!(!root.join(".project/WORK.json").exists());
        });
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinks_at_each_component_and_special_files() {
        use std::os::unix::fs::symlink;
        with_project(|root| {
            fs::write(root.join("docs/work/original.md"), "# Original").unwrap();
            symlink(
                root.join("docs/work/original.md"),
                root.join("docs/work/file-link.md"),
            )
            .unwrap();
            symlink(root.join("docs/work"), root.join("shortcut")).unwrap();
            let mut reader = Reader::new(root).unwrap();
            assert_eq!(
                reader.read_markdown("docs/work/file-link.md").unwrap_err(),
                ReadFailure::Unsafe
            );
            assert_eq!(
                reader.read_markdown("shortcut/original.md").unwrap_err(),
                ReadFailure::Unsafe
            );
            assert_eq!(
                reader.read_markdown("docs/work").unwrap_err(),
                ReadFailure::Unsupported
            );
        });
    }

    #[cfg(windows)]
    #[test]
    fn windows_junction_to_external_directory_is_refused() {
        use std::process::Command;
        with_project(|root| {
            let external = root.with_extension("external");
            fs::create_dir_all(&external).unwrap();
            fs::write(external.join("outside.md"), "# EXTERNAL_SECRET").unwrap();
            let junction = root.join("junction");
            // PowerShell creates a real NTFS junction without developer mode.
            // Escape PowerShell single-quoted strings even for local fixture paths.
            let link_path = junction.to_string_lossy().replace('\'', "''");
            let target_path = external.to_string_lossy().replace('\'', "''");
            let command = format!(
                "New-Item -ItemType Junction -Path '{link_path}' -Target '{target_path}' -ErrorAction Stop | Out-Null"
            );
            let output = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &command])
                .output()
                .expect("create junction");
            assert!(
                output.status.success(),
                "junction setup failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let mut reader = Reader::new(root).unwrap();
            assert!(
                reader.read_markdown("junction/outside.md").is_err(),
                "junction cannot open external content"
            );
            assert_eq!(reader.bytes_read, 0);
            fs::remove_dir(&junction).unwrap();
            fs::remove_dir_all(&external).unwrap();
        });
    }

    #[test]
    fn preserves_contract_order_and_context_priority_under_limits() {
        with_project(|root| {
            fs::write(root.join("docs/STATUS.md"), "# Status").unwrap();
            let list = (0..300)
                .rev()
                .map(|id| format!("docs/work/WORK-{id:03}.md"));
            let result = inspect(root, list);
            assert_eq!(result.documents.len(), MAX_DOCUMENTS);
            assert_eq!(result.documents[0].path, "docs/STATUS.md");
            assert_eq!(result.documents[1].path, "docs/CONTINUITY.md");
            assert_eq!(result.documents[2].path, "docs/work/WORK-299.md");
            assert_eq!(result.omitted_documents, 302 - MAX_DOCUMENTS);
        });
    }

    #[test]
    fn document_count_limit_is_observable() {
        with_project(|root| {
            let records = (0..300).map(|i| format!("docs/work/WORK-{i}.md"));
            let result = inspect(root, records);
            assert_eq!(result.documents.len(), MAX_DOCUMENTS);
            assert_eq!(result.omitted_documents, 302 - MAX_DOCUMENTS);
            assert_eq!(result.status, "PARTIAL");
        });
    }
}
