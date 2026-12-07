//! Simple GitHub release update check/install for the launcher. Work: djultra64.

use serde::Deserialize;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = "drDOOM69GAMING/FightNightRecomp";
pub const ASSET_NAME: &str = "FNR3-Launcher-CachyOS-x86_64";
const FPS60_MARKER_ASSET: &str = "60fps-fixed.marker";
const FPS60_MARKER_TEXT: &str = "[fnr3-60fps-fixed]";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub tag: String,
    pub _name: String,
    pub url: String,
    pub download_url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let t = tag.trim().trim_start_matches('v');
    let mut parts = t.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest_tag: &str, current: &str) -> bool {
    match (parse_version(latest_tag), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => latest_tag.trim().trim_start_matches('v') != current.trim().trim_start_matches('v'),
    }
}

fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(|| std::env::temp_dir()).join("fnr3")
}

fn fps60_cache_path() -> PathBuf {
    cache_dir().join("60fps-unlocked.flag")
}

pub fn fps60_unlocked() -> bool {
    // Manual local override for testing/advanced users.
    if std::env::var("FNR3_UNLOCK_60FPS").ok().as_deref() == Some("1") {
        return true;
    }
    fps60_cache_path().is_file()
}

fn set_fps60_unlocked(unlocked: bool) {
    let path = fps60_cache_path();
    if unlocked {
        let _ = fs::create_dir_all(cache_dir());
        let _ = fs::write(&path, "unlocked\n");
    } else {
        let _ = fs::remove_file(&path);
    }
}

fn release_unlocks_60fps(release: &Release) -> bool {
    if release.assets.iter().any(|a| a.name == FPS60_MARKER_ASSET) {
        return true;
    }
    let body = release.body.as_deref().unwrap_or("").to_lowercase();
    body.contains(&FPS60_MARKER_TEXT.to_lowercase())
}

pub fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let output = Command::new("curl")
        .args(["-fsSL", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: FNR3-Launcher", &api])
        .output()
        .map_err(|e| format!("Could not check for updates (curl failed to start): {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Could not check for updates: {}", err.trim()));
    }
    let release: Release = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Could not read update info: {e}"))?;

    // Unlock 60 FPS only when the main release explicitly marks it fixed.
    set_fps60_unlocked(release_unlocks_60fps(&release));

    let current = env!("CARGO_PKG_VERSION");
    if !is_newer(&release.tag_name, current) {
        return Ok(None);
    }
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == ASSET_NAME)
        .ok_or_else(|| format!("Update found ({}), but no Linux launcher asset was attached.", release.tag_name))?;
    Ok(Some(UpdateInfo {
        tag: release.tag_name.clone(),
        _name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        url: release.html_url,
        download_url: asset.browser_download_url.clone(),
    }))
}

pub fn current_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Could not find current launcher path: {e}"))
}

pub fn download_update(info: &UpdateInfo, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create update folder: {e}"))?;
    }
    let tmp = dest.with_extension("download");
    let output = Command::new("curl")
        .args(["-fL", "--retry", "3", "-o"])
        .arg(&tmp)
        .arg(&info.download_url)
        .output()
        .map_err(|e| format!("Could not download update (curl failed to start): {e}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Could not download update: {}", err.trim()));
    }
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Could not mark update as executable: {e}"))?;
    fs::rename(&tmp, dest).map_err(|e| format!("Could not save update: {e}"))?;
    Ok(())
}

pub fn apply_update(new_binary: &Path) -> Result<(), String> {
    let exe = current_exe()?;
    let exe_dir = exe.parent().ok_or("Could not find launcher folder")?;
    let script = exe_dir.join(".fnr3-update-apply.sh");
    let backup = exe.with_extension("old");
    let script_body = format!(
        "#!/usr/bin/env bash\nset -euo pipefail\nsleep 1\ncp --preserve=mode '{new}' '{exe}'\nchmod +x '{exe}'\nrm -f '{backup}' '{script}'\nexec '{exe}'\n",
        new = new_binary.display(),
        exe = exe.display(),
        backup = backup.display(),
        script = script.display(),
    );
    fs::write(&script, script_body).map_err(|e| format!("Could not prepare update script: {e}"))?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Could not prepare update script: {e}"))?;
    // Keep a backup of the current binary in case replacement fails.
    let _ = fs::copy(&exe, &backup);
    Command::new("bash")
        .arg(&script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start update: {e}"))?;
    Ok(())
}
