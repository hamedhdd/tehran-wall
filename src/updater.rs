use crate::config::{Config, PortablePaths};
use serde::Deserialize;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use std::process::Command;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug)]
pub enum UpdateOutcome {
    UpToDate,
    ThemeUpdated(String),
    AppUpdated(String),
}

#[derive(Deserialize)]
struct CommitInfo {
    sha: String,
}

#[derive(Deserialize)]
struct ReleaseInfo {
    tag_name: String,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let maj = parts.next()?.parse().ok()?;
    let min = parts.next()?.parse().ok()?;
    let pat = parts.next()?.split('-').next()?.parse().ok()?;
    Some((maj, min, pat))
}

fn is_newer_version(remote_tag: &str, local_ver: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(local_ver)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

pub fn check_and_apply_updates(
    cfg: &mut Config,
    paths: &PortablePaths,
) -> Result<UpdateOutcome, String> {
    let repo = cfg.github_repo.trim();
    if repo.is_empty() || !repo.contains('/') {
        return Err("Invalid github_repo in config.json".to_string());
    }

    // 1. Check portable app release update first (ZIP containing tehran-wall.exe, or direct .exe)
    if let Ok(Some(new_tag)) = try_update_portable_app(repo, &paths.exe_path) {
        return Ok(UpdateOutcome::AppUpdated(new_tag));
    }

    // 2. Check theme update from GitHub branch
    if let Some(new_sha) = try_update_theme(repo, &cfg.theme_branch, cfg.theme_sha.as_deref(), &paths.theme_dir)? {
        cfg.theme_sha = Some(new_sha.clone());
        let _ = cfg.save(&paths.config_path);
        return Ok(UpdateOutcome::ThemeUpdated(new_sha));
    }

    Ok(UpdateOutcome::UpToDate)
}

fn try_update_theme(
    repo: &str,
    branch: &str,
    current_sha: Option<&str>,
    theme_dir: &Path,
) -> Result<Option<String>, String> {
    let api_url = format!("https://api.github.com/repos/{repo}/commits/{branch}");
    let commit: CommitInfo = ureq::get(&api_url)
        .set("User-Agent", &format!("tehran-wall/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub commit check failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Invalid commit JSON: {e}"))?;

    if current_sha == Some(commit.sha.as_str()) {
        return Ok(None);
    }

    let zip_url = format!("https://github.com/{repo}/archive/refs/heads/{branch}.zip");
    let resp = ureq::get(&zip_url)
        .set("User-Agent", &format!("tehran-wall/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("Theme download failed: {e}"))?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(32 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading theme zip: {e}"))?;

    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid theme zip: {e}"))?;

    let stage_dir = theme_dir.with_file_name("theme.tmp");
    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir).map_err(|e| e.to_string())?;

    let mut extracted_any = false;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        // Archive entries look like "<repo>-<branch>/theme/index.html"
        if let Some(pos) = name.find("/theme/") {
            let rel = &name[pos + "/theme/".len()..];
            if rel.is_empty() || entry.is_dir() {
                continue;
            }
            let out_path = stage_dir.join(rel);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out_file = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
            extracted_any = true;
        }
    }

    if !extracted_any {
        let _ = fs::remove_dir_all(&stage_dir);
        return Ok(None);
    }

    let backup_dir = theme_dir.with_file_name("theme.bak");
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    if theme_dir.exists() {
        fs::rename(theme_dir, &backup_dir).map_err(|e| e.to_string())?;
    }
    if let Err(e) = fs::rename(&stage_dir, theme_dir) {
        if backup_dir.exists() {
            let _ = fs::rename(&backup_dir, theme_dir);
        }
        return Err(e.to_string());
    }
    let _ = fs::remove_dir_all(&backup_dir);

    Ok(Some(commit.sha))
}

fn try_update_portable_app(repo: &str, exe_path: &Path) -> Result<Option<String>, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let release: ReleaseInfo = ureq::get(&url)
        .set("User-Agent", &format!("tehran-wall/{CURRENT_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Release check failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Invalid release JSON: {e}"))?;

    if !is_newer_version(&release.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    let asset = release
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            (n.contains("portable") && n.ends_with(".zip")) || n == "tehran-wall.exe"
        })
        .ok_or_else(|| "No portable release asset found".to_string())?;

    let resp = ureq::get(&asset.browser_download_url)
        .set("User-Agent", &format!("tehran-wall/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| format!("Asset download failed: {e}"))?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading update asset: {e}"))?;

    let staged_exe = exe_path.with_file_name("tehran-wall.exe.new");
    if asset.name.to_ascii_lowercase().ends_with(".zip") {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("Invalid portable zip: {e}"))?;
        let mut found = false;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let n = entry.name().replace('\\', "/");
            if n.ends_with("tehran-wall.exe") && !entry.is_dir() {
                let mut out_f = fs::File::create(&staged_exe).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out_f).map_err(|e| e.to_string())?;
                found = true;
                break;
            }
        }
        if !found {
            return Err("tehran-wall.exe not found inside portable zip".to_string());
        }
    } else {
        fs::write(&staged_exe, bytes).map_err(|e| e.to_string())?;
    }

    launch_portable_swapper(std::process::id(), exe_path, &staged_exe)?;
    Ok(Some(release.tag_name))
}

fn launch_portable_swapper(pid: u32, exe_path: &Path, staged_exe: &Path) -> Result<(), String> {
    let script = r#"
$pidWait = [int]$env:TW_PID
$target = $env:TW_TARGET
$staged = $env:TW_STAGED
for ($i = 0; $i -lt 40; $i++) {
    if (-not (Get-Process -Id $pidWait -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 250
}
Move-Item -LiteralPath $staged -Destination $target -Force
Start-Process -FilePath $target
"#;
    Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .env("TW_PID", pid.to_string())
        .env("TW_TARGET", exe_path)
        .env("TW_STAGED", staged_exe)
        .spawn()
        .map_err(|e| format!("Failed launching updater: {e}"))?;
    Ok(())
}
