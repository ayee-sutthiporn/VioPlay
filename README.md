# VioPlay

A video player and film library for Windows, built with Rust, Tauri 2, Svelte 5 and libVLC.

> The interface is available in **English, ไทย and 简体中文** from version 0.3.0; earlier installers are Thai only.

**[Download the latest installer](https://github.com/ayee-sutthiporn/VioPlay-releases/releases/latest)** · Windows 10/11, 64-bit · installs for the current user, no administrator rights needed

![The library, one row of cards per category](docs/screenshots/library.png)

| Player | Settings |
|---|---|
| ![The player controls](docs/screenshots/player.png) | ![Settings, with the language list](docs/screenshots/settings.png) |

| 简体中文 | ไทย |
|---|---|
| ![The library in Chinese](docs/screenshots/library-zh.png) | ![The library in Thai](docs/screenshots/library-th.png) |

<sub>Sample clips generated for these pictures. The player picture is the app's controls laid over a frame of the clip.</sub>

## Features

### Player

- Plays `mp4`, `mkv`, `avi` and `mov` through libVLC, with a playlist; the next episode starts as soon as one ends
- Remembers volume, mute, speed, aspect ratio and whether subtitles are off, and carries on where you left a film (or starts over, as you prefer)
- Audio and subtitle tracks, playback speed, aspect ratio, picture modes, HDR to SDR
- A ten-band equaliser for films and music: ready-made sounds, your own saved under names, and each window remembers its choice
- Subtitle appearance, audio output device, passthrough, hardware decoding, volume up to 200%
- Thumbnail preview while pointing at the seek bar
- Can be registered as a video player in Windows, with a file icon per extension

### Music

- Opening `mp3`, `flac`, `m4a`, `aac`, `wav`, `ogg`, `opus` or `wma` opens a tall music window of its own, so that a film can go on beside it, each with its own volume. It takes the colours of the cover: cover, title, artist and album from the file (or `cover` / `folder` picture beside it), waves that move with the sound, and the songs of the folder
- Wave styles: bars, mirrored bars, a wave line, a circle around the cover, the waveform of the whole track (click to jump), or none; six colours. Right-click to choose
- Playlists you make and name: add songs from the right-click menu, the add button or by dropping files; a Music button on the main page goes on with the last one
- Minimising it gives a mini player, as a small bar or a round bubble, that can be pinned over other windows
- Each song in the list shows its cover and waveform; playlists are in name order and can be rearranged by dragging
- Songs follow one another, with shuffle and repeat (all or one); the size you give the window is remembered
- Two layouts, switched by a button: tall, or wide with the song on one side and the list on the other. Drag the heading of the song list out to make it a window of its own; drop it at the player's left or right to get the wide layout on that side, or at its foot to put it back underneath. Each layout keeps its own window size
- The waves are worked out by ffmpeg on your machine; nothing about your music is sent anywhere
- Can be registered for music files separately from video files

### Library

The main page shows the videos of the folders you choose, and their sub-folders, as cards. They can be on several drives; one that is not plugged in is skipped with a note. Browsing never changes, moves or deletes a file.

- A sub-folder with two or more clips becomes a series, ordered by `S01E02`, `1x02`, `EP02` or `ตอนที่ 2`
- A first-level folder named like `02_Anime` puts its content in the category `Anime`
- Categories can also be defined in `categories.json`; the first matching rule wins
- Right-click a card to rename it or change its category (inside the app only)
- Right-click to remove a film from the list (the file stays; Settings › General restores it), or to delete it: the video and its subtitles go to the Recycle Bin after you have seen the list. Drives without a Recycle Bin are refused
- Optional sorting and naming by a local AI through [Ollama](https://ollama.com); only file names are sent to it

```json
{ "categories": [ { "name": "Cartoons", "match": ["02_Anime"], "hidden": false } ] }
```

### Film information (TMDB, optional)

Turn it on under Settings › General to see posters, year, score and summary. The side menu then sorts the library into Movies, Series, Cartoons and Others, each narrowed by genre, country (from the original language), film collection or keyword. Titles can also be ranked by their TMDB score, and a card can take TMDB's title as its name. An optional setting lets Claude CLI search the web for a Thai title TMDB lacks; the title and year are then sent to Anthropic, never for hidden categories or the secret room. Your own categories are kept and come back when TMDB is turned off. **The titles and years of the films on the main page are then sent to [TMDB](https://www.themoviedb.org).** Films in the secret room and in hidden categories are never sent. Clicking a card then opens the film's page, with its summary, cast and director; the button on the card plays at once. A wrong match can be replaced or removed on that page. A build without its own key asks for yours.

This product uses the TMDB API but is not endorsed or certified by TMDB.

### Languages

The interface follows the Windows display language (English for any language other than Thai or Chinese), or the one chosen under Settings › General. Installations from before 0.3.0 stay in Thai until changed.

### AI subtitles (into Thai)

Right-click a film and choose **Make Thai subtitles with AI**, from either:

- **an existing subtitle**: a text track inside the file, or a `.srt` / `.ass` beside it
- **the speech**: transcribed on your own GPU with [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (Vulkan). The audio is piped and never written to disk

The subtitles produced are always Thai, whatever the interface language. Translation is done by a local Ollama model, or by the Claude CLI, in which case the subtitle text is sent to Anthropic. This needs `ffmpeg` and `ffprobe`. The installer does not include a speech model: download one such as [`ggml-large-v3-turbo.bin`](https://huggingface.co/ggerganov/whisper.cpp) (about 1.6 GB) and select it under Settings › AI.

### Secret room

A password-protected area for films you do not want on the main page.

1. Press `Ctrl` + `Shift` + `H` and set a password
2. Hold `Ctrl` + `Shift`, right-click a film and choose **Put away**
3. Press `Ctrl` + `Shift` + `H` to open the room, and again to lock it

A film put away gets a random name, the first and last 8 MB of the file and its subtitles are encrypted (XChaCha20, keys sealed with X25519, password hashed with Argon2), and it is moved into a hidden `_vault` folder whose folder names are numbers. Taking it out restores it byte for byte to where it was.

**Know the limits before relying on it:**

- **A forgotten password cannot be recovered**, and neither can the films
- Only the two ends of a large file are encrypted. Someone with the right tools can recover parts of the picture from the middle. Files under 16 MB are encrypted completely
- `_vault` is only hidden by Windows; it is visible when hidden items are shown
- It modifies your video files. Keep a backup of anything you cannot replace

## Updates

The app checks [VioPlay-releases](https://github.com/ayee-sutthiporn/VioPlay-releases) when it starts, and from Settings › About. It shows what changed and asks before installing. Only installers signed with the project's key are accepted.

## Keyboard shortcuts

They work with both the English and the Thai keyboard layout.

| Key | Action |
|---|---|
| `Space` | Play / pause |
| `←` `→` | Seek 5 seconds (configurable); with `Ctrl`, 60 seconds |
| `↑` `↓` or mouse wheel | Volume ±5 |
| Horizontal mouse wheel | Seek forward / back |
| `M` | Mute |
| `Home` | Back to the start |
| `Enter`, `F` or double-click | Full screen (`Esc` to leave) |
| `Esc` (windowed) | Back to the library |
| `Backspace` | Leave a series page |
| `A` / `S` | Next audio / subtitle track |
| `G` / `H` | Subtitles 100 ms earlier / later |
| `J` / `K` | Audio 100 ms earlier / later |
| `[` / `]` / `\` | Speed down / up / normal |
| `V` | Next aspect ratio |
| `PageUp` / `PageDown` | Previous / next episode |
| `P` / `L` | Picture and sound / playlist |
| `Ctrl` + `O` | Open a file |
| `Ctrl` + `,` | Settings; `Ctrl` + `1` to `7` opens one section |
| `Ctrl` + `S` | Save the settings |

Drag the title bar or the picture to move the window; click the logo to go back to the first page. Drop a video to open it, or a `.srt` / `.ass` while watching to use it.

## Data

Everything the app remembers is in `%APPDATA%\VioPlay`: settings, playback history, categories, names given in the app, films removed from the list, AI subtitles and a cache that can be deleted. Uninstalling leaves this folder and the secret room as they are.

## Building from source

Requirements:

- Rust (GNU toolchain with MinGW-w64, or MSVC) and Node.js
- libVLC 3 (64-bit) in `vendor/libvlc`: `libvlc.dll`, `libvlccore.dll` and `plugins/`, for example from the [VideoLAN.LibVLC.Windows](https://www.nuget.org/packages/VideoLAN.LibVLC.Windows) NuGet package. (`scripts/fetch-libvlc.ps1` copies it from a local project of the author and will not work elsewhere)
- `ffmpeg` on `PATH`, used by the tests and as a fallback for thumbnails

To build in a TMDB key, put it in `%USERPROFILE%\.vioplay\tmdb.key` before building. It ends up inside the program; it is never part of this repository.

```powershell
cd ui; npm install; npm run build; cd ..
cargo build --release
.\target\release\vioplay.exe            # optionally followed by the path of a video
```

Tests:

```powershell
cargo test
cd ui; npm test; npm run check
```

Installer (needs [NSIS](https://nsis.sourceforge.io) and the Vulkan SDK):

```powershell
.\scripts\fetch-whisper.ps1     # builds whisper-cli and downloads the speech model
.\scripts\make-installer.ps1    # writes target\installer\VioPlay-Setup-<version>.exe
```

### Releasing (maintainer)

Write a `## x.y.z` section in `CHANGELOG.md` (users see this text when offered the update; give it `### th`, `### en` and `### zh` parts, and each user sees their own language), run `scripts\release.ps1 x.y.z`, then commit the version change. The signing key is read from `%USERPROFILE%\.vioplay\update.key` and is not part of this repository; without it, installed copies will not accept updates. A fork needs its own key, public key and release repository (`src-tauri/tauri.conf.json`, `scripts/release.ps1`).

## Layout

| Folder | Content |
|---|---|
| `core/` | Library, playlist, history, subtitles, encryption; no UI |
| `vlc/` | libVLC bindings |
| `src-tauri/` | The Tauri application |
| `ui/` | Svelte pages |
| `installer/`, `scripts/` | NSIS installer and release scripts |
| `docs/` | Design notes (in Thai) |

## License

The VioPlay source code is under the [MIT License](LICENSE). The bundled software below keeps its own licences.

## Third-party software

The installer includes [FFmpeg](https://ffmpeg.org) (GPL v3, [gyan.dev build](https://www.gyan.dev/ffmpeg/builds/)), [libVLC](https://www.videolan.org/vlc/libvlc.html) (LGPL v2.1+, some plugins GPL v2+) and [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (MIT).
