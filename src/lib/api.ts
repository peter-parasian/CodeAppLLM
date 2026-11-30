import { Channel, invoke } from "@tauri-apps/api/core";
import type {
  BackendError,
  BuildProgress,
  CopyResult,
  PreviewResult,
  ScanBatch,
  ScanSummary,
} from "./types";

function scan(cmd: "add_files" | "add_folder", onBatch: (b: ScanBatch) => void) {
  const channel = new Channel<ScanBatch>();
  channel.onmessage = onBatch;
  return invoke<ScanSummary>(cmd, { onEvent: channel });
}

export const addFiles = (onBatch: (b: ScanBatch) => void) => scan("add_files", onBatch);
export const addFolder = (onBatch: (b: ScanBatch) => void) => scan("add_folder", onBatch);

export function removePath(path: string, isDir: boolean): Promise<void> {
  return invoke<void>("remove_path", { path, isDir }).catch(() => undefined);
}

export function clearAll(): Promise<void> {
  return invoke<void>("clear_all").catch(() => undefined);
}

export function cancelOperation(): Promise<void> {
  return invoke<void>("cancel_operation").catch(() => undefined);
}

export function copyCombined(onProgress?: (p: BuildProgress) => void): Promise<CopyResult> {
  const channel = new Channel<BuildProgress>();
  if (onProgress) channel.onmessage = onProgress;
  return invoke<CopyResult>("copy_combined", { onProgress: channel });
}

export function previewCombined(): Promise<PreviewResult> {
  return invoke<PreviewResult>("preview_combined");
}

export function parseError(e: unknown): BackendError {
  if (typeof e === "object" && e !== null && "code" in e && "message" in e) {
    return e as BackendError;
  }
  return { code: "unknown", message: typeof e === "string" ? e : "" };
}