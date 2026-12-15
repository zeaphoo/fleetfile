import { forwardRef } from "react";

/**
 * ◐ — half-filled circle: the "automatic / follow system" appearance glyph
 * (macOS uses the same shape for Appearance → Auto).
 *
 * lucide's `contrast` only *strokes* the half-disc, so it reads like the letter
 * "D" inside a ring at 16px. lucide has no filled variant, and Phosphor's solid
 * version (`CircleHalf` with `weight="fill"`) would mean adding a whole second
 * icon set for one glyph — this local copy keeps lucide's grid (24px, 2px
 * stroke, round caps) so it sits next to `Sun` / `Moon` cleanly.
 */
export const HalfCircleIcon = forwardRef(function HalfCircleIcon(
  { className, ...props },
  ref,
) {
  return (
    <svg
      ref={ref}
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      width="24"
      height="24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
      {...props}
    >
      <circle cx="12" cy="12" r="10" />
      <path d="M12 2a10 10 0 0 1 0 20z" fill="currentColor" stroke="none" />
    </svg>
  );
});
