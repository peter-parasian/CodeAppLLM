use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::error::AppError;

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Entry {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Default)]
pub struct Store {
    pub files: HashMap<String, Entry>,
}

pub struct Inner {
    store: Mutex<Store>,
    current: Mutex<Option<Arc<AtomicBool>>>,
    pool: Option<rayon::ThreadPool>,
}

#[derive(Clone)]
pub struct AppState(pub Arc<Inner>);

impl AppState {
    pub fn new() -> Self {
        let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        let threads = (cpus / 2).clamp(2, 4);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("merge-reader-{i}"))
            .build()
            .ok();
        Self(Arc::new(Inner {
            store: Mutex::new(Store::default()),
            current: Mutex::new(None),
            pool,
        }))
    }
}

pub struct OpGuard {
    inner: Arc<Inner>,
    pub cancel: Arc<AtomicBool>,
}

impl Drop for OpGuard {
    fn drop(&mut self) {
        *lock(&self.inner.current) = None;
    }
}

impl Inner {
    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    pub fn pool(&self) -> Option<&rayon::ThreadPool> {
        self.pool.as_ref()
    }

    pub fn begin_op(self: &Arc<Self>) -> Result<OpGuard, AppError> {
        let mut cur = lock(&self.current);
        if cur.is_some() {
            return Err(AppError::Busy);
        }
        let flag = Arc::new(AtomicBool::new(false));
        *cur = Some(flag.clone());
        Ok(OpGuard { inner: self.clone(), cancel: flag })
    }

    pub fn cancel_current(&self) {
        if let Some(flag) = lock(&self.current).as_ref() {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
}