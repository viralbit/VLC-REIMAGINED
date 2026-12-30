# BitPlay

A native Windows video/audio player written in Rust (egui UI + libmpv playback engine).
Plays practically every format: MKV, MP4, AVI, MOV, WEBM, FLV, TS, MP3, FLAC and more,
with subtitles, multiple audio tracks, hardware decoding, playlists and network streams.

## Build without installing anything

1. Create a free account at github.com and make a **new repository**.
2. Click **Add file → Upload files**, then drag in everything from this folder
   (including the hidden-looking `.github` folder, `src`, `Cargo.toml`). Commit.
3. Open the **Actions** tab. The "Build Windows EXE" workflow starts by itself
   (or press **Run workflow**). It takes about 5–10 minutes the first time.
4. When it turns green, open the run and download **BitPlay-Windows** under *Artifacts*.
5. Unzip it. Keep `BitPlay.exe` and `libmpv-2.dll` in the same folder, then run BitPlay.exe.

If the build fails, open the failed step, copy the red error text and send it back to Claude.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| Space | Play / pause |
| ← / → | Seek 5 s (hold Shift for 30 s) |
| ↑ / ↓ | Volume |
| M | Mute |
| F or F11 | Fullscreen (Esc to leave) |
| N / P | Next / previous |
| S | Screenshot (saved to Pictures) |
| Ctrl+O | Open file(s) |

## Features

- Menus: File, Playback (speed 0.25×–3×, loop), Audio, Subtitles (load .srt/.ass), Video (aspect ratio), View
- Playlist panel, open a whole folder, open network URLs
- "Open with BitPlay" works: right-click a video, Open with, Choose another app, pick BitPlay.exe
- Drag and drop files onto the window's toolbar/menu areas

## Known limits (first version)

- Clicking on the video itself does not pause (the video is a native child window).
  Use Space or the buttons.
- Dropping files directly onto the playing video does not work; drop on the control bar,
  or use Ctrl+O.
- While a menu or dialog is open the video is temporarily hidden (audio keeps playing).
- Fullscreen keeps the control bar visible.
- If the video area stays black or flickers on your PC, use View → "Use separate video window".
  That switches to mpv's own window with full mouse and keyboard support.
- Network sites like YouTube need `yt-dlp.exe` placed next to BitPlay.exe.
