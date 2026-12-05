# Liquid Glass appearance

## Goal

Add an optional Apple-inspired material to Wisp without changing the notch layout, features, input handling, or animation timing. Keep the current default and existing themes unchanged.

## Approaches

- **Reuse the Win32 backdrop pipeline (chosen):** add a narrow refraction band and a soft edge highlight to the captured and blurred backdrop. This keeps the current window and presentation path, and limits the added per-frame work to the silhouette edge.
- **Blur and highlight only:** simpler and suitable as a fallback, but does not produce the visible lens effect.
- **GPU shader:** revisit if Windows measurements show the CPU path misses the frame budget. Do not migrate to egui for this feature; it does not supply backdrop refraction.

## Behavior

Add **Liquid Glass** under Settings → Appearance with a new persisted style value; keep existing style values and defaults stable. Respect the existing opacity and blur controls. The material fades in on expansion and follows the existing Classic Notch and Floating Island silhouettes; the closed notch remains black. While capture is unavailable or opacity is 100%, retain a readable tinted/solid fallback without refraction. The effect must not change hit testing, window geometry, or click-through pixels.

Reuse the current capture cadence and buffers. Draw the material below page content and reserve the existing silhouette pass for final clipping. Do not add a second capture path, a new dependency, or a per-frame allocation for the material.

## Verification

Test style persistence, blur handling, bounded sampling, and premultiplied alpha. On Windows, run the existing tests and smoke test, then visually compare both shapes over static and moving backgrounds. Compare frame timing against Frost at matched size, opacity and blur, and report any Windows-only checks that could not be run. Update README, behavior docs, and the local unreleased notes during implementation.
