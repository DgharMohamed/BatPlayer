/**
 * Motion helpers powered by `motion` (Motion One).
 *
 * Provides crisp spring/expo animations via Svelte actions and imperative
 * helpers, automatically respecting `prefers-reduced-motion: reduce`.
 */
import { animate } from "motion";
import type { Action } from "svelte/action";

const REDUCED_QUERY = "(prefers-reduced-motion: reduce)";

export function prefersReducedMotion(): boolean {
  return window.matchMedia(REDUCED_QUERY).matches;
}

export interface SpringEnterOptions {
  /** Initial Y offset in px (default: 10). */
  y?: number;
  /** Initial X offset in px (default: 0). */
  x?: number;
  /** Initial scale (default: 0.96). */
  scale?: number;
  /** Delay before starting in seconds (default: 0). */
  delay?: number;
  /** Duration in seconds when using cubic ease (default: 0.24). */
  duration?: number;
}

/**
 * Svelte action: animates an element's entrance with `motion`'s spring/bezier
 * physics when mounted. Under reduced motion it performs a quick opacity fade.
 */
export const motionEnter: Action<HTMLElement, SpringEnterOptions | undefined> = (
  node,
  options = {},
) => {
  const { y = 10, x = 0, scale = 0.96, delay = 0, duration = 0.24 } = options;

  const controls = prefersReducedMotion()
    ? animate(node, { opacity: [0, 1] }, { duration: 0.14, delay })
    : animate(
        node,
        {
          opacity: [0, 1],
          transform: [
            `translate3d(${x}px, ${y}px, 0) scale(${scale})`,
            "translate3d(0px, 0px, 0) scale(1)",
          ],
        },
        {
          duration,
          delay,
          ease: [0.16, 1, 0.3, 1],
        },
      );

  return {
    destroy() {
      controls.stop();
    },
  };
};

/**
 * Svelte action: gives interactive pop/press feedback using a subtle spring
 * scale without shifting surrounding layout geometry.
 */
export const motionPop: Action<HTMLElement, { scale?: number } | undefined> = (
  node,
  options = {},
) => {
  if (prefersReducedMotion()) {
    return {};
  }
  const activeScale = options.scale ?? 0.92;
  const onDown = (): void => {
    animate(node, { scale: activeScale }, { duration: 0.08, ease: "easeOut" });
  };
  const onUp = (): void => {
    animate(node, { scale: 1 }, { type: "spring", stiffness: 520, damping: 24 });
  };
  node.addEventListener("pointerdown", onDown);
  node.addEventListener("pointerup", onUp);
  node.addEventListener("pointerleave", onUp);
  node.addEventListener("pointercancel", onUp);

  return {
    destroy() {
      node.removeEventListener("pointerdown", onDown);
      node.removeEventListener("pointerup", onUp);
      node.removeEventListener("pointerleave", onUp);
      node.removeEventListener("pointercancel", onUp);
    },
  };
};

/**
 * Triggers a quick icon/badge bounce when its displayed state changes
 * (e.g., play ↔ pause, mute ↔ unmute, speed chip updates).
 */
export function pulseElement(node: HTMLElement | null | undefined, fromScale = 0.84): void {
  if (!node || prefersReducedMotion()) return;
  animate(
    node,
    { scale: [fromScale, 1] },
    { type: "spring", stiffness: 560, damping: 22 },
  );
}
