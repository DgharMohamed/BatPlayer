/**
 * Time and speed formatting.
 *
 * Digits stay Latin (ASCII) in every locale, Arabic included: media players
 * conventionally keep the time readout in Latin numerals, the label sits
 * beside a Latin-numeral volume percentage and a Latin "1.5×" speed
 * elsewhere on the same bar, and avoiding `Intl.NumberFormat` here keeps the
 * label, the OSD and the seek tooltip on one code path with no per-render
 * formatter allocation.
 */

/** Format seconds as m:ss, or h:mm:ss for media an hour or longer. */
export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) {
    return "0:00";
  }
  const total = Math.floor(seconds);
  const s = total % 60;
  const m = Math.floor(total / 60) % 60;
  const h = Math.floor(total / 3600);
  const mm = h > 0 ? String(m).padStart(2, "0") : String(m);
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

/** Format a playback speed factor for the OSD and the speed chip ("1.5×"). */
export function formatSpeed(speed: number): string {
  return `${Number(speed.toFixed(2))}×`;
}
