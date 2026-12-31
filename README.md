# BitPlay

<<<<<<< HEAD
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
=======
A native Windows media player written in Rust (egui interface + libmpv playback engine).
Plays practically every video and audio format, with subtitles, multiple audio tracks,
hardware decoding, playlists, network streams and a built-in media library browser.

The video engine is packed **inside** BitPlay.exe: one file, no DLLs next to it.

## Get the installer without installing anything on your PC

1. Create a free account at github.com and make a **new repository**.
2. Click **Add file → Upload files** and drag in everything from this folder
   (including the `.github`, `src` and `assets` folders, `Cargo.toml`, `build.rs`,
   `installer.iss`). Commit.
3. Open the **Actions** tab. The build starts by itself (or press **Run workflow**).
   The first run takes about 10 minutes.
4. When it is green, open the run and download:
   - **BitPlay-Setup**: the installer (BitPlay-Setup.exe). Run it like any other app setup.
   - **BitPlay-Portable**: just BitPlay.exe, runs from anywhere with no install.

If the build fails, open the failed step, copy the red error text and send it back to Claude.

## What the installer does

- Installs per user by default (no admin prompt); choose "all users" in the first dialog if you prefer
- Start Menu entry, optional desktop shortcut, normal uninstaller in Windows Settings
- Optionally adds BitPlay to "Open with" for video/audio files
- Right-click a video → Open with → Choose another app → BitPlay → Always, to make it the default

## Using it

- **Library tab (Ctrl+B)**: browse folders and drives, quick access to Videos/Music/Downloads,
  pin your own folders, search the current folder, sort by name/size/date,
  "Recently played". Double-click a file to play it and the rest of the folder queues up after it.
  Right-click for Play, Add to playlist, Play all in folder, Pin.
- **Player tab**: video, with the full control bar always visible.
- Menus: File, Playback (speed 0.25×–3×, loop), Audio, Subtitles (load .srt/.ass), Video (aspect, screenshots), View.
>>>>>>> f897aa0 (Initial commit)

| Key | Action |
| --- | --- |
| Space | Play / pause |
<<<<<<< HEAD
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
=======
| ← / → | Seek 5 s (Shift: 30 s) |
| ↑ / ↓ | Volume |
| M | Mute |
| F / F11 | Fullscreen (Esc leaves) |
| N / P | Next / previous |
| S | Screenshot (saved to Pictures) |
| Ctrl+O | Open file(s) |
| Ctrl+B | Switch Library / Player |

Settings (volume, pinned folders, recent files) live in `%APPDATA%\BitPlay\config.txt`.
The unpacked video engine lives in `%LOCALAPPDATA%\BitPlay\runtime` (removed on uninstall).
If BitPlay ever crashes, the reason is saved to `%APPDATA%\BitPlay\crash.log`.

## Known limits (first version)

- Clicking on the video itself does not pause it (the video is a native child window). Use Space or the buttons.
- Dropping files directly onto the playing video does not work; drop on the control bar or use Ctrl+O.
- While a menu or dialog is open the video is hidden for a moment (audio keeps playing).
- The control bar stays visible in fullscreen.
- No thumbnails in the library yet, only icons.
- If the video area is black or flickers on your PC: View → "Use separate video window".
- Sites like YouTube need `yt-dlp.exe` placed next to BitPlay.exe.
>>>>>>> f897aa0 (Initial commit)
