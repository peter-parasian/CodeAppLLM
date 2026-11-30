import { $ } from "./dom";

const toastEl = $("toast");
const toastText = $("toastText");

let toastTimer: number | undefined;

export function showToast(message: string, isError = false): void {
  toastText.textContent = message;
  toastEl.classList.toggle("error", isError);
  toastEl.classList.add("show");
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toastEl.classList.remove("show"), 2000);
}