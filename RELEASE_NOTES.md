# Mystify 0.10.0

## What's new

- **High-Hz Liquid Glass rendering & video fixes (Issue #176):**
  - Quality-aware Liquid Glass capture and reach reduction at **Reduced** and **Low** graphics settings (skips unused shadow shading and reduces offscreen capture overhead).
  - Multi-monitor refresh-rate detection falls back cleanly to the primary monitor or highest available monitor refresh rate.
  - Clean NV12 video frame stride (`IMF2DBuffer::GetScanline0AndPitch`) and dynamic canvas dimension handling with leak-free texture reset.
- **Smaller binary, lower RAM/VRAM & Storage UI:**
  - OS-specific `wgpu` backends (`dx12` on Windows, `metal` on macOS, `vulkan` on Linux) and unified `reqwest` on `rustls-tls-native-roots` (removed `native-tls` and blocking HTTP).
  - Build-time gzip compression for embedded locales (13 languages) and bundled fonts (`~1.85 MB` smaller release binary than `0.9.12`).
  - On-demand system font loading, tighter cover art/page/track caches, and lazy-loaded listening history that automatically unloads after idle periods.
  - Added a **Storage & Cache** breakdown (Audio, Covers, Pages with individual **Clear** buttons, plus read-only Downloads and History sizes) and a **Cover cache limit** picker under **Settings → System**.
- **Settings redesign & optional Discord Rich Presence (Issue #177):**
  - Wrapped verbose Settings sections into collapsible subsections that auto-expand when searching.
  - Added an optional pure-Rust **Discord Rich Presence** toggle under **Settings → General** (off by default, clears on pause/close, no local file paths leaked).
  - Added the **Square** cover shape option.
- **Spicetify-class Extension & Theme Platform:**
  - Added `Mystify.player` (`setCoverVideo`, `setCoverImage`, `clearCoverOverride`, `setStatusBadge`), `Mystify.lyrics.registerProvider`, and native `Mystify.pages` Custom Pages (`register`, `update`, `open`).
  - Added Extension & Theme URL installer, `@updateURL` update checks, Browse Community link, hot-reload polling, Slider/Color extension setting controls, and an Extension **Console & Inspector** with color-coded logs, hook summary, Reload, and Clear log.
  - Added Theme Studio `@scheme` color scheme switcher, declarative `@setting` controls (`slider`, `toggle`, `color`), WCAG contrast ratio indicator, and official TypeScript definitions (`docs/mystify.d.ts`).
  - Updated all 13 bundled translations to 1,547 keys.

## Downloads

| File | Use it to |
| --- | --- |
| `Mystify-0.10.0-Setup.exe` | Install Mystify on Windows 10 or 11 |
| `Mystify-0.10.0-Portable.exe` | Run Mystify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of each download |

The Windows builds are unsigned. Compare the SHA-256 hash of your download with its entry in `SHA256SUMS.txt` before running it.
