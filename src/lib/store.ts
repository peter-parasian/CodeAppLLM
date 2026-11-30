import type { FileMeta, TreeNode } from "./types";

export const filesStore = new Map<string, FileMeta>();

export function buildHierarchy(): TreeNode {
  const root: TreeNode = { dirs: new Map(), files: [] };

  for (const [fullPath, meta] of filesStore.entries()) {
    const parts = fullPath.split("/");
    let current = root;

    for (let i = 0; i < parts.length - 1; i++) {
      const dirName = parts[i];
      let next = current.dirs.get(dirName);
      if (!next) {
        next = { dirs: new Map(), files: [] };
        current.dirs.set(dirName, next);
      }
      current = next;
    }

    current.files.push({
      name: parts[parts.length - 1],
      fullPath,
      size: meta.size,
    });
  }

  return root;
}