use std::time::Duration;

pub const MAX_FILE_SIZE_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_FILES: usize = 100_000;

pub const SCAN_FLUSH_COUNT: usize = 1000;
pub const SCAN_FLUSH_INTERVAL: Duration = Duration::from_millis(150);

pub const READ_BATCH_BYTES: u64 = 24 * 1024 * 1024;
pub const READ_BATCH_FILES: usize = 128;

pub const PREVIEW_BYTES: usize = 256 * 1024;
pub const PREVIEW_BATCH_BYTES: u64 = 2 * 1024 * 1024;
pub const PREVIEW_BATCH_FILES: usize = 8;

pub const SNIFF_BYTES: usize = 8192;

pub const SKIP_DIRS: &[&str] = &[];