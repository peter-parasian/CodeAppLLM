export interface FileMeta {
  size: number;
}

export interface TreeFile {
  name: string;
  fullPath: string;
  size: number;
}

export interface TreeNode {
  dirs: Map<string, TreeNode>;
  files: TreeFile[];
}

export interface ScanBatch {
  entries: { path: string; size: number }[];
  scanned: number;
}

export interface ScanSummary {
  added: number;
  errors: number;
  limitReached: boolean;
  cancelled: boolean;
  dialogCancelled: boolean;
  maxFiles: number;
}

export interface BuildProgress {
  done: number;
  total: number;
}

export interface CopyResult {
  included: number;
  skippedLarge: number;
  skippedBinary: number;
  unreadable: number;
  bytes: number;
}

export interface PreviewResult {
  text: string;
  truncated: boolean;
}

export interface BackendError {
  code: string;
  message: string;
}