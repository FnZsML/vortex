use std::fs;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Supported target formats in Vortex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFormat {
    Pdf,
    Docx,
    Xlsx,
    Pptx,
    Txt,
    Md,
    Json,
    Csv,
    Png,
    Jpg,
    Webp,
    Ico,
    Html,
    // Video
    Mp4,
    Mkv,
    Webm,
    Gif,
    // Audio
    Mp3,
    Wav,
    M4a,
    Flac,
    Ogg,
}

impl TargetFormat {
    pub fn ext(self) -> &'static str {
        match self {
            TargetFormat::Pdf => "pdf",
            TargetFormat::Docx => "docx",
            TargetFormat::Xlsx => "xlsx",
            TargetFormat::Pptx => "pptx",
            TargetFormat::Txt => "txt",
            TargetFormat::Md => "md",
            TargetFormat::Json => "json",
            TargetFormat::Csv => "csv",
            TargetFormat::Png => "png",
            TargetFormat::Jpg => "jpg",
            TargetFormat::Webp => "webp",
            TargetFormat::Ico => "ico",
            TargetFormat::Html => "html",
            TargetFormat::Mp4 => "mp4",
            TargetFormat::Mkv => "mkv",
            TargetFormat::Webm => "webm",
            TargetFormat::Gif => "gif",
            TargetFormat::Mp3 => "mp3",
            TargetFormat::Wav => "wav",
            TargetFormat::M4a => "m4a",
            TargetFormat::Flac => "flac",
            TargetFormat::Ogg => "ogg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TargetFormat::Pdf => "PDF",
            TargetFormat::Docx => "DOCX",
            TargetFormat::Xlsx => "XLSX",
            TargetFormat::Pptx => "PPTX",
            TargetFormat::Txt => "TXT",
            TargetFormat::Md => "MD",
            TargetFormat::Json => "JSON",
            TargetFormat::Csv => "CSV",
            TargetFormat::Png => "PNG",
            TargetFormat::Jpg => "JPG",
            TargetFormat::Webp => "WEBP",
            TargetFormat::Ico => "ICO",
            TargetFormat::Html => "HTML",
            TargetFormat::Mp4 => "MP4",
            TargetFormat::Mkv => "MKV",
            TargetFormat::Webm => "WEBM",
            TargetFormat::Gif => "GIF",
            TargetFormat::Mp3 => "MP3",
            TargetFormat::Wav => "WAV",
            TargetFormat::M4a => "M4A",
            TargetFormat::Flac => "FLAC",
            TargetFormat::Ogg => "OGG",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "pdf" => Some(TargetFormat::Pdf),
            "docx" => Some(TargetFormat::Docx),
            "xlsx" => Some(TargetFormat::Xlsx),
            "pptx" => Some(TargetFormat::Pptx),
            "txt" => Some(TargetFormat::Txt),
            "md" | "markdown" => Some(TargetFormat::Md),
            "json" => Some(TargetFormat::Json),
            "csv" => Some(TargetFormat::Csv),
            "png" => Some(TargetFormat::Png),
            "jpg" | "jpeg" | "jfif" => Some(TargetFormat::Jpg),
            "webp" => Some(TargetFormat::Webp),
            "ico" => Some(TargetFormat::Ico),
            "html" | "htm" => Some(TargetFormat::Html),
            "mp4" | "m4v" => Some(TargetFormat::Mp4),
            "mkv" => Some(TargetFormat::Mkv),
            "webm" => Some(TargetFormat::Webm),
            "gif" => Some(TargetFormat::Gif),
            "mp3" => Some(TargetFormat::Mp3),
            "wav" => Some(TargetFormat::Wav),
            "m4a" | "aac" => Some(TargetFormat::M4a),
            "flac" => Some(TargetFormat::Flac),
            "ogg" | "opus" => Some(TargetFormat::Ogg),
            _ => None,
        }
    }

    pub fn all_donut() -> &'static [TargetFormat] {
        &[
            TargetFormat::Pdf,
            TargetFormat::Docx,
            TargetFormat::Txt,
            TargetFormat::Md,
            TargetFormat::Json,
            TargetFormat::Csv,
            TargetFormat::Png,
            TargetFormat::Jpg,
            TargetFormat::Webp,
            TargetFormat::Html,
        ]
    }

    /// Return valid target formats for a given source file extension,
    /// excluding the source format itself (e.g. no PDF->PDF or JSON->JSON).
    pub fn for_source_ext(ext: &str) -> Vec<TargetFormat> {
        let ext_lc = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        let same_fmt = TargetFormat::from_str(&ext_lc);
        let candidates: &[TargetFormat] = match ext_lc.as_str() {
            "docx" | "doc" | "rtf" | "odt" => &[
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Txt,
                TargetFormat::Md,
                TargetFormat::Json,
                TargetFormat::Csv,
                TargetFormat::Png,
                TargetFormat::Jpg,
                TargetFormat::Webp,
                TargetFormat::Html,
            ],
            "xlsx" | "xls" | "ods" => &[
                TargetFormat::Pdf,
                TargetFormat::Xlsx,
                TargetFormat::Csv,
                TargetFormat::Json,
                TargetFormat::Md,
                TargetFormat::Html,
            ],
            "pptx" | "ppt" | "odp" => &[
                TargetFormat::Pdf,
                TargetFormat::Pptx,
                TargetFormat::Png,
                TargetFormat::Jpg,
                TargetFormat::Webp,
            ],
            "pdf" => &[
                TargetFormat::Docx,
                TargetFormat::Txt,
                TargetFormat::Md,
                TargetFormat::Png,
                TargetFormat::Jpg,
                TargetFormat::Webp,
                TargetFormat::Html,
            ],
            "csv" => &[
                TargetFormat::Xlsx,
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Md,
                TargetFormat::Json,
                TargetFormat::Html,
                TargetFormat::Txt,
            ],
            "json" => &[
                TargetFormat::Xlsx,
                TargetFormat::Csv,
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Md,
                TargetFormat::Html,
                TargetFormat::Txt,
            ],
            "md" | "markdown" | "txt" => &[
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Txt,
                TargetFormat::Md,
                TargetFormat::Json,
                TargetFormat::Html,
            ],
            "html" | "htm" => &[
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Txt,
                TargetFormat::Md,
            ],
            "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "heic" | "heif"
            | "tif" | "tiff" | "avif" => &[
                TargetFormat::Jpg,
                TargetFormat::Png,
                TargetFormat::Webp,
                TargetFormat::Ico,
                TargetFormat::Pdf,
                TargetFormat::Docx,
                TargetFormat::Html,
            ],
            "mov" | "mp4" | "m4v" | "mkv" | "avi" | "webm" | "wmv" | "flv" | "3gp" | "ts" => &[
                TargetFormat::Mp4,
                TargetFormat::Mkv,
                TargetFormat::Webm,
                TargetFormat::Gif,
                TargetFormat::Mp3,
                TargetFormat::Wav,
                TargetFormat::M4a,
            ],
            "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma" | "aiff" => &[
                TargetFormat::Mp3,
                TargetFormat::Wav,
                TargetFormat::M4a,
                TargetFormat::Flac,
                TargetFormat::Ogg,
            ],
            _ => Self::all_donut(),
        };
        candidates
            .iter()
            .copied()
            .filter(|f| Some(*f) != same_fmt)
            .collect()
    }
}

/// Build a non-colliding output path in the exact same folder as the input file.
pub fn output_path_for(input: &Path, target: TargetFormat) -> PathBuf {
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = target.ext();

    let candidate = parent.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }

    for i in 1..1000 {
        let numbered = parent.join(format!("{stem}_{i}.{ext}"));
        if !numbered.exists() {
            return numbered;
        }
    }
    parent.join(format!("{stem}_converted.{ext}"))
}

/// Convert `input` file to `target` format and save it next to the original file.
pub fn convert_file(input: &Path, target: TargetFormat) -> Result<PathBuf, String> {
    if !input.exists() {
        return Err(format!("File tidak ditemukan: {}", input.display()));
    }

    let src_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let output = output_path_for(input, target);

    match (src_ext.as_str(), target) {
        // === Office documents (.docx/.doc/.rtf/.odt) ===
        ("docx" | "doc" | "rtf" | "odt", TargetFormat::Pdf) => {
            convert_word_to_format(input, &output, "PDF")?;
            Ok(output)
        }
        ("doc" | "rtf" | "odt", TargetFormat::Docx) => {
            convert_word_to_format(input, &output, "DOCX")?;
            Ok(output)
        }
        ("docx" | "doc" | "rtf" | "odt", TargetFormat::Html) => {
            convert_word_to_format(input, &output, "HTML")?;
            Ok(output)
        }
        ("docx" | "doc" | "rtf" | "odt", TargetFormat::Md | TargetFormat::Txt) => {
            convert_word_to_format(input, &output, "TXT")?;
            Ok(output)
        }
        ("docx" | "doc" | "rtf" | "odt", TargetFormat::Csv) => {
            convert_word_to_csv(input, &output)?;
            Ok(output)
        }
        ("docx" | "doc" | "rtf" | "odt", TargetFormat::Json) => {
            convert_word_to_json(input, &output)?;
            Ok(output)
        }
        (
            "docx" | "doc" | "rtf" | "odt",
            TargetFormat::Png | TargetFormat::Jpg | TargetFormat::Webp,
        ) => {
            // Multi-hop: Word -> temp PDF -> Image(s)
            let tmp_pdf = std::env::temp_dir().join(format!(
                "vortex_hop_{}.pdf",
                std::process::id()
            ));
            let _ = fs::remove_file(&tmp_pdf);
            convert_word_to_format(input, &tmp_pdf, "PDF")?;
            let res = convert_pdf_to_image(&tmp_pdf, &output, target);
            let _ = fs::remove_file(&tmp_pdf);
            res?;
            Ok(output)
        }

        // === Excel (.xlsx/.xls/.ods) ===
        ("xlsx" | "xls" | "ods", TargetFormat::Pdf) => {
            convert_excel_to_format(input, &output, "PDF")?;
            Ok(output)
        }
        ("xls" | "ods", TargetFormat::Xlsx) => {
            convert_excel_to_format(input, &output, "XLSX")?;
            Ok(output)
        }
        ("xlsx" | "xls" | "ods", TargetFormat::Csv) => {
            convert_excel_to_format(input, &output, "CSV")?;
            Ok(output)
        }
        ("xlsx" | "xls" | "ods", TargetFormat::Json) => {
            let tmp_csv = std::env::temp_dir().join(format!("vortex_xls_json_{}.csv", std::process::id()));
            let _ = fs::remove_file(&tmp_csv);
            convert_excel_to_format(input, &tmp_csv, "CSV")?;
            let res = convert_csv_to_json(&tmp_csv, &output);
            let _ = fs::remove_file(&tmp_csv);
            res?;
            Ok(output)
        }
        ("xlsx" | "xls" | "ods", TargetFormat::Md) => {
            let tmp_csv = std::env::temp_dir().join(format!("vortex_xls_md_{}.csv", std::process::id()));
            let _ = fs::remove_file(&tmp_csv);
            convert_excel_to_format(input, &tmp_csv, "CSV")?;
            let res = convert_csv_to_md(&tmp_csv, &output);
            let _ = fs::remove_file(&tmp_csv);
            res?;
            Ok(output)
        }
        ("xlsx" | "xls" | "ods", TargetFormat::Html) => {
            let tmp_csv = std::env::temp_dir().join(format!("vortex_xls_html_{}.csv", std::process::id()));
            let _ = fs::remove_file(&tmp_csv);
            convert_excel_to_format(input, &tmp_csv, "CSV")?;
            let res = convert_csv_to_html(&tmp_csv, &output);
            let _ = fs::remove_file(&tmp_csv);
            res?;
            Ok(output)
        }

        // === PowerPoint (.pptx/.ppt/.odp) ===
        ("pptx" | "ppt" | "odp", TargetFormat::Pdf) => {
            convert_ppt_to_format(input, &output, "PDF")?;
            Ok(output)
        }
        ("ppt" | "odp", TargetFormat::Pptx) => {
            convert_ppt_to_format(input, &output, "PPTX")?;
            Ok(output)
        }
        ("pptx" | "ppt" | "odp", TargetFormat::Png | TargetFormat::Jpg | TargetFormat::Webp) => {
            let tmp_pdf = std::env::temp_dir().join(format!("vortex_ppt_hop_{}.pdf", std::process::id()));
            let _ = fs::remove_file(&tmp_pdf);
            convert_ppt_to_format(input, &tmp_pdf, "PDF")?;
            let res = convert_pdf_to_image(&tmp_pdf, &output, target);
            let _ = fs::remove_file(&tmp_pdf);
            res?;
            Ok(output)
        }

        // === PDF ===
        ("pdf", TargetFormat::Docx) => {
            convert_word_to_format(input, &output, "DOCX")?;
            Ok(output)
        }
        ("pdf", TargetFormat::Png | TargetFormat::Jpg | TargetFormat::Webp) => {
            convert_pdf_to_image(input, &output, target)?;
            Ok(output)
        }
        ("pdf", TargetFormat::Html) => {
            convert_word_to_format(input, &output, "HTML")?;
            Ok(output)
        }
        ("pdf", TargetFormat::Md | TargetFormat::Txt) => {
            convert_word_to_format(input, &output, "TXT")?;
            Ok(output)
        }

        // === CSV ===
        ("csv", TargetFormat::Xlsx) => {
            convert_excel_to_format(input, &output, "XLSX")?;
            Ok(output)
        }
        ("csv", TargetFormat::Txt) => {
            fs::copy(input, &output).map_err(|e| format!("Gagal menyalin ke TXT: {e}"))?;
            Ok(output)
        }
        ("csv", TargetFormat::Md) => {
            convert_csv_to_md(input, &output)?;
            Ok(output)
        }
        ("csv", TargetFormat::Json) => {
            convert_csv_to_json(input, &output)?;
            Ok(output)
        }
        ("csv", TargetFormat::Html) => {
            convert_csv_to_html(input, &output)?;
            Ok(output)
        }
        ("csv", TargetFormat::Pdf) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_csv_{}.html", std::process::id()));
            convert_csv_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "PDF");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }
        ("csv", TargetFormat::Docx) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_csv_docx_{}.html", std::process::id()));
            convert_csv_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "DOCX");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }

        // === JSON ===
        ("json", TargetFormat::Xlsx) => {
            let tmp_csv = std::env::temp_dir().join(format!("vortex_json_xlsx_{}.csv", std::process::id()));
            let _ = fs::remove_file(&tmp_csv);
            convert_json_to_csv(input, &tmp_csv)?;
            let res = convert_excel_to_format(&tmp_csv, &output, "XLSX");
            let _ = fs::remove_file(&tmp_csv);
            res?;
            Ok(output)
        }
        ("json", TargetFormat::Txt) => {
            fs::copy(input, &output).map_err(|e| format!("Gagal menyalin ke TXT: {e}"))?;
            Ok(output)
        }
        ("json", TargetFormat::Csv) => {
            convert_json_to_csv(input, &output)?;
            Ok(output)
        }
        ("json", TargetFormat::Md) => {
            convert_json_to_md(input, &output)?;
            Ok(output)
        }
        ("json", TargetFormat::Html) => {
            convert_text_to_html(input, &output)?;
            Ok(output)
        }
        ("json", TargetFormat::Pdf) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_json_{}.html", std::process::id()));
            convert_text_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "PDF");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }
        ("json", TargetFormat::Docx) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_json_docx_{}.html", std::process::id()));
            convert_text_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "DOCX");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }

        // === Markdown / TXT / HTML ===
        ("md" | "markdown", TargetFormat::Txt) | ("txt", TargetFormat::Md) => {
            fs::copy(input, &output).map_err(|e| format!("Gagal menyalin file teks: {e}"))?;
            Ok(output)
        }
        ("md" | "markdown" | "txt", TargetFormat::Html) => {
            convert_text_to_html(input, &output)?;
            Ok(output)
        }
        ("md" | "markdown" | "txt", TargetFormat::Pdf) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_txt_{}.html", std::process::id()));
            convert_text_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "PDF");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }
        ("md" | "markdown" | "txt", TargetFormat::Docx) => {
            let tmp_html = std::env::temp_dir().join(format!("vortex_txt_docx_{}.html", std::process::id()));
            convert_text_to_html(input, &tmp_html)?;
            let res = convert_word_to_format(&tmp_html, &output, "DOCX");
            let _ = fs::remove_file(&tmp_html);
            res?;
            Ok(output)
        }
        ("md" | "markdown" | "txt", TargetFormat::Json) => {
            let raw = fs::read_to_string(input).map_err(|e| format!("Gagal membaca file: {e}"))?;
            let val = serde_json::json!({ "content": raw });
            let pretty = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
            fs::write(&output, pretty).map_err(|e| format!("Gagal menulis JSON: {e}"))?;
            Ok(output)
        }
        ("html" | "htm", TargetFormat::Pdf) => {
            convert_word_to_format(input, &output, "PDF")?;
            Ok(output)
        }
        ("html" | "htm", TargetFormat::Docx) => {
            convert_word_to_format(input, &output, "DOCX")?;
            Ok(output)
        }
        ("html" | "htm", TargetFormat::Md | TargetFormat::Txt) => {
            convert_word_to_format(input, &output, "TXT")?;
            Ok(output)
        }

        // === Images (including iPhone HEIC/HEIF, TIFF, AVIF, JFIF) ===
        (
            "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "heic" | "heif"
            | "tif" | "tiff" | "avif",
            TargetFormat::Png | TargetFormat::Jpg | TargetFormat::Webp | TargetFormat::Ico,
        ) => {
            convert_any_image(input, &output, target)?;
            Ok(output)
        }
        (
            "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "heic" | "heif"
            | "tif" | "tiff" | "avif",
            TargetFormat::Pdf,
        ) => {
            convert_any_image_to_pdf(input, &output)?;
            Ok(output)
        }
        (
            "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "heic" | "heif"
            | "tif" | "tiff" | "avif",
            TargetFormat::Docx,
        ) => {
            convert_any_image_to_docx(input, &output)?;
            Ok(output)
        }
        (
            "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "ico" | "heic" | "heif"
            | "tif" | "tiff" | "avif",
            TargetFormat::Html,
        ) => {
            let title = input.file_stem().and_then(|s| s.to_str()).unwrap_or("Image");
            let fname = input.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let html = format!(
                "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title></head><body style=\"margin:0;display:grid;place-items:center;min-height:100vh;background:#111\"><img src=\"{fname}\" style=\"max-width:100%;height:auto\"></body></html>"
            );
            fs::write(&output, html).map_err(|e| format!("Gagal menulis HTML: {e}"))?;
            Ok(output)
        }

        // === Video (including iPhone MOV/HEVC) ===
        (
            "mov" | "mp4" | "m4v" | "mkv" | "avi" | "webm" | "wmv" | "flv" | "3gp" | "ts",
            TargetFormat::Mp4
            | TargetFormat::Mkv
            | TargetFormat::Webm
            | TargetFormat::Gif
            | TargetFormat::Mp3
            | TargetFormat::Wav
            | TargetFormat::M4a,
        ) => {
            convert_media_via_ffmpeg(input, &output, target)?;
            Ok(output)
        }

        // === Audio ===
        (
            "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma" | "aiff",
            TargetFormat::Mp3
            | TargetFormat::Wav
            | TargetFormat::M4a
            | TargetFormat::Flac
            | TargetFormat::Ogg,
        ) => {
            convert_media_via_ffmpeg(input, &output, target)?;
            Ok(output)
        }

        _ => Err(format!(
            "Konversi .{src_ext} -> .{} belum didukung.",
            target.ext()
        )),
    }
}

struct WordWorker {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static WORD_WORKER: OnceLock<Mutex<Option<WordWorker>>> = OnceLock::new();

fn spawn_word_worker() -> Option<WordWorker> {
    let vbs_path = std::env::temp_dir().join("vortex_word_worker_v5.vbs");
    let vbs_script = r#"On Error Resume Next
Dim word, line, parts, mode, inPath, outPath, doc
Set word = CreateObject("Word.Application")
If Err.Number <> 0 Then
    WScript.StdOut.WriteLine "FATAL"
    WScript.Quit 1
End If
word.Visible = False
word.DisplayAlerts = 0
word.ScreenUpdating = False
WScript.StdOut.WriteLine "READY"

Function CleanCell(s)
    Dim t
    t = Replace(s, Chr(13) & Chr(7), "")
    t = Replace(t, Chr(7), "")
    t = Replace(t, vbCrLf, " ")
    t = Replace(t, vbCr, " ")
    t = Replace(t, vbLf, " ")
    t = Replace(t, vbTab, " ")
    CleanCell = Trim(t)
End Function

Sub WriteUtf8(path, text)
    Dim st
    Set st = CreateObject("ADODB.Stream")
    st.Type = 2
    st.Charset = "utf-8"
    st.Open
    st.WriteText text
    st.SaveToFile path, 2
    st.Close
End Sub

Do While Not WScript.StdIn.AtEndOfStream
    line = WScript.StdIn.ReadLine
    If line = "QUIT" Then Exit Do
    parts = Split(line, "|")
    If UBound(parts) >= 2 Then
        mode = parts(0)
        inPath = parts(1)
        outPath = parts(2)
        Err.Clear
        If mode = "IMG2DOCX" Then
            Set doc = word.Documents.Add
            If Err.Number <> 0 Or doc Is Nothing Then
                WScript.StdOut.WriteLine "ERR:new"
            Else
                doc.InlineShapes.AddPicture inPath, False, True
                doc.SaveAs2 outPath, 16
                Dim eImg
                eImg = Err.Number
                doc.Close False
                If eImg <> 0 Then
                    WScript.StdOut.WriteLine "ERR:img2docx"
                Else
                    WScript.StdOut.WriteLine "OK"
                End If
            End If
        Else
        Set doc = word.Documents.Open(inPath, False, True, False)
        If Err.Number <> 0 Or doc Is Nothing Then
            WScript.StdOut.WriteLine "ERR:open"
        Else
            If mode = "PDF" Then
                doc.ExportAsFixedFormat outPath, 17, False, 0, 0, 1, 1, 0, True, True, 1, True, True, False
            ElseIf mode = "DOCX" Then
                doc.SaveAs2 outPath, 16
            ElseIf mode = "HTML" Then
                doc.SaveAs2 outPath, 10
            ElseIf mode = "TXT" Then
                doc.SaveAs2 outPath, 7
            ElseIf mode = "TABLES" Then
                Dim outTxt, tIdx, rIdx, cIdx, tbl, rowLine
                outTxt = ""
                If doc.Tables.Count > 0 Then
                    For tIdx = 1 To doc.Tables.Count
                        Set tbl = doc.Tables(tIdx)
                        For rIdx = 1 To tbl.Rows.Count
                            rowLine = ""
                            For cIdx = 1 To tbl.Columns.Count
                                Err.Clear
                                Dim cellVal
                                cellVal = CleanCell(tbl.Cell(rIdx, cIdx).Range.Text)
                                If Err.Number <> 0 Then cellVal = ""
                                If cIdx > 1 Then rowLine = rowLine & vbTab
                                rowLine = rowLine & cellVal
                            Next
                            outTxt = outTxt & rowLine & vbLf
                        Next
                    Next
                Else
                    Dim p
                    For Each p In doc.Paragraphs
                        Dim pt
                        pt = CleanCell(p.Range.Text)
                        If Len(pt) > 0 Then outTxt = outTxt & pt & vbLf
                    Next
                End If
                Err.Clear
                WriteUtf8 outPath, outTxt
            End If
            Dim e
            e = Err.Number
            doc.Close False
            If e <> 0 Then
                WScript.StdOut.WriteLine "ERR:export"
            Else
                WScript.StdOut.WriteLine "OK"
            End If
        End If
        End If
    End If
Loop

word.Quit
"#;
    let _ = fs::write(&vbs_path, vbs_script);

    let mut cmd = Command::new("cscript.exe");
    cmd.args(["//Nologo", "//B", &vbs_path.to_string_lossy()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().ok()?;
    let stdin = child.stdin.take()?;
    let mut stdout = BufReader::new(child.stdout.take()?);
    let mut ready = String::new();
    stdout.read_line(&mut ready).ok()?;
    if ready.trim() != "READY" {
        let _ = child.kill();
        return None;
    }
    Some(WordWorker {
        _child: child,
        stdin,
        stdout,
    })
}

pub fn shutdown_word_worker() {
    if let Some(lock) = WORD_WORKER.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(mut w) = guard.take() {
                let _ = writeln!(w.stdin, "QUIT");
                let _ = w.stdin.flush();
            }
        }
    }
}

fn convert_via_warm_word(mode: &str, abs_in: &str, abs_out: &str) -> bool {
    let lock = WORD_WORKER.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = lock.lock() else {
        return false;
    };
    if guard.is_none() {
        *guard = spawn_word_worker();
    }
    if let Some(worker) = guard.as_mut() {
        if writeln!(worker.stdin, "{mode}|{abs_in}|{abs_out}").is_ok()
            && worker.stdin.flush().is_ok()
        {
            let mut resp = String::new();
            if worker.stdout.read_line(&mut resp).is_ok() && resp.trim() == "OK" {
                return true;
            }
        }
        *guard = None;
    }
    false
}

fn convert_word_to_format(input: &Path, output: &Path, mode: &str) -> Result<(), String> {
    let abs_in = fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    let abs_in_str = strip_verbatim_prefix(&abs_in);

    let abs_out_parent = output
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .unwrap_or_else(|| output.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
    let abs_out = abs_out_parent.join(
        output
            .file_name()
            .ok_or_else(|| "Nama file output tidak valid".to_string())?,
    );
    let abs_out_str = strip_verbatim_prefix(&abs_out);

    if convert_via_warm_word(mode, &abs_in_str, &abs_out_str) && output.exists() {
        return Ok(());
    }

    if mode == "PDF" || mode == "DOCX" {
        let lo_ext = if mode == "DOCX" { "docx" } else { "pdf" };
        let soffice_candidates = [
            "soffice",
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ];
        for soffice in soffice_candidates {
            let mut lo = Command::new(soffice);
            lo.args([
                "--headless",
                "--convert-to",
                lo_ext,
                "--outdir",
                &strip_verbatim_prefix(&abs_out_parent),
                &abs_in_str,
            ]);
            #[cfg(windows)]
            lo.creation_flags(CREATE_NO_WINDOW);

            if let Ok(res) = lo.output() {
                if res.status.success() {
                    let default_lo_out = abs_out_parent.join(format!(
                        "{}.{lo_ext}",
                        input.file_stem().and_then(|s| s.to_str()).unwrap_or("output")
                    ));
                    if default_lo_out.exists() && default_lo_out != abs_out {
                        let _ = fs::rename(&default_lo_out, output);
                    }
                    if output.exists() {
                        return Ok(());
                    }
                }
            }
        }
    }

    Err(format!(
        "Gagal konversi dokumen ke {mode}. Pastikan Microsoft Word terinstall."
    ))
}

fn convert_word_to_csv(input: &Path, output: &Path) -> Result<(), String> {
    let tmp_tsv = std::env::temp_dir().join(format!("vortex_wtbl_{}.tsv", std::process::id()));
    let _ = fs::remove_file(&tmp_tsv);
    convert_word_to_format(input, &tmp_tsv, "TABLES")?;
    let raw = fs::read_to_string(&tmp_tsv).map_err(|e| format!("Gagal membaca hasil tabel: {e}"))?;
    let _ = fs::remove_file(&tmp_tsv);

    let mut wtr = csv::Writer::from_path(output).map_err(|e| format!("Gagal membuat CSV: {e}"))?;
    for line in raw.trim_start_matches('\u{feff}').lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        wtr.write_record(&cols)
            .map_err(|e| format!("Gagal menulis baris CSV: {e}"))?;
    }
    wtr.flush().map_err(|e| format!("Gagal flush CSV: {e}"))
}

fn convert_word_to_json(input: &Path, output: &Path) -> Result<(), String> {
    let tmp_tsv = std::env::temp_dir().join(format!("vortex_wjson_{}.tsv", std::process::id()));
    let _ = fs::remove_file(&tmp_tsv);
    convert_word_to_format(input, &tmp_tsv, "TABLES")?;
    let raw = fs::read_to_string(&tmp_tsv).map_err(|e| format!("Gagal membaca hasil dokumen: {e}"))?;
    let _ = fs::remove_file(&tmp_tsv);

    let lines: Vec<Vec<String>> = raw
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('\t').map(|s| s.to_string()).collect())
        .collect();

    let json_val = if lines.len() >= 2 && lines[0].len() > 1 {
        let headers = &lines[0];
        let mut rows = Vec::new();
        for row in &lines[1..] {
            let mut map = serde_json::Map::new();
            for (i, h) in headers.iter().enumerate() {
                let key = if h.is_empty() {
                    format!("col_{}", i + 1)
                } else {
                    h.clone()
                };
                let val = row.get(i).cloned().unwrap_or_default();
                map.insert(key, serde_json::Value::String(val));
            }
            rows.push(serde_json::Value::Object(map));
        }
        serde_json::Value::Array(rows)
    } else {
        let paras: Vec<serde_json::Value> = lines
            .into_iter()
            .map(|r| serde_json::Value::String(r.join(" ")))
            .collect();
        serde_json::json!({ "content": paras })
    };

    let pretty = serde_json::to_string_pretty(&json_val)
        .map_err(|e| format!("Gagal serialisasi JSON: {e}"))?;
    fs::write(output, pretty).map_err(|e| format!("Gagal menulis JSON: {e}"))
}

/// Render PDF page 1 to PNG using built-in Windows 10/11 WinRT Windows.Data.Pdf,
/// then save as PNG/JPG/WEBP.
fn convert_pdf_to_image(pdf_path: &Path, output: &Path, target: TargetFormat) -> Result<(), String> {
    let abs_pdf = fs::canonicalize(pdf_path).unwrap_or_else(|_| pdf_path.to_path_buf());
    let abs_pdf_str = strip_verbatim_prefix(&abs_pdf);
    let tmp_png = std::env::temp_dir().join(format!("vortex_pdf_p1_{}.png", std::process::id()));
    let tmp_png_str = strip_verbatim_prefix(&tmp_png);
    let _ = fs::remove_file(&tmp_png);

    let ps_script = r#"
param([string]$PdfPath, [string]$OutPng)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$asTaskAction  = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' })[0]
Function Await($op, $type) {
    $t = $asTaskGeneric.MakeGenericMethod($type).Invoke($null, @($op))
    $t.Wait()
    return $t.Result
}
Function AwaitAction($op) {
    $t = $asTaskAction.Invoke($null, @($op))
    $t.Wait()
}
[Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Pdf.PdfDocument, Windows.Data.Pdf, ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType=WindowsRuntime] | Out-Null

$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($PdfPath)) ([Windows.Storage.StorageFile])
$pdf  = Await ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
$page = $pdf.GetPage(0)
$stream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
AwaitAction ($page.RenderToStreamAsync($stream))
$reader = New-Object System.IO.BinaryReader([System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($stream))
$bytes = $reader.ReadBytes([int]$stream.Size)
[System.IO.File]::WriteAllBytes($OutPng, $bytes)
$page.Dispose()
$stream.Dispose()
"#;

    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &format!(
            "& {{ {ps_script} }} -PdfPath '{}' -OutPng '{}'",
            abs_pdf_str.replace('\'', "''"),
            tmp_png_str.replace('\'', "''")
        ),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let res = cmd
        .output()
        .map_err(|e| format!("Gagal menjalankan renderer PDF: {e}"))?;

    if !res.status.success() || !tmp_png.exists() {
        return Err("Gagal me-render halaman PDF ke gambar.".to_string());
    }

    let conv = convert_image(&tmp_png, output, target);
    let _ = fs::remove_file(&tmp_png);
    conv
}

/// Pure-Rust single-page Image -> PDF converter (embeds JPEG stream directly).
fn convert_image_to_pdf(input: &Path, output: &Path) -> Result<(), String> {
    let img = image::open(input).map_err(|e| format!("Gagal membuka gambar: {e}"))?;
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();

    let mut jpg_bytes = Vec::new();
    {
        let mut cursor = Cursor::new(&mut jpg_bytes);
        rgb.write_to(&mut cursor, image::ImageFormat::Jpeg)
            .map_err(|e| format!("Gagal encode gambar untuk PDF: {e}"))?;
    }

    // Build minimal valid PDF 1.4 with the JPEG as an XObject Image
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = Vec::new();

    // Obj 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // Obj 2: Pages
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // Obj 3: Page
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
        )
        .as_bytes(),
    );

    // Obj 4: Image XObject
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpg_bytes.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(&jpg_bytes);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    // Obj 5: Content stream
    let content = format!("q\n{w} 0 0 {h} 0 0 cm\n/Im0 Do\nQ\n");
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
            content.len()
        )
        .as_bytes(),
    );

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
        )
        .as_bytes(),
    );

    fs::write(output, pdf).map_err(|e| format!("Gagal menulis PDF: {e}"))
}

fn strip_verbatim_prefix(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        s.into_owned()
    }
}

fn convert_csv_to_md(input: &Path, output: &Path) -> Result<(), String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(input)
        .map_err(|e| format!("Gagal membaca CSV: {e}"))?;

    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| format!("Gagal membaca header CSV: {e}"))?
        .iter()
        .map(|s| escape_md_cell(s))
        .collect();

    if headers.is_empty() {
        return Err("File CSV kosong.".to_string());
    }

    let mut md = String::new();
    md.push_str("| ");
    md.push_str(&headers.join(" | "));
    md.push_str(" |\n| ");
    md.push_str(&headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | "));
    md.push_str(" |\n");

    for record in rdr.records() {
        let rec = record.map_err(|e| format!("Gagal parsing baris CSV: {e}"))?;
        let mut cells: Vec<String> = rec.iter().map(escape_md_cell).collect();
        while cells.len() < headers.len() {
            cells.push(String::new());
        }
        md.push_str("| ");
        md.push_str(&cells.join(" | "));
        md.push_str(" |\n");
    }

    fs::write(output, md).map_err(|e| format!("Gagal menulis MD: {e}"))
}

fn convert_csv_to_html(input: &Path, output: &Path) -> Result<(), String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(input)
        .map_err(|e| format!("Gagal membaca CSV: {e}"))?;

    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| format!("Gagal membaca header CSV: {e}"))?
        .iter()
        .map(|s| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"))
        .collect();

    let mut html = String::from(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>body{font-family:system-ui,sans-serif;padding:24px}table{border-collapse:collapse;width:100%}th,td{border:1px solid #ddd;padding:8px 12px;text-align:left}th{background:#f3f4f6}</style></head><body><table><thead><tr>",
    );
    for h in &headers {
        html.push_str(&format!("<th>{h}</th>"));
    }
    html.push_str("</tr></thead><tbody>");
    for record in rdr.records() {
        let rec = record.map_err(|e| format!("Gagal parsing baris CSV: {e}"))?;
        html.push_str("<tr>");
        for cell in rec.iter() {
            let esc = cell
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            html.push_str(&format!("<td>{esc}</td>"));
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></body></html>");
    fs::write(output, html).map_err(|e| format!("Gagal menulis HTML: {e}"))
}

fn escape_md_cell(s: &str) -> String {
    s.replace('|', r"\|").replace('\r', "").replace('\n', "<br>")
}

fn convert_csv_to_json(input: &Path, output: &Path) -> Result<(), String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(input)
        .map_err(|e| format!("Gagal membaca CSV: {e}"))?;

    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| format!("Gagal membaca header CSV: {e}"))?
        .iter()
        .map(|s| s.to_string())
        .collect();

    let mut rows = Vec::new();
    for record in rdr.records() {
        let rec = record.map_err(|e| format!("Gagal parsing baris CSV: {e}"))?;
        let mut map = serde_json::Map::new();
        for (i, h) in headers.iter().enumerate() {
            let val = rec.get(i).unwrap_or("");
            map.insert(h.clone(), serde_json::Value::String(val.to_string()));
        }
        rows.push(serde_json::Value::Object(map));
    }

    let pretty = serde_json::to_string_pretty(&rows)
        .map_err(|e| format!("Gagal serialisasi JSON: {e}"))?;
    fs::write(output, pretty).map_err(|e| format!("Gagal menulis JSON: {e}"))
}

fn convert_json_to_csv(input: &Path, output: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(input).map_err(|e| format!("Gagal membaca JSON: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON tidak valid: {e}"))?;

    let arr = val
        .as_array()
        .ok_or_else(|| "JSON harus berupa array of objects untuk dikonversi ke CSV.".to_string())?;

    let mut headers = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            for k in obj.keys() {
                if !headers.contains(k) {
                    headers.push(k.clone());
                }
            }
        }
    }

    let mut wtr = csv::Writer::from_path(output).map_err(|e| format!("Gagal membuat CSV: {e}"))?;
    wtr.write_record(&headers)
        .map_err(|e| format!("Gagal menulis header CSV: {e}"))?;

    for item in arr {
        let obj = item.as_object();
        let row: Vec<String> = headers
            .iter()
            .map(|h| {
                obj.and_then(|o| o.get(h))
                    .map(|v| match v {
                        serde_json::Value::String(s) => s.clone(),
                        serde_json::Value::Null => String::new(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default()
            })
            .collect();
        wtr.write_record(&row)
            .map_err(|e| format!("Gagal menulis baris CSV: {e}"))?;
    }
    wtr.flush().map_err(|e| format!("Gagal flush CSV: {e}"))
}

fn convert_json_to_md(input: &Path, output: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(input).map_err(|e| format!("Gagal membaca JSON: {e}"))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON tidak valid: {e}"))?;

    if let Some(arr) = val.as_array() {
        let mut headers = Vec::new();
        for item in arr {
            if let Some(obj) = item.as_object() {
                for k in obj.keys() {
                    if !headers.contains(k) {
                        headers.push(k.clone());
                    }
                }
            }
        }
        if !headers.is_empty() {
            let mut md = String::new();
            md.push_str("| ");
            md.push_str(&headers.iter().map(|h| escape_md_cell(h)).collect::<Vec<_>>().join(" | "));
            md.push_str(" |\n| ");
            md.push_str(&headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | "));
            md.push_str(" |\n");
            for item in arr {
                let obj = item.as_object();
                let cells: Vec<String> = headers
                    .iter()
                    .map(|h| {
                        let s = obj
                            .and_then(|o| o.get(h))
                            .map(|v| match v {
                                serde_json::Value::String(s) => s.clone(),
                                serde_json::Value::Null => String::new(),
                                other => other.to_string(),
                            })
                            .unwrap_or_default();
                        escape_md_cell(&s)
                    })
                    .collect();
                md.push_str("| ");
                md.push_str(&cells.join(" | "));
                md.push_str(" |\n");
            }
            return fs::write(output, md).map_err(|e| format!("Gagal menulis MD: {e}"));
        }
    }

    let pretty = serde_json::to_string_pretty(&val).unwrap_or(raw);
    let md = format!("```json\n{pretty}\n```\n");
    fs::write(output, md).map_err(|e| format!("Gagal menulis MD: {e}"))
}

fn convert_text_to_html(input: &Path, output: &Path) -> Result<(), String> {
    let raw = fs::read_to_string(input).map_err(|e| format!("Gagal membaca file: {e}"))?;
    let escaped = raw
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let title = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document");
    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<style>body{{font-family:system-ui,sans-serif;max-width:860px;margin:2rem auto;padding:0 1rem;line-height:1.6;color:#111}}pre{{white-space:pre-wrap;background:#f5f5f5;padding:1rem;border-radius:8px}}</style>\n</head>\n<body>\n<pre>{escaped}</pre>\n</body>\n</html>\n"
    );
    fs::write(output, html).map_err(|e| format!("Gagal menulis HTML: {e}"))
}

fn convert_image(input: &Path, output: &Path, target: TargetFormat) -> Result<(), String> {
    let img = image::open(input).map_err(|e| format!("Gagal membuka gambar: {e}"))?;
    let fmt = match target {
        TargetFormat::Png => image::ImageFormat::Png,
        TargetFormat::Jpg => image::ImageFormat::Jpeg,
        TargetFormat::Webp => image::ImageFormat::WebP,
        TargetFormat::Ico => image::ImageFormat::Ico,
        _ => return Err("Format gambar tidak didukung.".to_string()),
    };

    if fmt == image::ImageFormat::Ico {
        let resized = if img.width() > 256 || img.height() > 256 {
            img.resize(256, 256, image::imageops::FilterType::Lanczos3)
        } else {
            img
        };
        resized
            .save_with_format(output, fmt)
            .map_err(|e| format!("Gagal menyimpan ICO: {e}"))
    } else if fmt == image::ImageFormat::Jpeg {
        img.to_rgb8()
            .save_with_format(output, fmt)
            .map_err(|e| format!("Gagal menyimpan JPG: {e}"))
    } else {
        img.save_with_format(output, fmt)
            .map_err(|e| format!("Gagal menyimpan gambar: {e}"))
    }
}

fn convert_excel_to_format(input: &Path, output: &Path, mode: &str) -> Result<(), String> {
    let abs_in = strip_verbatim_prefix(&fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf()));
    let abs_out_parent = output
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .unwrap_or_else(|| output.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
    let abs_out = strip_verbatim_prefix(&abs_out_parent.join(
        output
            .file_name()
            .ok_or_else(|| "Nama file output tidak valid".to_string())?,
    ));

    let vbs_path = std::env::temp_dir().join("vortex_excel_conv.vbs");
    let vbs = r#"On Error Resume Next
Dim mode, inPath, outPath, xl, wb
mode = WScript.Arguments(0)
inPath = WScript.Arguments(1)
outPath = WScript.Arguments(2)
Set xl = CreateObject("Excel.Application")
If Err.Number <> 0 Then WScript.Quit 2
xl.Visible = False
xl.DisplayAlerts = False
Set wb = xl.Workbooks.Open(inPath, 0, True)
If Err.Number <> 0 Or wb Is Nothing Then
    xl.Quit
    WScript.Quit 3
End If
If mode = "PDF" Then
    wb.ExportAsFixedFormat 0, outPath
ElseIf mode = "CSV" Then
    wb.SaveAs outPath, 6
ElseIf mode = "XLSX" Then
    wb.SaveAs outPath, 51
End If
Dim e
e = Err.Number
wb.Close False
xl.Quit
If e <> 0 Then WScript.Quit 4
"#;
    let _ = fs::write(&vbs_path, vbs);

    let mut cmd = Command::new("cscript.exe");
    cmd.args(["//Nologo", "//B", &vbs_path.to_string_lossy(), mode, &abs_in, &abs_out]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Ok(res) = cmd.output() {
        if res.status.success() && output.exists() {
            return Ok(());
        }
    }
    Err(format!("Gagal konversi Excel ke {mode}. Pastikan Microsoft Excel terinstall."))
}

fn convert_ppt_to_format(input: &Path, output: &Path, mode: &str) -> Result<(), String> {
    let abs_in = strip_verbatim_prefix(&fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf()));
    let abs_out_parent = output
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .unwrap_or_else(|| output.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
    let abs_out = strip_verbatim_prefix(&abs_out_parent.join(
        output
            .file_name()
            .ok_or_else(|| "Nama file output tidak valid".to_string())?,
    ));

    let vbs_path = std::env::temp_dir().join("vortex_ppt_conv.vbs");
    let vbs = r#"On Error Resume Next
Dim mode, inPath, outPath, pp, pres
mode = WScript.Arguments(0)
inPath = WScript.Arguments(1)
outPath = WScript.Arguments(2)
Set pp = CreateObject("PowerPoint.Application")
If Err.Number <> 0 Then WScript.Quit 2
Set pres = pp.Presentations.Open(inPath, -1, 0, 0)
If Err.Number <> 0 Or pres Is Nothing Then
    pp.Quit
    WScript.Quit 3
End If
If mode = "PDF" Then
    pres.SaveAs outPath, 32
ElseIf mode = "PPTX" Then
    pres.SaveAs outPath, 24
End If
Dim e
e = Err.Number
pres.Close
pp.Quit
If e <> 0 Then WScript.Quit 4
"#;
    let _ = fs::write(&vbs_path, vbs);

    let mut cmd = Command::new("cscript.exe");
    cmd.args(["//Nologo", "//B", &vbs_path.to_string_lossy(), mode, &abs_in, &abs_out]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Ok(res) = cmd.output() {
        if res.status.success() && output.exists() {
            return Ok(());
        }
    }
    Err(format!("Gagal konversi PowerPoint ke {mode}. Pastikan Microsoft PowerPoint terinstall."))
}

fn needs_external_image_decode(input: &Path) -> bool {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "heic" | "heif" | "tif" | "tiff" | "avif")
}

/// Decode HEIC/HEIF/TIFF/AVIF to PNG using Windows built-in WinRT BitmapDecoder
/// (uses Microsoft.HEIFImageExtension installed on Windows 10/11).
fn decode_image_via_winrt(input: &Path, out_png: &Path) -> Result<(), String> {
    let abs_in = fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    let abs_in_str = strip_verbatim_prefix(&abs_in);
    let abs_out_str = strip_verbatim_prefix(out_png);
    let _ = fs::remove_file(out_png);

    let ps_script = r#"
param([string]$InPath, [string]$OutPng)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$asTaskAction  = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' })[0]
Function Await($op, $type) {
    $t = $asTaskGeneric.MakeGenericMethod($type).Invoke($null, @($op))
    $t.Wait()
    return $t.Result
}
Function AwaitAction($op) {
    $t = $asTaskAction.Invoke($null, @($op))
    $t.Wait()
}
[Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.FileAccessMode, Windows.Storage, ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder, Windows.Graphics.Imaging, ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapEncoder, Windows.Graphics.Imaging, ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.SoftwareBitmap, Windows.Graphics.Imaging, ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType=WindowsRuntime] | Out-Null

$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($InPath)) ([Windows.Storage.StorageFile])
$inStream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($inStream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bmp = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$outStream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
$encoder = Await ([Windows.Graphics.Imaging.BitmapEncoder]::CreateAsync([Windows.Graphics.Imaging.BitmapEncoder]::PngEncoderId, $outStream)) ([Windows.Graphics.Imaging.BitmapEncoder])
$encoder.SetSoftwareBitmap($bmp)
AwaitAction ($encoder.FlushAsync())
$outStream.Seek(0)
$reader = New-Object System.IO.BinaryReader([System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($outStream))
$bytes = $reader.ReadBytes([int]$outStream.Size)
[System.IO.File]::WriteAllBytes($OutPng, $bytes)
$bmp.Dispose()
$inStream.Dispose()
$outStream.Dispose()
"#;

    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &format!(
            "& {{ {ps_script} }} -InPath '{}' -OutPng '{}'",
            abs_in_str.replace('\'', "''"),
            abs_out_str.replace('\'', "''")
        ),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let res = cmd
        .output()
        .map_err(|e| format!("Gagal menjalankan WinRT decoder: {e}"))?;

    if res.status.success() && out_png.exists() {
        return Ok(());
    }
    Err("Gagal decode gambar via Windows HEIF/WIC.".to_string())
}

fn convert_any_image(input: &Path, output: &Path, target: TargetFormat) -> Result<(), String> {
    if !needs_external_image_decode(input) {
        return convert_image(input, output, target);
    }
    let tmp_png = std::env::temp_dir().join(format!("vortex_imgdec_{}.png", std::process::id()));
    if decode_image_via_winrt(input, &tmp_png).is_ok() {
        let res = convert_image(&tmp_png, output, target);
        let _ = fs::remove_file(&tmp_png);
        return res;
    }
    // Fallback to ffmpeg if available
    if let Some(ffmpeg) = find_ffmpeg() {
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-y", "-i"])
            .arg(input)
            .arg(output);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(res) = cmd.output() {
            if res.status.success() && output.exists() {
                return Ok(());
            }
        }
    }
    Err("Gagal konversi gambar HEIC/HEIF. Pastikan HEIF Image Extensions atau ffmpeg terinstall.".to_string())
}

fn convert_any_image_to_pdf(input: &Path, output: &Path) -> Result<(), String> {
    if !needs_external_image_decode(input) {
        return convert_image_to_pdf(input, output);
    }
    let tmp_png = std::env::temp_dir().join(format!("vortex_imgpdf_{}.png", std::process::id()));
    decode_image_via_winrt(input, &tmp_png)?;
    let res = convert_image_to_pdf(&tmp_png, output);
    let _ = fs::remove_file(&tmp_png);
    res
}

fn convert_any_image_to_docx(input: &Path, output: &Path) -> Result<(), String> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Word's AddPicture natively supports PNG, JPG, BMP, GIF; convert other formats to temp PNG first
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif") {
        convert_word_to_format(input, output, "IMG2DOCX")
    } else {
        let tmp_png = std::env::temp_dir().join(format!("vortex_imgdocx_{}.png", std::process::id()));
        convert_any_image(input, &tmp_png, TargetFormat::Png)?;
        let res = convert_word_to_format(&tmp_png, output, "IMG2DOCX");
        let _ = fs::remove_file(&tmp_png);
        res
    }
}

fn find_ffmpeg() -> Option<PathBuf> {
    // 1. Next to vortex.exe
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("ffmpeg.exe");
            if local.exists() {
                return Some(local);
            }
        }
    }
    // 2. Common Windows locations
    let mut candidates = vec![
        PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe"),
        PathBuf::from(r"C:\Program Files\ffmpeg\bin\ffmpeg.exe"),
    ];
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(&local_app).join(r"Microsoft\WinGet\Links\ffmpeg.exe"));
    }
    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    // 3. System PATH
    let mut probe = Command::new("ffmpeg");
    probe.arg("-version").stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    probe.creation_flags(CREATE_NO_WINDOW);
    if probe.status().map(|s| s.success()).unwrap_or(false) {
        return Some(PathBuf::from("ffmpeg"));
    }
    None
}

fn convert_media_via_ffmpeg(input: &Path, output: &Path, target: TargetFormat) -> Result<(), String> {
    let ffmpeg = find_ffmpeg().ok_or_else(|| {
        "ffmpeg belum terinstall. Jalankan di terminal: winget install Gyan.FFmpeg".to_string()
    })?;

    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y").arg("-i").arg(input);

    match target {
        TargetFormat::Mp4 => {
            // H.264 + AAC + yuv420p + faststart: 100% compatible for iPhone MOV (HEVC) -> MP4
            cmd.args([
                "-c:v", "libx264",
                "-preset", "fast",
                "-crf", "23",
                "-pix_fmt", "yuv420p",
                "-c:a", "aac",
                "-b:a", "192k",
                "-movflags", "+faststart",
            ]);
        }
        TargetFormat::Mkv => {
            cmd.args(["-c:v", "libx264", "-preset", "fast", "-crf", "23", "-c:a", "aac"]);
        }
        TargetFormat::Webm => {
            cmd.args(["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-c:a", "libopus"]);
        }
        TargetFormat::Gif => {
            cmd.args([
                "-vf",
                "fps=12,scale=640:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse",
            ]);
        }
        TargetFormat::Mp3 => {
            cmd.args(["-vn", "-c:a", "libmp3lame", "-q:a", "2"]);
        }
        TargetFormat::Wav => {
            cmd.args(["-vn", "-c:a", "pcm_s16le"]);
        }
        TargetFormat::M4a => {
            cmd.args(["-vn", "-c:a", "aac", "-b:a", "192k"]);
        }
        TargetFormat::Flac => {
            cmd.args(["-vn", "-c:a", "flac"]);
        }
        TargetFormat::Ogg => {
            cmd.args(["-vn", "-c:a", "libvorbis", "-q:a", "5"]);
        }
        _ => return Err("Format media tujuan tidak didukung.".to_string()),
    }

    cmd.arg(output);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let res = cmd
        .output()
        .map_err(|e| format!("Gagal menjalankan ffmpeg: {e}"))?;

    if res.status.success() && output.exists() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&res.stderr);
    let last_line = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("ffmpeg gagal mengonversi file.");
    Err(format!("Gagal konversi media: {last_line}"))
}
