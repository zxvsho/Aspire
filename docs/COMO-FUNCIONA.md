# How Aspire Shell Works

This project version is **Aspire Shell 1.0.0**. The number identifies the local code; it does not mean the first GitHub release has been published.

## Does It Use Quickshell?

No. Aspire Shell does not use Quickshell, Qt Quick, QML, or a web engine to build its panels. It is a native Rust application that draws its own Wayland surfaces. The widget code lives in this repository; it is not a collection of Quickshell widgets.

## What Draws the Widgets

The main event loop connects to the Wayland compositor and processes its events in `shell/src/app.rs`. It uses `zwlr_layer_shell_v1` to place bars, panels, menus, and other surfaces on the desktop; this Wayland protocol also specifies their anchors and input regions.

Rendering is split between two parts:

- `shell/src/`: decides what to show (for example, the bar, settings, menus, or widgets) and manages each control's state and actions.
- `shell/px/`: provides the pixel canvas, fonts, icons, colors, and reusable drawing primitives.

On each update, `shell/src/render.rs` prepares a shared `ARGB8888` buffer (`wl_shm`), drawing functions write pixels into it, and Aspire submits it to Wayland. The compositor displays and composites that surface with the windows. The buttons are therefore not Qt controls: they are drawings and input regions defined and handled by Aspire.

## Why It Can Use Few Resources

- The production executable is native code compiled with optimization and LTO, with debug symbols stripped; it does not need to start a browser or a JavaScript/QML runtime.
- Its interface is immediate and custom: only surfaces that changed need to be redrawn, rather than every bar and panel whenever any data changes.
- `render.rs` compares each frame with the previous one. If the pixels, size, input region, and blur have not changed, it does not submit the frame again.
- It reuses buffers and caches where useful, and releases large working buffers instead of retaining them indefinitely.
- It also limits glibc allocation arenas and directs large allocations to `mmap` to reduce memory use.

Panel contents are rasterized by the CPU into `wl_shm`; this does not mean the entire session is software-only, since the compositor still presents and composites the surfaces. Nor is memory use fixed: large images, wallpapers, display resolution, monitor count, animations, and blur can increase memory or CPU usage.

## MangoWM, Windows, and Shortcuts

MangoWM is the only integrated compositor. Aspire queries its `mmsg` IPC and maps monitors, tags, and windows to the model used by the bar, dock, and launcher. The shared drawing library is called `aspire-px` and is also used by the integrated modules.

The layout and floating state belong to each MangoWM tag. Settings → Windows changes gaps, borders, focus, touchpad options, and application rules through `~/.config/mango/aspire-shell.toml` and `aspire-rule.toml` without overwriting the tag layout. Settings → Keys lets you record shortcuts for Aspire actions, detect conflicts, and restore defaults; it writes only the relevant actions in `bind.toml` and saves a backup first.

When the bar moves to another edge, Aspire recreates its Wayland surface so Mango can release the zone reserved at the previous edge. When replacing a panel or launcher, it first removes the old surfaces to prevent the wallpaper or previous content from appearing while opening on another monitor. After unlocking, Aspire reconciles the outputs again and recreates wallpaper, bar, and widget surfaces that the compositor may have lost.

`barWidthPc` uses the same percentage of each monitor's width (or height for a vertical bar), so a lower-resolution monitor does not turn a partial-width bar into a full-screen one. The task and music modules, and their separators, take up space only when they have visible content.

## Colors, Lite Mode, and Animations

The Aspire palette generates ANSI colors for Kitty and Foot, GTK 3/4 themes, and MangoWM focus colors. Mango fragments are written at the root and under `[global]`, and Aspire asks Mango to reload them. htop and Yazi are not given shell-specific themes; they use the terminal's own ANSI colors. `aspire-fastfetch` runs the user's Fastfetch config and supplies `sea.gif` as a CLI logo override without rewriting that config.

Aspire Shell surfaces use their own entrance animation, independent of MangoWM's regular window animations. Lite mode (`lite`) disables blur and animations to save resources, so the new transition is not shown when `lite=true`. Turn lite mode off in Settings → Appearance to try it.

Music cover thumbnails are center-cropped to a square and downscaled with the Lanczos filter to `96×96`. This avoids low-resolution intermediate pixelation without slowing the main event loop, because the work runs in the background.

## Greeter

`shell/src/login.rs` syncs shell settings to `look.json` and `wall.png` for `aspire-greet`, whose source is in `modules/aspire-greet/`. `shell/assets/aspire-logo.lua` is used by the CLI/Fastfetch header, not by the greeter. The shared lock/login code does not draw the old kanji or animate that logo.

## What VRR Means

`VRR` means *Variable Refresh Rate*. If the display, driver, and compositor support it, the display adjusts its refresh rate to the frames produced by the GPU; this can reduce tearing and stutter, especially in games. It does not increase FPS by itself and cannot work if any part of the display stack is incompatible.

In Mango, `vrr = 0` disables it and `vrr = 1` requests it. The IPC field `is_vrr` indicates whether it is active, but does not by itself prove that the monitor supports it. If Mango provides no explicit compatibility data, Settings lets you try the control rather than incorrectly claiming the display is incompatible; the compositor or driver may still ignore the request.

## Code Map

- `shell/src/app.rs`: Wayland connection, event loop, and main state.
- `shell/src/render.rs`: surfaces, shared buffers, drawing, and frame submission.
- `shell/src/bar.rs`, `shell/src/settings.rs`, `shell/src/widgets.rs`: bar, settings, and widget contents.
- `shell/px/src/gfx.rs`, `shell/px/src/ui.rs`, `shell/px/src/font.rs`: canvas, immediate controls, and fonts.
- `shell/src/displays.rs`: reading and writing Mango monitor rules.