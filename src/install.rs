//! ISO import, payload extraction and game launch. Work: djultra64.

use crate::payload::{AUTOHIDE_CURSOR_PY, MANIFEST_JSON, PAYLOAD, PAYLOAD_VERSION};
use crate::settings::Settings;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub struct Runtime {
    pub status: String,
    pub progress: f32,
    pub busy: bool,
    pub game_running: bool,
    pub last_error: Option<String>,
}

#[derive(Clone)]
pub struct Shared {
    pub runtime: Arc<Mutex<Runtime>>,
    pub game_child: Arc<Mutex<Option<Child>>>,
    pub helper_child: Arc<Mutex<Option<Child>>>,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            runtime: Arc::new(Mutex::new(Runtime {
                status: "Ready".into(),
                ..Runtime::default()
            })),
            game_child: Arc::new(Mutex::new(None)),
            helper_child: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_status(&self, status: impl Into<String>, progress: f32) {
        if let Ok(mut r) = self.runtime.lock() {
            r.status = status.into();
            r.progress = progress;
        }
    }

    pub fn fail(&self, message: impl Into<String>) {
        let message = message.into();
        if let Ok(mut r) = self.runtime.lock() {
            r.last_error = Some(message.clone());
            r.busy = false;
            r.game_running = false;
            r.status = "Error".into();
        }
    }

    pub fn kill_children(&self) {
        if let Ok(mut guard) = self.game_child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
            *guard = None;
        }
        if let Ok(mut guard) = self.helper_child.lock() {
            if let Some(child) = guard.as_mut() {
                let _ = child.kill();
            }
            *guard = None;
        }
        if let Ok(mut r) = self.runtime.lock() {
            r.game_running = false;
            r.busy = false;
            r.status = "Ready".into();
        }
    }
}

#[derive(Clone)]
pub struct Paths {
    pub user_data: PathBuf,
    pub cache_root: PathBuf,
    pub payload: PathBuf,
    pub game_data: PathBuf,
    pub frontend: PathBuf,
    pub glyphs: PathBuf,
}

pub fn default_user_data() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())))
        .join("fnr3")
}

impl Paths {
    pub fn resolve(settings: &Settings) -> Self {
        let user_data = default_user_data();
        let cache_root = dirs::cache_dir()
            .unwrap_or_else(|| user_data.join("cache"))
            .join("fnr3");
        let payload = cache_root.join("rust-launcher-payload");
        let game_data = settings
            .game_data_root
            .clone()
            .unwrap_or_else(|| user_data.join("game-data"));
        let frontend = user_data.join("port-overrides");
        let glyphs = user_data.join("input-glyphs");
        Self {
            user_data,
            cache_root,
            payload,
            game_data,
            frontend,
            glyphs,
        }
    }
}

fn set_executable(path: &Path) -> Result<(), String> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Cannot chmod {}: {e}", path.display()))
}

pub fn extract_payload(paths: &Paths) -> Result<(), String> {
    fs::create_dir_all(&paths.payload).map_err(|e| format!("Cannot create payload dir: {e}"))?;
    let marker = paths.payload.join(".payload-version");
    let current = fs::read_to_string(&marker).unwrap_or_default();
    let files_present = PAYLOAD
        .iter()
        .all(|f| paths.payload.join(f.name).is_file())
        && paths.payload.join("fnr3-autohide-cursor.py").is_file();
    if current.trim() == PAYLOAD_VERSION && files_present {
        return Ok(());
    }

    for file in PAYLOAD {
        let target = paths.payload.join(file.name);
        let mut output =
            File::create(&target).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
        output
            .write_all(file.data)
            .map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
        drop(output);
        if file.executable {
            set_executable(&target)?;
        }
    }
    let helper = paths.payload.join("fnr3-autohide-cursor.py");
    fs::write(&helper, AUTOHIDE_CURSOR_PY)
        .map_err(|e| format!("Cannot write cursor helper: {e}"))?;
    fs::write(&marker, PAYLOAD_VERSION).map_err(|e| format!("Cannot write payload marker: {e}"))?;
    Ok(())
}

fn python_version() -> Result<(u32, u32), String> {
    let output = Command::new("python3")
        .arg("--version")
        .output()
        .map_err(|e| format!("Python 3.12+ is required but python3 could not run: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() < 2 || parts[0] != "Python" {
        return Err(format!("Cannot read Python version from '{text}'"));
    }
    let nums: Vec<u32> = parts[1]
        .split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect();
    if nums.len() < 2 {
        return Err(format!("Cannot read Python version from '{text}'"));
    }
    Ok((nums[0], nums[1]))
}

fn require_python() -> Result<(), String> {
    let (major, minor) = python_version()?;
    if major > 3 || (major == 3 && minor >= 12) {
        Ok(())
    } else {
        Err(format!(
            "Python 3.12+ is required; found {major}.{minor}. Update CachyOS or install a newer Python."
        ))
    }
}

fn sha256_file(path: &Path, progress: Option<&dyn Fn(f32)>) -> Result<String, String> {
    let total = fs::metadata(path)
        .map_err(|e| format!("Cannot stat {}: {e}", path.display()))?
        .len();
    let mut file = File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut read_total = 0u64;
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        read_total += n as u64;
        if let Some(cb) = progress {
            if total > 0 {
                cb(read_total as f32 / total as f32);
            }
        }
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn manifest() -> Result<Value, String> {
    serde_json::from_str(MANIFEST_JSON).map_err(|e| format!("Invalid embedded manifest: {e}"))
}

fn command_output(command: &mut Command, label: &str) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|e| format!("{label} could not start: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&output.stderr).to_string();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stdout).to_string();
    }
    let tail: String = text.chars().rev().take(2000).collect::<Vec<_>>().into_iter().rev().collect();
    Err(format!("{label} failed: {}", tail.trim()))
}

fn verify_game_data(paths: &Paths) -> Result<(), String> {
    let xex = paths.game_data.join("default.xex");
    if !xex.is_file() {
        return Err(format!("No default.xex in {}", paths.game_data.display()));
    }
    let expected = manifest()?["xex"]["sha256"]
        .as_str()
        .ok_or("Manifest has no XEX hash")?
        .to_string();
    let actual = sha256_file(&xex, None)?;
    if actual != expected {
        return Err("Unsupported game edition: default.xex hash differs".into());
    }
    Ok(())
}

fn prepare_assets(paths: &Paths) -> Result<(), String> {
    require_python()?;
    let frontend_done = paths.frontend.join("manifest.json").is_file();
    let glyph_done = paths.glyphs.join("manifest.json").is_file();
    if frontend_done && glyph_done {
        return Ok(());
    }
    fs::create_dir_all(&paths.user_data).map_err(|e| format!("Cannot create user data dir: {e}"))?;

    if !frontend_done {
        let mut cmd = Command::new("python3");
        cmd.arg(paths.payload.join("frontend_overrides.py"))
            .arg("--root")
            .arg(&paths.payload)
            .arg("--output")
            .arg(&paths.frontend)
            .arg("--game-data-root")
            .arg(&paths.game_data);
        command_output(&mut cmd, "Preparing native menus")?;
    }
    if !glyph_done {
        let mut cmd = Command::new("python3");
        cmd.arg(paths.payload.join("build_glyph_overrides.py"))
            .arg("--output")
            .arg(&paths.glyphs)
            .arg("--game-data-root")
            .arg(&paths.game_data);
        command_output(&mut cmd, "Preparing controller glyphs")?;
    }
    Ok(())
}

pub fn install_iso(
    iso: &Path,
    _settings: &Settings,
    paths: &Paths,
    shared: &Shared,
) -> Result<(), String> {
    require_python()?;
    extract_payload(paths)?;
    let manifest = manifest()?;
    let expected_iso = manifest["iso"]["sha256"]
        .as_str()
        .ok_or("Manifest has no ISO hash")?
        .to_string();
    let expected_size = manifest["iso"]["size"].as_u64().unwrap_or(0);

    if !iso.is_file() {
        return Err(format!("ISO not found: {}", iso.display()));
    }
    let actual_size = fs::metadata(iso)
        .map_err(|e| format!("Cannot stat ISO: {e}"))?
        .len();
    if expected_size > 0 && actual_size != expected_size {
        return Err(format!(
            "Unsupported ISO size: expected {expected_size} bytes, found {actual_size}"
        ));
    }

    shared.set_status("Verifying ISO (SHA-256)…", 0.0);
    let actual_iso = sha256_file(iso, Some(&|p| shared.set_status("Verifying ISO (SHA-256)…", p)))?;
    if actual_iso != expected_iso {
        return Err("Unsupported USA ISO: SHA-256 does not match the supported disc".into());
    }

    if paths.game_data.exists() {
        if verify_game_data(paths).is_ok() {
            shared.set_status("Game data already verified", 0.9);
        } else {
            return Err(format!(
                "Game data destination already exists and is not verified: {}. Choose a different folder or remove it manually.",
                paths.game_data.display()
            ));
        }
    } else {
        shared.set_status("Extracting ISO…", 0.0);
        if let Some(parent) = paths.game_data.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create game data parent: {e}"))?;
        }
        let mut cmd = Command::new(paths.payload.join("extract-xiso"));
        cmd.arg("-x").arg(iso).arg("-d").arg(&paths.game_data);
        command_output(&mut cmd, "ISO extraction")?;
        shared.set_status("Verifying extracted XEX…", 0.95);
        verify_game_data(paths)?;
    }

    shared.set_status("Preparing private assets…", 0.97);
    prepare_assets(paths)?;

    let installation = format!(
        "{{\n  \"schema\": 1,\n  \"game_data_root\": \"{}\",\n  \"iso_path\": \"{}\"\n}}\n",
        json_escape(&paths.game_data),
        json_escape(iso)
    );
    fs::write(paths.user_data.join("installation.json"), installation)
        .map_err(|e| format!("Cannot save installation record: {e}"))?;

    shared.set_status("Installation complete", 1.0);
    Ok(())
}

fn json_escape(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
}

fn session_name() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{secs}-{}", std::process::id())
}

pub fn launch_game(
    settings: Settings,
    paths: Paths,
    shared: Shared,
) -> Result<(), String> {
    require_python()?;
    extract_payload(&paths)?;
    verify_game_data(&paths)?;
    prepare_assets(&paths)?;

    if let Ok(mut r) = shared.runtime.lock() {
        r.busy = true;
        r.game_running = true;
        r.status = "Game running".into();
        r.last_error = None;
    }

    crate::hotkey::spawn_f12_watcher(shared.clone());

    let mut env_layers = std::env::var("VK_LOADER_LAYERS_DISABLE").unwrap_or_default();
    if settings.disable_renderdoc {
        if !env_layers.is_empty() && !env_layers.ends_with(',') {
            env_layers.push(',');
        }
        env_layers.push_str("VK_LAYER_RENDERDOC_Capture");
    }

    if settings.auto_hide_cursor {
        let helper = Command::new("python3")
            .arg(paths.payload.join("fnr3-autohide-cursor.py"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Cannot start cursor auto-hide helper: {e}"))?;
        *shared
            .helper_child
            .lock()
            .map_err(|_| "Helper lock poisoned".to_string())? = Some(helper);
    }

    let mut attempt = 0u32;
    loop {
        attempt += 1;
        crate::settings::force_safe_settings(&paths.user_data, crate::update::fps60_unlocked())?;
        let log_dir = paths
            .user_data
            .join("logs")
            .join(session_name())
            .join(format!("attempt-{attempt:02}"));
        fs::create_dir_all(&log_dir).map_err(|e| format!("Cannot create log dir: {e}"))?;
        let log_file = log_dir.join("runtime.log");
        File::create(&log_file).map_err(|e| format!("Cannot create runtime log: {e}"))?;

        let mut command = Command::new(paths.payload.join("fnr3"));
        command
            .current_dir(&paths.payload)
            .arg(format!("--game_data_root={}", paths.game_data.display()))
            .arg(format!("--user_data_root={}", paths.user_data.display()))
            .arg(format!("--cache_root={}", paths.cache_root.display()))
            .arg(format!("--fnr3_frontend_root={}", paths.frontend.display()))
            .arg(format!("--fnr3_glyph_root={}", paths.glyphs.display()))
            .arg(format!("--log_file={}", log_file.display()))
            .arg("--log_level=info")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if settings.force_x11 {
            command.env("SDL_VIDEODRIVER", "x11");
        }
        if settings.disable_renderdoc {
            command.env("VK_LOADER_LAYERS_DISABLE", &env_layers);
        }

        let child = command
            .spawn()
            .map_err(|e| format!("Cannot start the game: {e}"))?;
        *shared
            .game_child
            .lock()
            .map_err(|_| "Game lock poisoned".to_string())? = Some(child);

        let status = loop {
            let stop = shared
                .runtime
                .lock()
                .map(|r| !r.game_running)
                .unwrap_or(true);
            let mut guard = shared
                .game_child
                .lock()
                .map_err(|_| "Game lock poisoned".to_string())?;
            if let Some(child) = guard.as_mut() {
                if stop {
                    let _ = child.kill();
                }
                if let Some(status) = child
                    .try_wait()
                    .map_err(|e| format!("Cannot poll game process: {e}"))?
                {
                    *guard = None;
                    break status;
                }
            } else {
                break <std::process::ExitStatus as std::os::unix::process::ExitStatusExt>::from_raw(0);
            }
            std::thread::sleep(Duration::from_millis(200));
        };

        let exit_code = status.code().unwrap_or(0);
        if exit_code != 42 {
            break;
        }
        shared.set_status("Restarting game…", 0.0);
    }

    if let Ok(mut guard) = shared.helper_child.lock() {
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
        *guard = None;
    }
    if let Ok(mut r) = shared.runtime.lock() {
        r.busy = false;
        r.game_running = false;
        r.status = "Ready".into();
    }
    Ok(())
}
