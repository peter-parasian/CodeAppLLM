export function $<T extends HTMLElement = HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) {
    throw new Error(`Elemen #${id} tidak ditemukan`);
  }
  return el as T;
}