use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

use crate::error::AppError;
use crate::output::{self, BuildProgress, CopyResult, Mode};
use crate::scan::{self, ScanBatch, ScanSummary};
use crate::state::AppState;

async fn run_blocking<T, F>(f: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    match tauri::async_runtime::spawn_blocking(f).await {
        Ok(r) => r,
        Err(e) => Err(AppError::Internal(e.to_string())), // panic di worker -> error biasa
    }
}

async fn pick_files(window: &WebviewWindow) -> Option<Vec<PathBuf>> {
    let (tx, rx) = oneshot::channel();
    window
        .dialog()
        .file()
        .set_title("Pilih file")
        .set_parent(window)
        .pick_files(move |p| {
            let _ = tx.send(p);
        });
    let picked = rx.await.ok()??;
    let paths: Vec<PathBuf> = picked.into_iter().filter_map(|p| p.into_path().ok()).collect();
    if paths.is_empty() { None } else { Some(paths) }
}

async fn pick_folder(window: &WebviewWindow) -> Option<PathBuf> {
    let (tx, rx) = oneshot::channel();
    window
        .dialog()
        .file()
        .set_title("Pilih folder proyek")
        .set_parent(window)
        .pick_folder(move |p| {
            let _ = tx.send(p);
        });
    rx.await.ok()??.into_path().ok()
}

#[tauri::command]
pub async fn add_files(
    window: WebviewWindow,
    state: State<'_, AppState>,
    on_event: Channel<ScanBatch>,
) -> Result<ScanSummary, AppError> {
    let guard = state.0.begin_op()?;
    let Some(paths) = pick_files(&window).await else {
        return Ok(ScanSummary::dialog_cancelled());
    };
    let inner = state.0.clone();
    run_blocking(move || Ok(scan::scan_files(&inner, &guard.cancel, paths, &on_event))).await
}

#[tauri::command]
pub async fn add_folder(
    window: WebviewWindow,
    state: State<'_, AppState>,
    on_event: Channel<ScanBatch>,
) -> Result<ScanSummary, AppError> {
    let guard = state.0.begin_op()?;
    let Some(root) = pick_folder(&window).await else {
        return Ok(ScanSummary::dialog_cancelled());
    };
    let inner = state.0.clone();
    run_blocking(move || Ok(scan::scan_folder(&inner, &guard.cancel, &root, &on_event))).await
}

#[tauri::command]
pub async fn remove_path(
    state: State<'_, AppState>,
    path: String,
    is_dir: bool,
) -> Result<(), AppError> {
    let mut store = state.0.store();
    if is_dir {
        let prefix = format!("{path}/");
        store.files.retain(|k, _| !k.starts_with(&prefix));
    } else {
        store.files.remove(&path);
    }
    Ok(())
}

#[tauri::command]
pub async fn clear_all(state: State<'_, AppState>) -> Result<(), AppError> {
    state.0.cancel_current();
    state.0.store().files = HashMap::new(); 
    Ok(())
}

#[tauri::command]
pub async fn cancel_operation(state: State<'_, AppState>) -> Result<(), AppError> {
    state.0.cancel_current();
    Ok(())
}

#[tauri::command]
pub async fn copy_combined(
    app: AppHandle,
    state: State<'_, AppState>,
    on_progress: Channel<BuildProgress>,
) -> Result<CopyResult, AppError> {
    let guard = state.0.begin_op()?;
    let inner = state.0.clone();
    run_blocking(move || {
        let snap = output::snapshot(&inner);
        if snap.is_empty() {
            return Err(AppError::Empty);
        }
        let built = output::build_output(&inner, &snap, Mode::Full, &guard.cancel, |p| {
            let _ = on_progress.send(p);
        })?;
        drop(snap);
        if guard.cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        let stats = built.stats;
        app.clipboard()
            .write_text(built.text)
            .map_err(|e| AppError::Clipboard(e.to_string()))?;
        inner.store().files = HashMap::new();
        Ok(stats)
    })
    .await
}

#[derive(Serialize)]
pub struct PreviewResult {
    pub text: String,
    pub truncated: bool,
}

#[tauri::command]
pub async fn preview_combined(state: State<'_, AppState>) -> Result<PreviewResult, AppError> {
    let guard = state.0.begin_op()?;
    let inner = state.0.clone();
    run_blocking(move || {
        let snap = output::snapshot(&inner);
        if snap.is_empty() {
            return Err(AppError::Empty);
        }
        let built = output::build_output(&inner, &snap, Mode::Preview, &guard.cancel, |_| {})?;
        Ok(PreviewResult { text: built.text, truncated: built.truncated })
    })
    .await
}