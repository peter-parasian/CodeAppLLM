use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::Channel;
use walkdir::WalkDir;

use crate::config::*;
use crate::state::{Entry, Inner};

#[derive(Serialize, Clone)]
pub struct EntryDto {
    pub path: String,
    pub size: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScanBatch {
    pub entries: Vec<EntryDto>,
    pub scanned: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub added: u64,
    pub errors: u64,
    pub limit_reached: bool,
    pub cancelled: bool,
    pub dialog_cancelled: bool,
    pub max_files: usize,
}

impl ScanSummary {
    pub fn new() -> Self {
        Self {
            added: 0,
            errors: 0,
            limit_reached: false,
            cancelled: false,
            dialog_cancelled: false,
            max_files: MAX_FILES,
        }
    }
    pub fn dialog_cancelled() -> Self {
        Self { dialog_cancelled: true, ..Self::new() }
    }
}

fn unique_root_path(files: &HashMap<String, Entry>, name: &str) -> String {
    if !files.contains_key(name) {
        return name.to_owned();
    }
    let (base, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 1u32;
    loop {
        let candidate = format!("{base} ({n}){ext}");
        if !files.contains_key(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

struct Committer<'a> {
    inner: &'a Inner,
    cancel: &'a AtomicBool,
    channel: &'a Channel<ScanBatch>,
    unique_root: bool,
    pending: Vec<(String, Entry)>,
    last_flush: Instant,
    scanned: u64,
}

impl<'a> Committer<'a> {
    fn new(
        inner: &'a Inner,
        cancel: &'a AtomicBool,
        channel: &'a Channel<ScanBatch>,
        unique_root: bool,
    ) -> Self {
        Self {
            inner,
            cancel,
            channel,
            unique_root,
            pending: Vec::with_capacity(SCAN_FLUSH_COUNT),
            last_flush: Instant::now(),
            scanned: 0,
        }
    }

    fn total(&self) -> u64 {
        self.scanned + self.pending.len() as u64
    }

    fn push(&mut self, key: String, entry: Entry) -> bool {
        self.pending.push((key, entry));
        if self.pending.len() >= SCAN_FLUSH_COUNT || self.last_flush.elapsed() >= SCAN_FLUSH_INTERVAL {
            return self.flush();
        }
        true
    }

    fn flush(&mut self) -> bool {
        if self.pending.is_empty() {
            return true;
        }
        let mut dto = Vec::with_capacity(self.pending.len());
        {
            let mut store = self.inner.store();
            if self.cancel.load(Ordering::SeqCst) {
                self.pending.clear();
                return false;
            }
            for (key, entry) in self.pending.drain(..) {
                let key = if self.unique_root {
                    unique_root_path(&store.files, &key)
                } else {
                    key
                };
                dto.push(EntryDto { path: key.clone(), size: entry.size });
                store.files.insert(key, entry);
            }
        }
        self.scanned += dto.len() as u64;
        self.last_flush = Instant::now();
        self.channel.send(ScanBatch { entries: dto, scanned: self.scanned }).is_ok()
    }
}

fn is_skipped_dir(name: &OsStr) -> bool {
    name.to_str().map_or(false, |n| SKIP_DIRS.contains(&n))
}

fn root_display_name(root: &Path) -> String {
    match root.file_name() {
        Some(n) => n.to_string_lossy().into_owned(),
        None => {
            let s: String = root
                .to_string_lossy()
                .chars()
                .filter(|c| !matches!(c, ':' | '\\' | '/'))
                .collect();
            if s.is_empty() { "root".to_owned() } else { s }
        }
    }
}

fn virtual_path(root_name: &str, rel: &Path) -> String {
    let mut s = String::from(root_name);
    for comp in rel.components() {
        s.push('/');
        s.push_str(&comp.as_os_str().to_string_lossy());
    }
    s
}

pub fn scan_folder(
    inner: &Inner,
    cancel: &AtomicBool,
    root: &Path,
    channel: &Channel<ScanBatch>,
) -> ScanSummary {
    let mut summary = ScanSummary::new();
    let root_name = root_display_name(root);
    let base = inner.store().files.len();
    let mut committer = Committer::new(inner, cancel, channel, false);

    let walker = WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_dir() && is_skipped_dir(e.file_name())));

    for item in walker {
        if cancel.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }
        let entry = match item {
            Ok(e) => e,
            Err(_) => {
                summary.errors += 1; 
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue; 
        }
        if base + committer.total() as usize >= MAX_FILES {
            summary.limit_reached = true;
            break;
        }
        let size = match entry.metadata() {
            Ok(m) => m.len(),
            Err(_) => {
                summary.errors += 1;
                continue;
            }
        };
        let rel = match entry.path().strip_prefix(root) {
            Ok(r) => r,
            Err(_) => {
                summary.errors += 1;
                continue;
            }
        };
        let key = virtual_path(&root_name, rel);
        if !committer.push(key, Entry { path: entry.path().to_path_buf(), size }) {
            summary.cancelled = true;
            break;
        }
    }

    if !committer.flush() {
        summary.cancelled = true;
    }
    summary.added = committer.total();
    summary
}

pub fn scan_files(
    inner: &Inner,
    cancel: &AtomicBool,
    paths: Vec<PathBuf>,
    channel: &Channel<ScanBatch>,
) -> ScanSummary {
    let mut summary = ScanSummary::new();
    let base = inner.store().files.len();
    let mut committer = Committer::new(inner, cancel, channel, true);

    for path in paths {
        if cancel.load(Ordering::Relaxed) {
            summary.cancelled = true;
            break;
        }
        if base + committer.total() as usize >= MAX_FILES {
            summary.limit_reached = true;
            break;
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            summary.errors += 1;
            continue;
        };
        match fs::metadata(&path) {
            Ok(m) if m.is_file() => {
                if !committer.push(name, Entry { path, size: m.len() }) {
                    summary.cancelled = true;
                    break;
                }
            }
            _ => summary.errors += 1,
        }
    }

    if !committer.flush() {
        summary.cancelled = true;
    }
    summary.added = committer.total();
    summary
}