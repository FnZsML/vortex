<p align="center">
  <img src="assets/vortex-logo.png" width="140" alt="Vortex Logo" />
</p>

<h1 align="center">Vortex</h1>

<p align="center">
  <strong>Lightweight local-first file converter for Windows with a cursor-side Donut Menu.</strong><br/>
  Single native Rust executable (~1.3 MB) — no Electron, no WebView, no cloud uploads.
</p>

---

## Features

- **Drag & Drop Donut Menu**: Drag any file in Windows File Explorer, Desktop, or RustyFiles — a radial Donut Menu pops up right at your cursor with only the valid target formats for that file (automatically hiding the file's own format).
- **Documents & Office**:
  - **Word** (`.docx`, `.doc`, `.rtf`, `.odt`) → `PDF`, `DOCX`, `TXT`, `MD`, `HTML`, `CSV`, `JSON`, `PNG`, `JPG`, `WEBP`
  - **Excel** (`.xlsx`, `.xls`, `.ods`) → `PDF`, `XLSX`, `CSV`, `JSON`, `MD`, `HTML`
  - **PowerPoint** (`.pptx`, `.ppt`, `.odp`) → `PDF`, `PPTX`, `PNG`, `JPG`, `WEBP`
  - **PDF** (`.pdf`) → `DOCX`, `TXT`, `MD`, `HTML`, `PNG`, `JPG`, `WEBP`
  - **Data & Text** (`.csv`, `.json`, `.md`, `.txt`, `.html`) → cross-convert to `XLSX`, `PDF`, `DOCX`, `CSV`, `JSON`, `MD`, `HTML`, `TXT`
- **Photos (including iPhone HEIC/HEIF)**:
  - `.heic`, `.heif`, `.png`, `.jpg`, `.jpeg`, `.jfif`, `.webp`, `.bmp`, `.gif`, `.ico`, `.tif`, `.tiff`, `.avif` → `JPG`, `PNG`, `WEBP`, `ICO`, `PDF`, `DOCX`, `HTML`
- **Video & Audio (including iPhone MOV/HEVC)**:
  - **Video** (`.mov`, `.mp4`, `.m4v`, `.mkv`, `.avi`, `.webm`, `.wmv`, `.flv`, `.3gp`, `.ts`) → `MP4` (H.264 + AAC), `MKV`, `WEBM`, `GIF`, `MP3`, `WAV`, `M4A`
  - **Audio** (`.mp3`, `.wav`, `.m4a`, `.aac`, `.flac`, `.ogg`, `.opus`, `.wma`, `.aiff`) → `MP3`, `WAV`, `M4A`, `FLAC`, `OGG`
- **Built-in Auto-Updater**: Checks GitHub Releases automatically and lets you update from the System Tray in one click.

## Installation

1. Download **`Vortex-Setup.zip`** from the [Latest Release](https://github.com/FnZsML/vortex/releases/latest).
2. Extract the zip and double-click **`Install-Vortex.bat`**.
3. Drag any file in Explorer, Desktop, or RustyFiles to convert!

## CLI Usage

```bash
vortex convert <file_path> --to <pdf|docx|xlsx|pptx|txt|md|json|csv|png|jpg|webp|ico|html|mp4|mkv|webm|gif|mp3|wav|m4a|flac|ogg>
```
