import { $ } from "./lib/dom";
import { addFiles, addFolder, clearAll, copyCombined, parseError } from "./lib/api";
import { renderFileTree } from "./lib/render";
import { filesStore } from "./lib/store";
import { showToast } from "./lib/toast";
import type { ScanBatch, ScanSummary } from "./lib/types";

const itemCount = $("itemCount");

let busy = false;
let epoch = 0;
let cancelBatchWait: (() => void) | null = null;

function scanMessage(kind: "file" | "folder", s: ScanSummary): string {
  let msg =
    kind === "file" ? `${s.added} file ditambahkan` : `Folder ditambahkan (${s.added} file)`;
  if (s.limitReached) msg += ` — batas ${s.maxFiles} file tercapai`;
  else if (s.errors > 0) msg += `, ${s.errors} dilewati`;
  return msg;
}

async function runScan(kind: "file" | "folder"): Promise<void> {
  if (busy) {
    showToast("Masih memproses, tunggu sebentar", true);
    return;
  }
  busy = true;
  const myEpoch = epoch;

  let received = 0;
  let expected: number | null = null;
  let scanFinished = false;
  let resolveWait: (() => void) | null = null;

  const tryFinishWait = () => {
    if (expected !== null && received >= expected && resolveWait) {
      resolveWait();
    }
  };

  const ingest = (batch: ScanBatch) => {
    if (myEpoch !== epoch) return;
    for (const e of batch.entries) filesStore.set(e.path, { size: e.size });
    received = batch.scanned;
    itemCount.textContent = `${filesStore.size.toLocaleString("id-ID")} file`;

    if (scanFinished) {
      renderFileTree();
    } else if (expected === null) {
      showToast(`Memindai… ${batch.scanned.toLocaleString("id-ID")} file`);
    }
    tryFinishWait();
  };

  try {
    const summary = await (kind === "file" ? addFiles(ingest) : addFolder(ingest));
    if (summary.dialogCancelled || myEpoch !== epoch) return;

    if (!summary.cancelled && received < summary.added) {
      expected = summary.added;
      await new Promise<void>((resolve) => {
        const done = () => {
          window.clearTimeout(timer);
          resolveWait = null;
          cancelBatchWait = null;
          resolve();
        };
        const timer = window.setTimeout(done, 2000);
        resolveWait = done;
        cancelBatchWait = done;
        tryFinishWait();
      });
    }

    if (myEpoch !== epoch) return;
    scanFinished = true;
    renderFileTree();
    showToast(scanMessage(kind, summary), summary.limitReached);
  } catch (e) {
    if (myEpoch === epoch) {
      scanFinished = true;
      renderFileTree();
    }
    showToast(parseError(e).message || "Gagal membaca file", true);
  } finally {
    cancelBatchWait = null;
    busy = false;
  }
}

$("btnUploadFile").addEventListener("click", () => void runScan("file"));
$("btnUploadFolder").addEventListener("click", () => void runScan("folder"));

$("btnClear").addEventListener("click", () => {
  epoch++;
  cancelBatchWait?.();
  filesStore.clear();
  renderFileTree();
  showToast("Storage dibersihkan");
  void clearAll();
});

async function handleCopyAndReset(): Promise<void> {
  if (busy) {
    showToast("Masih memproses, tunggu sebentar", true);
    return;
  }
  if (filesStore.size === 0) {
    showToast("Tidak ada file untuk disalin", true);
    return;
  }

  busy = true;
  let copyDone = false;
  try {
    showToast("Menyiapkan hasil…");
    await copyCombined((p) => {
      if (!copyDone) showToast(`Membaca file… ${p.done}/${p.total}`);
    });

    copyDone = true;
    filesStore.clear();
    renderFileTree();
    showToast("Tersalin & File dibersihkan");
  } catch (e) {
    copyDone = true;
    const err = parseError(e);
    if (err.code === "cancelled") return;
    showToast(err.message || "Gagal menyalin ke clipboard", true);
  } finally {
    busy = false;
  }
}

$("btnCopy").addEventListener("click", () => void handleCopyAndReset());

document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.key.toLowerCase() === "q") {
    e.preventDefault();
    void handleCopyAndReset();
  }
});

renderFileTree();