import { $ } from "./dom";
import { formatSize } from "./format";
import { removePath } from "./api";
import { buildHierarchy, filesStore } from "./store";
import { showToast } from "./toast";
import type { TreeFile, TreeNode } from "./types";

const treeContainer = $("treeContainer");
const itemCount = $("itemCount");

const FILES_PAGE_SIZE = 200;

const expandedDirs = new Set<string>();
const collapsedRoots = new Set<string>();

const FOLDER_ICON = `
  <svg width="16" height="16" viewBox="0 0 24 24" fill="#f59e0b" stroke="#d97706" stroke-width="1.5">
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path>
  </svg>`;

const FILE_ICON = `
  <svg class="file-icon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"></path>
    <polyline points="14 2 14 8 20 8"></polyline>
  </svg>`;

const EMPTY_STATE = `
  <div class="empty-state">
    Belum ada file yang dipilih.<br />
    Klik tombol <strong>File</strong> atau <strong>Folder</strong> di atas untuk memulai.
  </div>`;

function createRow(iconHtml: string): HTMLDivElement {
  const row = document.createElement("div");
  row.className = "tree-item";
  row.insertAdjacentHTML("beforeend", iconHtml);
  return row;
}

function createSpan(className: string, text: string): HTMLSpanElement {
  const span = document.createElement("span");
  span.className = className;
  span.textContent = text;
  return span;
}

function createDeleteButton(title: string, onClick: () => void): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "btn-delete-item";
  btn.title = title;
  btn.innerHTML = "&times;";
  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick();
  });
  return btn;
}

function countNodeFiles(node: TreeNode, cache: WeakMap<TreeNode, number>): number {
  const cached = cache.get(node);
  if (cached !== undefined) return cached;

  let total = node.files.length;
  for (const child of node.dirs.values()) {
    total += countNodeFiles(child, cache);
  }
  cache.set(node, total);
  return total;
}

function isDirExpanded(dirPath: string, depth: number): boolean {
  return depth === 0 ? !collapsedRoots.has(dirPath) : expandedDirs.has(dirPath);
}

function setDirExpanded(dirPath: string, depth: number, open: boolean): void {
  if (depth === 0) {
    if (open) collapsedRoots.delete(dirPath);
    else collapsedRoots.add(dirPath);
  } else {
    if (open) expandedDirs.add(dirPath);
    else expandedDirs.delete(dirPath);
  }
}

function createFileLi(item: TreeFile): HTMLLIElement {
  const li = document.createElement("li");

  const row = createRow(FILE_ICON);
  row.appendChild(createSpan("item-name", item.name));
  row.appendChild(createSpan("file-size", formatSize(item.size)));
  row.appendChild(
    createDeleteButton("Hapus file", () => {
      filesStore.delete(item.fullPath);
      void removePath(item.fullPath, false);
      renderFileTree();
      showToast("File dihapus");
    }),
  );

  li.appendChild(row);
  return li;
}

function createTreeList(
  node: TreeNode,
  parentPath: string,
  depth: number,
  countCache: WeakMap<TreeNode, number>,
): HTMLUListElement {
  const ul = document.createElement("ul");
  ul.className = parentPath === "" ? "file-tree" : "";

  const sortedDirs = Array.from(node.dirs.keys()).sort((a, b) => a.localeCompare(b));
  const sortedFiles = [...node.files].sort((a, b) => a.name.localeCompare(b.name));

  for (const dirName of sortedDirs) {
    const dirPath = parentPath ? `${parentPath}/${dirName}` : dirName;
    const childNode = node.dirs.get(dirName)!;
    const fileCount = countNodeFiles(childNode, countCache);
    const li = document.createElement("li");

    let expanded = isDirExpanded(dirPath, depth);
    let childUl: HTMLUListElement | null = null;

    const row = document.createElement("div");
    row.className = "tree-item is-folder";

    const arrow = createSpan("folder-arrow", expanded ? "▾" : "▸");
    row.appendChild(arrow);
    row.insertAdjacentHTML("beforeend", FOLDER_ICON);
    row.appendChild(createSpan("item-name folder-name", dirName));
    row.appendChild(createSpan("file-size", `${fileCount.toLocaleString("id-ID")} file`));
    row.appendChild(
      createDeleteButton("Hapus folder", () => {
        const prefix = `${dirPath}/`;
        for (const key of Array.from(filesStore.keys())) {
          if (key.startsWith(prefix)) {
            filesStore.delete(key);
          }
        }
        expandedDirs.delete(dirPath);
        collapsedRoots.delete(dirPath);
        for (const p of Array.from(expandedDirs)) {
          if (p.startsWith(prefix)) expandedDirs.delete(p);
        }
        void removePath(dirPath, true);
        renderFileTree();
        showToast("Folder dihapus");
      }),
    );

    row.addEventListener("click", () => {
      expanded = !expanded;
      setDirExpanded(dirPath, depth, expanded);
      arrow.textContent = expanded ? "▾" : "▸";

      if (expanded) {
        if (!childUl) {
          childUl = createTreeList(childNode, dirPath, depth + 1, countCache);
          li.appendChild(childUl);
        }
        childUl.hidden = false;
      } else if (childUl) {
        childUl.hidden = true;
      }
    });

    li.appendChild(row);

    if (expanded) {
      childUl = createTreeList(childNode, dirPath, depth + 1, countCache);
      li.appendChild(childUl);
    }

    ul.appendChild(li);
  }

  let rendered = 0;
  const appendNextPage = (loadMoreLi?: HTMLLIElement) => {
    const nextEnd = Math.min(rendered + FILES_PAGE_SIZE, sortedFiles.length);
    const frag = document.createDocumentFragment();
    for (let i = rendered; i < nextEnd; i++) {
      frag.appendChild(createFileLi(sortedFiles[i]));
    }
    rendered = nextEnd;

    if (loadMoreLi) {
      ul.insertBefore(frag, loadMoreLi);
      const remaining = sortedFiles.length - rendered;
      if (remaining <= 0) {
        loadMoreLi.remove();
      } else {
        const btn = loadMoreLi.querySelector("button");
        if (btn) btn.textContent = `Tampilkan lebih banyak (${remaining.toLocaleString("id-ID")} lagi)`;
      }
    } else {
      ul.appendChild(frag);
    }
  };

  appendNextPage();

  if (rendered < sortedFiles.length) {
    const loadMoreLi = document.createElement("li");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn-load-more";
    btn.textContent = `Tampilkan lebih banyak (${(sortedFiles.length - rendered).toLocaleString("id-ID")} lagi)`;
    btn.addEventListener("click", () => appendNextPage(loadMoreLi));
    loadMoreLi.appendChild(btn);
    ul.appendChild(loadMoreLi);
  }

  return ul;
}

export function renderFileTree(): void {
  itemCount.textContent = `${filesStore.size.toLocaleString("id-ID")} file`;

  if (filesStore.size === 0) {
    expandedDirs.clear();
    collapsedRoots.clear();
    treeContainer.innerHTML = EMPTY_STATE;
    return;
  }

  const root = buildHierarchy();
  const countCache = new WeakMap<TreeNode, number>();
  treeContainer.innerHTML = "";
  treeContainer.appendChild(createTreeList(root, "", 0, countCache));
}