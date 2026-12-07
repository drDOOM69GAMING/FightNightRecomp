//! Save backup / simple cheat helpers for FNR3. Work: djultra64.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct SaveFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
}

pub fn default_save_root() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())))
        .join("fnr3")
}

pub fn find_save_files() -> Vec<SaveFile> {
    let root = default_save_root();
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue; };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                // skip backup dirs; we want active save files only
                if name == "backups" { continue; }
                if path.components().count() < 20 { stack.push(path); }
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            // Skip obvious non-save artifacts
            if name.ends_with(".png") || name.ends_with(".bak") || name.starts_with('.') { continue; }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);

            // Include known names
            let known = name == "NIX" || name == "EA SPORTS FN 3" || name == "PROFILES";
            // Also include MC02 saves with unknown names (future-proof for other profiles/users)
            let mut is_mc02 = false;
            if !known {
                if let Ok(mut f) = fs::File::open(&path) {
                    use std::io::Read;
                    let mut magic = [0u8; 4];
                    if f.read_exact(&mut magic).is_ok() && &magic == b"MC02" {
                        is_mc02 = true;
                    }
                }
            }

            if known || is_mc02 {
                out.push(SaveFile { name, path, size });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.path.cmp(&b.path)));
    out
}

fn backup_path(path: &Path) -> Result<PathBuf, String> {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("save");
    let dir = path.parent().unwrap_or_else(|| Path::new(".")).join("backups");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create backup folder: {e}"))?;
    Ok(dir.join(format!("{name}.{ts}.bak")))
}

pub fn backup_file(path: &Path) -> Result<PathBuf, String> {
    let backup = backup_path(path)?;
    fs::copy(path, &backup).map_err(|e| format!("Could not back up save: {e}"))?;
    Ok(backup)
}

#[derive(Clone, Debug)]
pub struct BackupEntry {
    pub backup_path: PathBuf,
    pub _original_name: String,
    pub original_path: PathBuf,
}

pub fn list_backups() -> Vec<BackupEntry> {
    let mut out = Vec::new();
    for save in find_save_files() {
        let dir = save.path.parent().unwrap_or_else(|| Path::new(".")).join("backups");
        let Ok(entries) = fs::read_dir(&dir) else { continue; };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() { continue; }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue; };
            // Accept common backup names:
            //  - NIX.<timestamp>.bak
            //  - EA SPORTS FN 3.<timestamp>.bak
            //  - NIX / EA SPORTS FN 3 / PROFILES (manual copy placed in backups/)
            let is_exact = name == save.name;
            let is_timestamp_bak = name.starts_with(&format!("{}.", save.name)) && name.ends_with(".bak");
            if !is_exact && !is_timestamp_bak {
                continue;
            }
            out.push(BackupEntry {
                backup_path: p,
                _original_name: save.name.clone(),
                original_path: save.path.clone(),
            });
        }
    }
    out.sort_by(|a, b| b.backup_path.cmp(&a.backup_path));
    out
}

pub fn restore_backup(entry: &BackupEntry) -> Result<(), String> {
    // Safety: make a pre-restore copy of the current file so a bad restore can be undone.
    if entry.original_path.exists() {
        let _ = backup_file(&entry.original_path);
    }
    fs::copy(&entry.backup_path, &entry.original_path)
        .map_err(|e| format!("Could not restore backup: {e}"))?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct CheatResult {
    pub backup: PathBuf,
    pub changed_fields: usize,
    pub boxers_touched: usize,
}

#[derive(Clone, Debug)]
pub struct MoneyCheatResult {
    pub backup: PathBuf,
    pub old_value: u32,
    pub new_value: u32,
    pub offset: usize,
}

#[derive(Clone, Debug)]
pub struct SaveDiff {
    pub offset: usize,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

pub fn snapshot_save(path: &Path) -> Result<PathBuf, String> {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("save");
    let dir = path.parent().unwrap_or_else(|| Path::new(".")).join("backups").join("snapshots");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create snapshot folder: {e}"))?;
    let out = dir.join(format!("{name}.snapshot.{ts}"));
    fs::copy(path, &out).map_err(|e| format!("Could not snapshot save: {e}"))?;
    Ok(out)
}

pub fn list_snapshots_for(save: &Path) -> Vec<PathBuf> {
    let name = save.file_name().and_then(|n| n.to_str()).unwrap_or("save");
    let dir = save.parent().unwrap_or_else(|| Path::new(".")).join("backups").join("snapshots");
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else { return out; };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() { continue; }
        let Some(n) = p.file_name().and_then(|s| s.to_str()) else { continue; };
        if n.starts_with(&format!("{name}.snapshot.")) {
            out.push(p);
        }
    }
    out.sort_by(|a,b| b.cmp(a));
    out
}

pub fn diff_snapshot(snapshot: &Path, current: &Path, max_regions: usize) -> Result<Vec<SaveDiff>, String> {
    let a = fs::read(snapshot).map_err(|e| format!("Could not read snapshot: {e}"))?;
    let b = fs::read(current).map_err(|e| format!("Could not read save: {e}"))?;
    let n = a.len().min(b.len());
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        if a[i] == b[i] { i += 1; continue; }
        let start = i;
        let mut end = i + 1;
        // merge small gaps
        while end < n {
            if a[end] != b[end] { end += 1; continue; }
            // lookahead for another diff within 8 bytes
            let mut j = end;
            let mut same = 0;
            while j < n && same < 8 && a[j] == b[j] { j += 1; same += 1; }
            if j < n && a[j] != b[j] { end = j + 1; continue; }
            break;
        }
        let before = a[start..end].to_vec();
        let after = b[start..end].to_vec();
        out.push(SaveDiff { offset: start, before, after });
        if out.len() >= max_regions { break; }
        i = end;
    }
    if a.len() != b.len() && out.len() < max_regions {
        out.push(SaveDiff { offset: n, before: a[n..].to_vec(), after: b[n..].to_vec() });
    }
    Ok(out)
}

pub fn find_u32_values(data: &[u8], value: u32) -> Vec<usize> {
    let mut out = Vec::new();
    let be = value.to_be_bytes();
    let le = value.to_le_bytes();
    for i in 0..data.len().saturating_sub(3) {
        if data[i..i+4] == be || data[i..i+4] == le { out.push(i); }
    }
    out
}

fn looks_like_xbox_profile_save(path: &Path, data: &[u8]) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "EA SPORTS FN 3" { return true; }
    // Profile saves are small MC02 containers (observed 4364 bytes). Career saves are larger (observed 14348).
    data.len() < 8000
}

fn is_mc02_container(data: &[u8]) -> bool {
    data.len() >= 0x1c && &data[0..4] == b"MC02"
}

fn ea_checksum(buf: &[u8], mut sum: u32) -> u32 {
    for &b in buf {
        sum = ((sum << 1) | (sum >> 31)).wrapping_add(b as u32);
    }
    sum
}

fn write_be_u32(data: &mut [u8], off: usize, value: u32) {
    data[off..off + 4].copy_from_slice(&value.to_be_bytes());
}

fn mc02_rehash(data: &mut [u8]) -> Result<(), String> {
    if !is_mc02_container(data) {
        return Ok(());
    }
    let c0 = u32::from_be_bytes([data[0x08], data[0x09], data[0x0a], data[0x0b]]) as usize;
    let c1 = u32::from_be_bytes([data[0x0c], data[0x0d], data[0x0e], data[0x0f]]) as usize;
    let base: usize = 0x1c;
    let end = base.checked_add(c0).and_then(|v| v.checked_add(c1)).ok_or("MC02 size overflow")?;
    if end > data.len() {
        return Err(format!("MC02 container is truncated (needs {end} bytes, has {}).", data.len()));
    }
    let sum2 = ea_checksum(&data[base + c0..base + c0 + c1], 0);
    let sum1 = ea_checksum(&data[base..base + c0], 0x7FFFFFFF).wrapping_add(sum2 ^ 0x7FFFFFFF);
    write_be_u32(data, 0x10, sum1);
    write_be_u32(data, 0x14, sum2);
    write_be_u32(data, 0x18, sum1 ^ sum2);
    Ok(())
}

pub fn max_career_money(path: &Path) -> Result<MoneyCheatResult, String> {
    let mut data = fs::read(path).map_err(|e| format!("Could not read save file: {e}"))?;
    let is_mc02 = is_mc02_container(&data);
    let backup = backup_file(path)?;

    let new_value: u32 = 999_999_999; // 0x3B9AC9FF

    if is_mc02 {
        // Confirmed from real Xbox 360 FNR3 before/after (XBOX CON save, MC02 career payload):
        // money changed at 0x1A8 (BE u32) when maxed in save editor. This was on a 14348-byte
        // career MC02 save (boxer name was "NIX" in that case), but the offset is in the fixed
        // MC02 payload layout, not the boxer-name field.
        //
        // EA SPORTS FN 3 profile save (small MC02) shows a plausible money value at 0x168.
        // We pick candidates by save shape/name, then only patch if the current value looks plausible.
        let is_profile = looks_like_xbox_profile_save(path, &data);
        let candidates: &[usize] = if is_profile {
            &[0x168, 0x1A8, 0x170]
        } else {
            &[0x1A8, 0x168, 0x170]
        };

        let mut chosen: Option<(usize, u32)> = None;
        for &off in candidates {
            if off + 4 > data.len() { continue; }
            let v = u32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            // plausible career/profile money range
            if (0..=200_000_000).contains(&v) {
                chosen = Some((off, v));
                break;
            }
        }
        let Some((off, old_value)) = chosen else {
            return Err(format!(
                "Could not safely locate Xbox MC02 money in {}. No changes were made (backup: {}). Use the Save Diff tool (snapshot before/after an in-game money change) and send the diff.",
                path.display(), backup.display()
            ));
        };
        data[off..off + 4].copy_from_slice(&new_value.to_be_bytes());
        mc02_rehash(&mut data).map_err(|e| format!("Could not rehash MC02 save: {e} (no changes were made)"))?;
        fs::write(path, &data).map_err(|e| format!("Could not write updated save: {e}"))?;
        return Ok(MoneyCheatResult { backup, old_value, new_value, offset: off });
    }

    // PS3/RPCS3 raw PROFILES offset is confirmed by the user-provided save: 0x170.
    let off = 0x170usize;
    if off + 4 > data.len() {
        return Err("Save file is too small for the PS3 money offset (0x170).".into());
    }
    let old_value = u32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
    data[off..off + 4].copy_from_slice(&new_value.to_be_bytes());

    fs::write(path, &data).map_err(|e| format!("Could not write updated save: {e}"))?;

    Ok(MoneyCheatResult { backup, old_value, new_value, offset: off })
}
