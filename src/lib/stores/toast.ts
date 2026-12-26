import { get, writable } from "svelte/store";
import { notifications, recordNotification, retryNotification, updateNotification, type NotificationTone } from "./notifications";

export type ToastTone = NotificationTone;
export interface Toast { id: number; entryId: number; message: string; tone: ToastTone; detail?: string; onRetry?: () => void; retryLabel?: string; running?: boolean }
export const toast = writable<Toast[]>([]);

let nextId = 0;
const toastDuration = 5000;
interface Countdown { remaining: number; startedAt: number; timer?: ReturnType<typeof setTimeout> }
const countdowns = new Map<number, Countdown>();
let paused = false;

function runCountdown(id: number, countdown: Countdown): void {
  countdown.startedAt = performance.now();
  countdown.timer = setTimeout(() => dismissToast(id), countdown.remaining);
}

function restartCountdown(id: number): void {
  clearTimeout(countdowns.get(id)?.timer);
  const countdown: Countdown = { remaining: toastDuration, startedAt: 0 };
  countdowns.set(id, countdown);
  if (!paused) runCountdown(id, countdown);
}

// Holds every countdown, also of toasts shown meanwhile, until resumeToasts.
export function pauseToasts(): void {
  if (paused) return;
  paused = true;
  for (const countdown of countdowns.values()) {
    clearTimeout(countdown.timer);
    countdown.remaining = Math.max(0, countdown.remaining - (performance.now() - countdown.startedAt));
  }
}

export function resumeToasts(): void {
  if (!paused) return;
  paused = false;
  for (const [id, countdown] of countdowns) runCountdown(id, countdown);
}

export function dismissToast(id: number): void {
  clearTimeout(countdowns.get(id)?.timer);
  countdowns.delete(id);
  toast.update((notices) => notices.filter((notice) => notice.id !== id));
}

export function dismissToastEntry(entryId: number): void {
  for (const notice of get(toast)) if (notice.entryId === entryId) dismissToast(notice.id);
}

export function updateToast(entryId: number, message: string, detail: string): void {
  updateNotification(entryId, message, detail);
  toast.update((notices) => notices.map((notice) => notice.entryId === entryId ? { ...notice, message, detail } : notice));
  for (const notice of get(toast)) if (notice.entryId === entryId && !notice.running) restartCountdown(notice.id);
}

// Turns a recorded notification into another one, showing it again if its toast is gone.
export function replaceToast(entryId: number, message: string, tone: ToastTone, detail: string): number {
  if (!get(notifications).some((entry) => entry.id === entryId)) return showToast(message, tone, { detail });
  updateNotification(entryId, message, detail, tone);
  const shown = get(toast).find((notice) => notice.entryId === entryId);
  const id = shown?.id ?? ++nextId;
  const next: Toast = { id, entryId, message, tone, detail };
  toast.update((notices) => shown === undefined ? [...notices, next] : notices.map((notice) => notice.id === id ? next : notice));
  restartCountdown(id);
  return entryId;
}

// Every shown toast is also kept in the notification history, with its technical detail.
// A running toast describes work in progress and stays until its owner dismisses it.
export function showToast(message: string, tone: ToastTone = "info", action?: { onRetry?: () => void; retryLabel?: string; running?: boolean; detail?: string }): number {
  if (action?.onRetry === undefined) {
    const history = get(notifications);
    const existing = get(toast).find((notice) => notice.onRetry === undefined && notice.message === message
      && notice.tone === tone && notice.detail === action?.detail && history.some((entry) => entry.id === notice.entryId));
    if (existing !== undefined) return existing.entryId;
  }
  const id = ++nextId;
  const retry = action?.onRetry;
  const entryId = recordNotification(message, tone, retry === undefined ? undefined : { run: () => { dismissToast(id); retry(); }, label: action?.retryLabel }, Date.now(), action?.detail);
  const onRetry = retry === undefined ? undefined : () => void retryNotification(entryId);
  toast.update((notices) => [...notices, { id, entryId, message, tone, detail: action?.detail, onRetry, retryLabel: action?.retryLabel, running: action?.running }]);
  if (!action?.running) restartCountdown(id);
  return entryId;
}
