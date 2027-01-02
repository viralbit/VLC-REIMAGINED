# BitPlay

A native Windows media player written in Rust (egui interface + libmpv playback engine).
Plays practically every video and audio format, with subtitles, multiple audio tracks,
hardware decoding, playlists, network streams and a built-in media library browser.

The video engine is packed **inside** BitPlay.exe: one file, no DLLs next to it.

## Get the installer without installing anything on your PC

1. Create a free account at github.com and make a **new repository**.
2. Click **Add file → Upload files** and drag in everything from this folder
   (including the `.github`, `src`, `assets` and `setup` folders, `Cargo.toml`, `build.rs`). Commit.
3. Open the **Actions** tab. The build starts by itself (or press **Run workflow**).
   The first run takes about 10 minutes.
4. When it is green you get the files two ways, both as plain `.exe` files (not zipped):
   - **Releases** (right side of the repo's main page): `BitPlay-Setup.exe` (installer) and `BitPlay.exe` (portable). Easiest way to download and share.
   - **Actions > the run > Artifacts**: the same two files.

If the build fails, open the failed step, copy the red error text and send it back to Claude.

## The installer

`BitPlay-Setup.exe` is a custom-designed setup (same look as the player), not a stock wizard:

- Choose the install folder, desktop shortcut, Start menu entry, and "Open with" registration
- Installs for the current user, so no administrator prompt
- Adds BitPlay to Windows Settings > Apps, with a matching uninstaller (`Uninstall.exe` in the install folder)
- The uninstaller can also wipe your settings if you tick the box
- Right-click a video > Open with > Choose another app > BitPlay > Always, to make it the default

## Using it

- **Library tab (Ctrl+B)**: browse folders and drives, quick access to Videos/Music/Downloads,
  pin your own folders, search the current folder, sort by name/size/date,
  "Recently played". Double-click a file to play it and the rest of the folder queues up after it.
  Right-click for Play, Add to playlist, Play all in folder, Pin.
- **Player tab**: click the video to pause, double-click for fullscreen. In fullscreen the controls
  and cursor hide after a moment and come back when you move the mouse.
- **Volume**: the slider goes to 300% (the amber zone is amplified, VLC stops at 125%).
  The **Boost** button turns on a loudness booster that lifts quiet dialogue and soft videos.
- Menus: File, Playback (speed 0.25×–3×, loop), Audio, Subtitles (load .srt/.ass), Video (aspect, screenshots), View.

| Key | Action |
| --- | --- |
| Space | Play / pause |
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

## Known limits

- No thumbnails in the library yet, only icons.
- If a video ever looks upside down on your PC: Video menu > "Flip picture".
- Sites like YouTube need `yt-dlp.exe` placed next to BitPlay.exe.
