use std::cmp::Ordering as CmpOrdering;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use serde::Serialize;

use crate::config::*;
use crate::error::AppError;
use crate::language::detect_language;
use crate::state::Inner;

pub struct Snapshot {
    pub key: String,
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CopyResult {
    pub included: u64,
    pub skipped_large: u64,
    pub skipped_binary: u64,
    pub unreadable: u64,
    pub bytes: u64,
}

#[derive(Serialize, Clone)]
pub struct BuildProgress {
    pub done: u64,
    pub total: u64,
}

pub struct Built {
    pub text: String,
    pub stats: CopyResult,
    pub truncated: bool,
}

#[derive(Clone, Copy)]
pub enum Mode {
    Full,
    Preview,
}

enum BlockResult {
    Block(String),
    Binary,
    TooLarge,
    Unreadable,
    Cancelled,
}

pub fn cmp_name(a: &str, b: &str) -> CmpOrdering {
    a.chars()
        .flat_map(char::to_lowercase)
        .cmp(b.chars().flat_map(char::to_lowercase))
        .then_with(|| a.cmp(b))
}

pub fn snapshot(inner: &Inner) -> Vec<Snapshot> {
    let mut v: Vec<Snapshot> = {
        let store = inner.store();
        store
            .files
            .iter()
            .map(|(k, e)| Snapshot { key: k.clone(), path: e.path.clone(), size: e.size })
            .collect()
    };
    v.sort_by(|a, b| cmp_name(&a.key, &b.key));
    v
}

#[derive(Default)]
struct Node {
    dirs: BTreeMap<String, Node>,
    files: Vec<String>,
}

fn write_tree(node: &Node, prefix: &str, out: &mut String) {
    let mut dirs: Vec<(&String, &Node)> = node.dirs.iter().collect();
    dirs.sort_by(|a, b| cmp_name(a.0, b.0));
    let mut files: Vec<&String> = node.files.iter().collect();
    files.sort_by(|a, b| cmp_name(a, b));

    for (i, (name, child)) in dirs.iter().enumerate() {
        let is_last = i == dirs.len() - 1 && files.is_empty();
        out.push_str(prefix);
        out.push_str(if is_last { "└── " } else { "├── " });
        out.push_str(name);
        out.push_str("/\n");
        let next = format!("{prefix}{}", if is_last { "    " } else { "│   " });
        write_tree(child, &next, out);
    }
    for (i, name) in files.iter().enumerate() {
        let is_last = i == files.len() - 1;
        out.push_str(prefix);
        out.push_str(if is_last { "└── " } else { "├── " });
        out.push_str(name);
        out.push('\n');
    }
}

fn render_tree<'a>(keys: impl Iterator<Item = &'a str>) -> String {
    let mut root = Node::default();
    for key in keys {
        let mut cur = &mut root;
        let mut parts = key.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_some() {
                cur = cur.dirs.entry(part.to_owned()).or_default();
            } else {
                cur.files.push(part.to_owned());
            }
        }
    }
    let mut out = String::new();
    write_tree(&root, "", &mut out);
    out.truncate(out.trim_end().len());
    out
}

fn decode_utf16(bytes: &[u8], conv: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| conv([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units)
}

fn decode_text(buf: Vec<u8>) -> Option<String> {
    if buf.starts_with(&[0xFF, 0xFE]) {
        return Some(decode_utf16(&buf[2..], u16::from_le_bytes));
    }
    if buf.starts_with(&[0xFE, 0xFF]) {
        return Some(decode_utf16(&buf[2..], u16::from_be_bytes));
    }
    if buf.iter().take(SNIFF_BYTES).any(|&b| b == 0) {
        return None;
    }
    if buf.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some(String::from_utf8_lossy(&buf[3..]).into_owned());
    }
    Some(match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

fn fence_for(content: &str) -> String {
    let (mut longest, mut run) = (0usize, 0usize);
    for b in content.bytes() {
        if b == b'`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    "`".repeat((longest + 1).max(3))
}

fn format_block(name: &str, content: &str) -> String {
    let lang = detect_language(name);
    let fence = fence_for(content);
    let mut s = String::with_capacity(content.len() + name.len() * 2 + fence.len() * 2 + 48);
    s.push('<');
    s.push_str(name);
    s.push_str(">\n\n");
    s.push_str(&fence);
    s.push_str(lang);
    s.push('\n');
    s.push_str(content);
    s.push('\n');
    s.push_str(&fence);
    s.push_str("\n\n</");
    s.push_str(name);
    s.push('>');
    s
}

fn read_block(s: &Snapshot, cancel: &AtomicBool) -> BlockResult {
    if cancel.load(Ordering::Relaxed) {
        return BlockResult::Cancelled;
    }
    let Ok(file) = File::open(&s.path) else {
        return BlockResult::Unreadable;
    };
    let mut buf = Vec::with_capacity(s.size.min(MAX_FILE_SIZE_BYTES) as usize + 1);
    if file.take(MAX_FILE_SIZE_BYTES + 1).read_to_end(&mut buf).is_err() {
        return BlockResult::Unreadable;
    }
    if buf.len() as u64 > MAX_FILE_SIZE_BYTES {
        return BlockResult::TooLarge;
    }
    let Some(text) = decode_text(buf) else {
        return BlockResult::Binary;
    };
    let name = s.key.rsplit('/').next().unwrap_or(&s.key);
    BlockResult::Block(format_block(name, text.trim_end()))
}

fn read_batch(inner: &Inner, batch: &[&Snapshot], cancel: &AtomicBool) -> Vec<BlockResult> {
    match inner.pool() {
        Some(pool) => pool.install(|| batch.par_iter().map(|s| read_block(s, cancel)).collect()),
        None => batch.iter().map(|s| read_block(s, cancel)).collect(),
    }
}

fn truncate_utf8(s: &mut String, max: usize) {
    if s.len() <= max {
        return;
    }
    let mut i = max;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    s.truncate(i);
}

pub fn build_output<F: FnMut(BuildProgress)>(
    inner: &Inner,
    snap: &[Snapshot],
    mode: Mode,
    cancel: &AtomicBool,
    mut progress: F,
) -> Result<Built, AppError> {
    let preview = matches!(mode, Mode::Preview);
    let limit = if preview { PREVIEW_BYTES } else { MAX_OUTPUT_BYTES };
    let (batch_bytes, batch_files) = if preview {
        (PREVIEW_BATCH_BYTES, PREVIEW_BATCH_FILES)
    } else {
        (READ_BATCH_BYTES, READ_BATCH_FILES)
    };

    let tree = render_tree(snap.iter().map(|s| s.key.as_str()));
    let mut out = String::with_capacity(tree.len() + 64);
    out.push_str("<folder_tree>\n");
    out.push_str(&tree);
    out.push_str("\n</folder_tree>\n\n");
    drop(tree);
    if !preview && out.len() > limit {
        return Err(AppError::TooLarge);
    }

    let mut stats = CopyResult::default();
    let mut eligible: Vec<&Snapshot> = Vec::with_capacity(snap.len());
    for s in snap {
        if s.size > MAX_FILE_SIZE_BYTES {
            stats.skipped_large += 1;
        } else {
            eligible.push(s);
        }
    }

    let total = eligible.len() as u64;
    let mut done = 0u64;
    let mut first = true;
    let mut truncated = false;
    let mut idx = 0usize;

    'outer: while idx < eligible.len() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let start = idx;
        let mut bytes = 0u64;
        while idx < eligible.len()
            && idx - start < batch_files
            && (bytes == 0 || bytes + eligible[idx].size <= batch_bytes)
        {
            bytes += eligible[idx].size;
            idx += 1;
        }
        let batch = &eligible[start..idx];
        let results = read_batch(inner, batch, cancel);

        for r in results {
            match r {
                BlockResult::Block(b) => {
                    let sep = if first { 0 } else { 2 };
                    if !preview && out.len() + sep + b.len() > limit {
                        return Err(AppError::TooLarge);
                    }
                    if !first {
                        out.push_str("\n\n");
                    }
                    first = false;
                    out.push_str(&b);
                    stats.included += 1;
                    if preview && out.len() >= limit {
                        truncated = true;
                        break 'outer;
                    }
                }
                BlockResult::Binary => stats.skipped_binary += 1,
                BlockResult::TooLarge => stats.skipped_large += 1,
                BlockResult::Unreadable => stats.unreadable += 1,
                BlockResult::Cancelled => return Err(AppError::Cancelled),
            }
        }
        done += batch.len() as u64;
        progress(BuildProgress { done, total });
    }

    if preview {
        if out.len() > limit {
            truncate_utf8(&mut out, limit);
            truncated = true;
        }
        if truncated {
            out.push_str("\n\n… [preview dipotong]");
        }
    }

    stats.bytes = out.len() as u64;
    Ok(Built { text: out, stats, truncated })
}