use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const CONTENT_FILENAME: &str = "content.txt";
const SETTINGS_FILENAME: &str = "settings.json";
const PORTABLE_DIR_NAME: &str = "scrawl-data";
const NORMAL_DIR_NAME: &str = ".scrawl";
const LEGACY_DIR_NAME: &str = ".fromscratch";
const MIN_FONT_SIZE: f64 = 0.5;
const MAX_FONT_SIZE: f64 = 2.5;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn default_font_size() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageError {
    pub code: String,
    pub message: String,
    pub path: Option<String>,
}

impl StorageError {
    pub fn from_io(code: impl Into<String>, path: &Path, err: io::Error) -> Self {
        Self {
            code: code.into(),
            message: err.to_string(),
            path: Some(path.display().to_string()),
        }
    }

    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        path: Option<&Path>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            path: path.map(|p| p.display().to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    #[serde(default)]
    pub light_theme: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            font_size: default_font_size(),
            light_theme: false,
            extra: serde_json::Map::new(),
        }
    }
}

impl AppSettings {
    pub fn normalize(&mut self) {
        if !self.font_size.is_finite() {
            self.font_size = default_font_size();
        } else {
            self.font_size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentLoadResult {
    pub content: Option<String>,
    pub migrated_from_legacy: bool,
    pub data_dir: String,
    pub portable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsLoadResult {
    pub settings: AppSettings,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePaths {
    pub data_dir: PathBuf,
    pub legacy_dir: Option<PathBuf>,
    pub portable: bool,
}

impl StoragePaths {
    pub fn from_environment() -> Self {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let cwd = std::env::current_dir().ok();
        let home_dir = dirs::home_dir();

        Self::resolve(&args, exe_dir.as_deref(), cwd.as_deref(), home_dir.as_deref())
    }

    pub fn resolve(
        args: &[String],
        exe_dir: Option<&Path>,
        cwd: Option<&Path>,
        home_dir: Option<&Path>,
    ) -> Self {
        if let Some(custom_or_default) = parse_portable_arg(args) {
            let data_dir = match custom_or_default {
                Some(raw_path) => {
                    let path = PathBuf::from(raw_path);
                    if path.is_absolute() {
                        path
                    } else if let Some(base) = cwd {
                        base.join(path)
                    } else {
                        path
                    }
                }
                None => exe_dir
                    .map(|d| d.join(PORTABLE_DIR_NAME))
                    .unwrap_or_else(|| PathBuf::from(PORTABLE_DIR_NAME)),
            };

            return Self {
                data_dir,
                legacy_dir: None,
                portable: true,
            };
        }

        let base_home = home_dir
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        Self {
            data_dir: base_home.join(NORMAL_DIR_NAME),
            legacy_dir: Some(base_home.join(LEGACY_DIR_NAME)),
            portable: false,
        }
    }

    pub fn content_path(&self) -> PathBuf {
        self.data_dir.join(CONTENT_FILENAME)
    }

    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join(SETTINGS_FILENAME)
    }

    pub fn legacy_content_path(&self) -> Option<PathBuf> {
        self.legacy_dir.as_ref().map(|dir| dir.join(CONTENT_FILENAME))
    }
}

/// Parses `--portable`, `--portable <DIR>`, or `--portable=<DIR>`.
/// Returns `None` if `--portable` was not passed, `Some(None)` for default portable dir,
/// and `Some(Some(dir))` for an explicit caller-supplied directory.
fn parse_portable_arg(args: &[String]) -> Option<Option<String>> {
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--portable" {
            if let Some(next) = args.get(i + 1) {
                if !next.is_empty() && !next.starts_with('-') {
                    return Some(Some(next.clone()));
                }
            }
            return Some(None);
        }
        if let Some(value) = arg.strip_prefix("--portable=") {
            if value.is_empty() {
                return Some(None);
            }
            return Some(Some(value.to_string()));
        }
        i += 1;
    }
    None
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), StorageError> {
    let parent = path.parent().ok_or_else(|| {
        StorageError::new("INVALID_PATH", "Target file has no parent directory", Some(path))
    })?;

    fs::create_dir_all(parent).map_err(|e| StorageError::from_io("CREATE_DIR_FAILED", parent, e))?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("scrawl");
    let pid = std::process::id();

    let (mut tmp_file, tmp_path) = loop {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (file, candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(StorageError::from_io("TEMP_CREATE_FAILED", &candidate, e)),
        }
    };

    let write_res = tmp_file
        .write_all(data)
        .and_then(|_| tmp_file.sync_all());

    // Explicitly close handle before renaming (required on Windows).
    drop(tmp_file);

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(StorageError::from_io("WRITE_FAILED", path, e));
    }

    if let Err(e) = rename_with_retry(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(StorageError::from_io("RENAME_FAILED", path, e));
    }

    Ok(())
}

fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let max_attempts = if cfg!(windows) { 5 } else { 1 };
    let mut last_err = None;

    for attempt in 0..max_attempts {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e)
                if cfg!(windows)
                    && attempt + 1 < max_attempts
                    && matches!(
                        e.kind(),
                        io::ErrorKind::PermissionDenied | io::ErrorKind::AlreadyExists
                    ) =>
            {
                last_err = Some(e);
                thread::sleep(Duration::from_millis(15 * (attempt as u64 + 1)));
            }
            Err(e) => return Err(e),
        }
    }

    Err(last_err.unwrap_or_else(|| io::Error::other("Failed to replace target file")))
}

pub fn load_content(paths: &StoragePaths) -> Result<ContentLoadResult, StorageError> {
    let content_path = paths.content_path();

    match fs::read_to_string(&content_path) {
        Ok(text) => Ok(ContentLoadResult {
            content: Some(text),
            migrated_from_legacy: false,
            data_dir: paths.data_dir.display().to_string(),
            portable: paths.portable,
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if let Some(legacy_path) = paths.legacy_content_path() {
                match fs::read_to_string(&legacy_path) {
                    Ok(legacy_text) => {
                        atomic_write(&content_path, legacy_text.as_bytes())?;
                        return Ok(ContentLoadResult {
                            content: Some(legacy_text),
                            migrated_from_legacy: true,
                            data_dir: paths.data_dir.display().to_string(),
                            portable: paths.portable,
                        });
                    }
                    Err(legacy_err) if legacy_err.kind() == io::ErrorKind::NotFound => {}
                    Err(legacy_err) => {
                        return Err(StorageError::from_io(
                            "LEGACY_READ_FAILED",
                            &legacy_path,
                            legacy_err,
                        ));
                    }
                }
            }

            Ok(ContentLoadResult {
                content: None,
                migrated_from_legacy: false,
                data_dir: paths.data_dir.display().to_string(),
                portable: paths.portable,
            })
        }
        Err(e) => Err(StorageError::from_io("READ_FAILED", &content_path, e)),
    }
}

pub fn save_content(paths: &StoragePaths, content: &str) -> Result<(), StorageError> {
    atomic_write(&paths.content_path(), content.as_bytes())
}

pub fn load_settings(paths: &StoragePaths) -> Result<SettingsLoadResult, StorageError> {
    let settings_path = paths.settings_path();

    match fs::read_to_string(&settings_path) {
        Ok(raw) => match serde_json::from_str::<AppSettings>(&raw) {
            Ok(mut settings) => {
                settings.normalize();
                Ok(SettingsLoadResult {
                    settings,
                    warning: None,
                })
            }
            Err(parse_err) => Ok(SettingsLoadResult {
                settings: AppSettings::default(),
                warning: Some(format!(
                    "Settings file at {} was invalid JSON ({parse_err}); using defaults.",
                    settings_path.display()
                )),
            }),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(SettingsLoadResult {
            settings: AppSettings::default(),
            warning: None,
        }),
        Err(e) => Err(StorageError::from_io("SETTINGS_READ_FAILED", &settings_path, e)),
    }
}

pub fn save_settings(
    paths: &StoragePaths,
    mut settings: AppSettings,
) -> Result<AppSettings, StorageError> {
    settings.normalize();

    let settings_path = paths.settings_path();

    // Preserve unknown keys already present in settings.json so newer fields are not clobbered.
    if settings.extra.is_empty() {
        if let Ok(raw) = fs::read_to_string(&settings_path) {
            if let Ok(existing) = serde_json::from_str::<AppSettings>(&raw) {
                settings.extra = existing.extra;
            }
        }
    }

    let mut serialized = serde_json::to_string_pretty(&settings).map_err(|e| {
        StorageError::new("SETTINGS_SERIALIZE_FAILED", e.to_string(), Some(&settings_path))
    })?;
    serialized.push('\n');

    atomic_write(&settings_path, serialized.as_bytes())?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "scrawl-test-{label}-{}-{nanos}-{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn resolves_normal_and_portable_paths() {
        let exe_dir = Path::new("/app/bin");
        let cwd = Path::new("/work");
        let home = Path::new("/users/alice");

        let normal = StoragePaths::resolve(&[], Some(exe_dir), Some(cwd), Some(home));
        assert!(!normal.portable);
        assert_eq!(normal.data_dir, home.join(".scrawl"));
        assert_eq!(normal.legacy_dir, Some(home.join(".fromscratch")));

        let default_portable = StoragePaths::resolve(
            &["--portable".into()],
            Some(exe_dir),
            Some(cwd),
            Some(home),
        );
        assert!(default_portable.portable);
        assert_eq!(default_portable.data_dir, exe_dir.join("scrawl-data"));
        assert_eq!(default_portable.legacy_dir, None);

        let custom_relative = StoragePaths::resolve(
            &["--portable".into(), "notes-data".into()],
            Some(exe_dir),
            Some(cwd),
            Some(home),
        );
        assert!(custom_relative.portable);
        assert_eq!(custom_relative.data_dir, cwd.join("notes-data"));

        let custom_equals = StoragePaths::resolve(
            &["--portable=my-data".into()],
            Some(exe_dir),
            Some(cwd),
            Some(home),
        );
        assert!(custom_equals.portable);
        assert_eq!(custom_equals.data_dir, cwd.join("my-data"));
    }

    #[test]
    fn distinguishes_missing_and_empty_content_files() {
        let root = TestDir::new("missing-empty");
        let paths = StoragePaths {
            data_dir: root.path.join(".scrawl"),
            legacy_dir: Some(root.path.join(".fromscratch")),
            portable: false,
        };

        let missing = load_content(&paths).unwrap();
        assert_eq!(missing.content, None);
        assert!(!missing.migrated_from_legacy);

        save_content(&paths, "").unwrap();
        let empty = load_content(&paths).unwrap();
        assert_eq!(empty.content, Some(String::new()));
        assert!(!empty.migrated_from_legacy);
    }

    #[test]
    fn migrates_legacy_content_without_deleting_original_or_overwriting_existing() {
        let root = TestDir::new("legacy-migration");
        let legacy_dir = root.path.join(".fromscratch");
        fs::create_dir_all(&legacy_dir).unwrap();
        fs::write(legacy_dir.join("content.txt"), "legacy notes").unwrap();

        let paths = StoragePaths {
            data_dir: root.path.join(".scrawl"),
            legacy_dir: Some(legacy_dir.clone()),
            portable: false,
        };

        let migrated = load_content(&paths).unwrap();
        assert_eq!(migrated.content, Some("legacy notes".to_string()));
        assert!(migrated.migrated_from_legacy);
        assert_eq!(
            fs::read_to_string(paths.content_path()).unwrap(),
            "legacy notes"
        );
        assert_eq!(
            fs::read_to_string(legacy_dir.join("content.txt")).unwrap(),
            "legacy notes"
        );

        // Subsequent updates to scrawl must not be overwritten by legacy on reload.
        save_content(&paths, "new scrawl notes").unwrap();
        let reloaded = load_content(&paths).unwrap();
        assert_eq!(reloaded.content, Some("new scrawl notes".to_string()));
        assert!(!reloaded.migrated_from_legacy);
    }

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temp_files() {
        let root = TestDir::new("atomic-write");
        let paths = StoragePaths {
            data_dir: root.path.join("data"),
            legacy_dir: None,
            portable: true,
        };

        save_content(&paths, "first version").unwrap();
        save_content(&paths, "second version").unwrap();

        assert_eq!(
            fs::read_to_string(paths.content_path()).unwrap(),
            "second version"
        );

        let entries: Vec<_> = fs::read_dir(&paths.data_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["content.txt"]);
    }

    #[test]
    fn read_content_surfaces_error_when_path_is_unreadable() {
        let root = TestDir::new("read-error");
        let paths = StoragePaths {
            data_dir: root.path.join("data"),
            legacy_dir: None,
            portable: true,
        };

        // Create a directory at content.txt so reading it fails with a non-NotFound error.
        fs::create_dir_all(paths.content_path()).unwrap();

        let err = load_content(&paths).unwrap_err();
        assert_eq!(err.code, "READ_FAILED");
    }

    #[test]
    fn settings_normalize_preserve_extra_fields_and_handle_malformed_json() {
        let root = TestDir::new("settings");
        let paths = StoragePaths {
            data_dir: root.path.join("data"),
            legacy_dir: None,
            portable: true,
        };

        // Malformed settings returns defaults plus a warning.
        fs::create_dir_all(&paths.data_dir).unwrap();
        fs::write(paths.settings_path(), "{not-json").unwrap();
        let bad = load_settings(&paths).unwrap();
        assert_eq!(bad.settings, AppSettings::default());
        assert!(bad.warning.is_some());

        // Valid file with extra fields preserves them across saves and clamps font size.
        fs::write(
            paths.settings_path(),
            r#"{"fontSize": 1.2, "lightTheme": false, "futureField": [1, 2]}"#,
        )
        .unwrap();

        let saved = save_settings(
            &paths,
            AppSettings {
                font_size: 9.0,
                light_theme: true,
                extra: serde_json::Map::new(),
            },
        )
        .unwrap();

        assert_eq!(saved.font_size, MAX_FONT_SIZE);
        assert!(saved.light_theme);
        assert_eq!(
            saved.extra.get("futureField"),
            Some(&serde_json::json!([1, 2]))
        );

        let reloaded = load_settings(&paths).unwrap();
        assert_eq!(reloaded.settings, saved);
        assert!(reloaded.warning.is_none());
    }
}
