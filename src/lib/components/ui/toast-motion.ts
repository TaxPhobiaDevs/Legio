import { cubicIn, cubicOut, quintOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";
import { reducedMotion } from "../../utils/motion";

type Transition = (node: Element) => TransitionConfig;

const enterDuration = 420;
// Stays below popoverDuration, after which an empty notice leaves the top layer.
const leaveDuration = 160;
// Quick at the start, so a neighbour clears the space before the new toast is readable.
const glideDuration = 260;
// Long enough for every toast to reach its place after the stack changes.
export const stackDuration = enterDuration + 50;
// The icon starts once the toast is nearly in place, so the eye catches it.
const iconDelay = 120;

const lasting = (duration: number): number => (reducedMotion ? 0 : duration);

// Passes its target once by a few percent, then settles.
const spring = (t: number): number => (t === 1 ? 1 : 1 - Math.exp(-7 * t) * Math.cos(8 * t));

export const enterToast: Transition = () => ({
  duration: lasting(enterDuration),
  easing: spring,
  css: (t, u) => `opacity: ${Math.min(1, t * 1.5)}; transform: translateY(${u * 20}px) scale(${1 - u * 0.15})`,
});

export const leaveToast: Transition = () => ({
  duration: lasting(leaveDuration),
  easing: cubicIn,
  css: (t, u) => `opacity: ${t}; transform: scale(${1 - u * 0.1})`,
});

// Neighbours keep their size: only the edge they are stacked on moves.
export function glideToast(_node: Element, { from, to }: { from: DOMRect; to: DOMRect }): TransitionConfig {
  const distance = from.bottom - to.bottom;
  return {
    duration: lasting(glideDuration),
    easing: quintOut,
    css: (_t, u) => `transform: translateY(${u * distance}px)`,
  };
}

export const popIcon: Transition = () => ({
  delay: lasting(iconDelay),
  duration: lasting(enterDuration),
  easing: spring,
  css: (t, u) => `opacity: ${Math.min(1, t * 2)}; transform: scale(${1 - u * 0.6})`,
});

// Draws a path with pathLength="1".
export function drawIcon(_node: Element, { step }: { step: number }): TransitionConfig {
  return {
    delay: lasting(iconDelay + 130 + step * 140),
    duration: lasting(200),
    easing: cubicOut,
    css: (t, u) => `opacity: ${Math.min(1, t * 5)}; stroke-dasharray: 1; stroke-dashoffset: ${u}`,
  };
}
