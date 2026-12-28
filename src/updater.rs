use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_API_LATEST: &str = "https://api.github.com/repos/FnZsML/vortex/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    parse_semver(remote) > parse_semver(current)
}

/// Check GitHub Releases (`FnZsML/vortex`) for a newer version containing `vortex.exe`.
pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-sL",
        "--max-time",
        "10",
        "-H",
        "User-Agent: Vortex-Updater",
        "-H",
        "Accept: application/vnd.github+json",
        GITHUB_API_LATEST,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Gagal menjalankan curl: {e}"))?;
    if !out.status.success() {
        return Err("Gagal menghubungi GitHub untuk cek update.".to_string());
    }

    let body = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "Belum ada rilis di GitHub.".to_string())?;

    let Some(tag) = val.get("tag_name").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let clean_ver = tag.trim().trim_start_matches(['v', 'V']).to_string();
    if !is_newer(&clean_ver, APP_VERSION) {
        return Ok(None);
    }

    let assets = val
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Rilis ditemukan tapi tidak ada file asset.".to_string())?;

    let download_url = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .map(|n| n.eq_ignore_ascii_case("vortex.exe"))
                .unwrap_or(false)
        })
        .and_then(|a| a.get("browser_download_url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "File vortex.exe tidak ditemukan di rilis terbaru.".to_string())?;

    Ok(Some(UpdateInfo {
        version: clean_ver,
        download_url,
    }))
}

/// Download the new `vortex.exe` and launch a small elevated updater script to replace & restart.
pub fn download_and_apply_update(info: &UpdateInfo) -> Result<(), String> {
    let tmp_exe = std::env::temp_dir().join("vortex_update_new.exe");
    let _ = fs::remove_file(&tmp_exe);

    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-sL",
        "--max-time",
        "120",
        "-o",
        &tmp_exe.to_string_lossy(),
        &info.download_url,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let res = cmd
        .output()
        .map_err(|e| format!("Gagal mengunduh update: {e}"))?;
    let size = fs::metadata(&tmp_exe).map(|m| m.len()).unwrap_or(0);
    if !res.status.success() || size < 100_000 {
        let _ = fs::remove_file(&tmp_exe);
        return Err("Download update gagal atau file tidak lengkap.".to_string());
    }

    let current_exe = std::env::current_exe().unwrap_or_else(|_| {
        PathBuf::from(r"C:\Program Files\Vortex\vortex.exe")
    });
    let ps_path = std::env::temp_dir().join("vortex_apply_update.ps1");
    let script = format!(
        r#"Start-Sleep -Milliseconds 500
Stop-Process -Name 'vortex' -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400
Copy-Item -Path '{}' -Destination '{}' -Force
Remove-Item -Path '{}' -Force -ErrorAction SilentlyContinue
Start-Process -FilePath 'explorer.exe' -ArgumentList '{}'
"#,
        tmp_exe.to_string_lossy().replace('\'', "''"),
        current_exe.to_string_lossy().replace('\'', "''"),
        tmp_exe.to_string_lossy().replace('\'', "''"),
        current_exe.to_string_lossy().replace('\'', "''"),
    );
    fs::write(&ps_path, script).map_err(|e| format!("Gagal membuat script updater: {e}"))?;

    // Launch elevated PowerShell so replacing C:\Program Files\Vortex\vortex.exe succeeds
    let mut ps = Command::new("powershell");
    ps.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &format!(
            "Start-Process -FilePath 'powershell' -ArgumentList '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"' -Verb RunAs",
            ps_path.to_string_lossy()
        ),
    ]);
    #[cfg(windows)]
    ps.creation_flags(CREATE_NO_WINDOW);

    ps.spawn()
        .map_err(|e| format!("Gagal menjalankan updater: {e}"))?;
    Ok(())
}
