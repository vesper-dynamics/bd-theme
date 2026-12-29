//! Explicit, bounded shared appearance settings. Reads never create or rewrite
//! files. Writers cooperate through a lock and atomically replace the JSON.
mod wallpaper;
pub use wallpaper::{
    MAX_WALLPAPER_BYTES, MAX_WALLPAPER_DIMENSION, MAX_WALLPAPER_PIXELS, Wallpaper,
    WallpaperCandidate, WallpaperFile, read_bundle_manifest,
};

use crate::Theme;
use serde_json::{Map, Value};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const LIMIT: usize = 64 * 1024;
static SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Validated UI typography scale, represented as an integer percent in settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontScale(u16);
impl FontScale {
    /// Inclusive minimum scale.
    pub const MIN: u16 = 80;
    /// Inclusive maximum scale.
    pub const MAX: u16 = 150;
    /// Unscaled shared typography.
    pub const DEFAULT: Self = Self(100);

    /// Reject out-of-range values instead of silently clamping.
    pub const fn new(percent: u16) -> Option<Self> {
        if percent >= Self::MIN && percent <= Self::MAX {
            Some(Self(percent))
        } else {
            None
        }
    }
    /// Validated integer percentage.
    pub const fn percent(self) -> u16 {
        self.0
    }
    /// Fractional scale for layout/typography.
    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.
    }
}
impl Default for FontScale {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Independently optional appearance fields. An old palette-only document
/// remains valid, and missing keys never imply a persisted reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    /// Explicitly chosen shared palette, if one exists.
    pub theme: Option<Theme>,
    /// Explicitly chosen UI font scale, if one exists.
    pub font_scale: Option<FontScale>,
}

/// Atomic snapshot of bundle-controlled settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppearanceSnapshot {
    /// Palette and typography values, including absence.
    pub appearance: Appearance,
    /// Wallpaper preference, including absence.
    pub wallpaper: Option<Wallpaper>,
    /// Explicit XDG icon theme ID (otherwise hicolor).
    pub icon_theme: Option<String>,
}

/// A trusted application-owned settings location. No environment is mutated.
#[derive(Clone, Debug)]
pub struct ThemeStore {
    path: PathBuf,
}
impl ThemeStore {
    /// Use an absolute XDG configuration directory, or HOME/.config.
    pub fn user() -> Option<Self> {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".config"))
            })?;
        Some(Self::at(root.join("baby-dragon/settings.json")))
    }
    /// Construct from an explicit path (for a private app session or tests).
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }
    /// Shared settings location.
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// Read only a valid shared palette. Missing files/keys are not errors.
    /// Unknown or monochrome values fail closed; monochrome is a local terminal override.
    pub fn read(&self) -> io::Result<Option<Theme>> {
        extract(&self.document()?)
    }
    /// Read both known appearance fields atomically from a bounded JSON object.
    /// A malformed known field is an error; unknown fields are ignored.
    pub fn read_appearance(&self) -> io::Result<Appearance> {
        appearance(&self.document()?)
    }
    /// Read all bundle-controlled settings from a single bounded JSON document.
    pub fn read_snapshot(&self) -> io::Result<AppearanceSnapshot> {
        let doc = self.document()?;
        Ok(AppearanceSnapshot {
            appearance: appearance(&doc)?,
            wallpaper: wallpaper(&doc)?,
            icon_theme: icon_theme(&doc)?,
        })
    }
    /// Apply one reviewed complete appearance atomically, preserving unknown fields.
    /// An absent setting is never silently reset; the complete choice is explicit.
    pub fn write_bundle(
        &self,
        expected: &AppearanceSnapshot,
        theme: Theme,
        font: FontScale,
        choice: &Wallpaper,
        icons: &str,
    ) -> io::Result<()> {
        if !valid_icon_theme(icons) {
            return Err(invalid("Invalid icon theme ID"));
        }
        if theme == Theme::Mono {
            return Err(invalid("Monochrome is a local override"));
        }
        self.update(|doc, before| {
            let current = AppearanceSnapshot {
                appearance: before,
                wallpaper: wallpaper(doc)?,
                icon_theme: icon_theme(doc)?,
            };
            if &current != expected {
                return Err(invalid("Appearance changed; review the bundle again"));
            }
            if let Wallpaper::Image(file) = choice {
                let _ = file.read_verified()?;
            }
            doc.insert("theme".into(), Value::String(theme.name().into()));
            doc.insert("ui_font_scale".into(), Value::from(font.percent()));
            doc.insert("wallpaper".into(), wallpaper::encode(choice)?);
            doc.insert("icon_theme".into(), Value::String(icons.into()));
            Ok(true)
        })
    }
    /// Read the selected XDG icon theme ID. Missing means hicolor.
    pub fn read_icon_theme(&self) -> io::Result<Option<String>> {
        icon_theme(&self.document()?)
    }
    /// Read only the configured background preference; absent is not reset.
    /// This validates metadata in the settings object without opening the image.
    pub fn read_wallpaper(&self) -> io::Result<Option<Wallpaper>> {
        wallpaper(&self.document()?)
    }
    /// Persist only the explicitly reviewed wallpaper. Reject a stale previously
    /// observed preference or changed image under the existing settings lock.
    /// Independent palette/font-scale/unknown fields are preserved.
    pub fn write_wallpaper(
        &self,
        expected: Option<&Wallpaper>,
        choice: &Wallpaper,
    ) -> io::Result<()> {
        self.update(|doc, _| {
            let before = wallpaper(doc)?;
            if before.as_ref() != expected {
                return Err(invalid("Wallpaper preference changed; review again"));
            }
            if let Wallpaper::Image(file) = choice {
                let _ = file.read_verified()?;
            }
            if before.as_ref() == Some(choice) {
                return Ok(false);
            }
            doc.insert("wallpaper".into(), wallpaper::encode(choice)?);
            Ok(true)
        })
    }
    fn document(&self) -> io::Result<Map<String, Value>> {
        match fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
            Err(e) => return Err(e),
            Ok(m) if !m.is_file() || m.len() > LIMIT as u64 => {
                return Err(invalid("Not a bounded regular settings file"));
            }
            Ok(_) => {}
        }
        let mut text = Vec::new();
        File::open(&self.path)?
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut text)?;
        if text.len() > LIMIT {
            return Err(invalid("Settings file exceeds limit"));
        }
        serde_json::from_slice::<Map<String, Value>>(&text)
            .map_err(|_| invalid("Invalid settings object"))
    }
    /// Persist an explicitly selected shared color palette. Unknown fields are
    /// retained. A contended lock or invalid existing document causes no write.
    pub fn write(&self, theme: Theme) -> io::Result<()> {
        if theme == Theme::Mono {
            return Err(invalid("Monochrome is a local override"));
        }
        self.update(|doc, before| {
            if before.theme == Some(theme) {
                return Ok(false);
            }
            doc.insert("theme".into(), Value::String(theme.name().into()));
            Ok(true)
        })
    }
    /// Persist only an explicitly selected UI font scale. Preserve the theme and
    /// all other fields under the same lock and atomic replacement.
    pub fn write_font_scale(&self, scale: FontScale) -> io::Result<()> {
        self.update(|doc, before| {
            if before.font_scale == Some(scale) {
                return Ok(false);
            }
            doc.insert("ui_font_scale".into(), Value::from(scale.percent()));
            Ok(true)
        })
    }
    fn update(
        &self,
        change: impl FnOnce(&mut Map<String, Value>, Appearance) -> io::Result<bool>,
    ) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| invalid("Missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let lock_path = parent.join("settings.lock");
        match fs::symlink_metadata(&lock_path) {
            Ok(meta) if !meta.is_file() => return Err(invalid("Invalid settings lock")),
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        opts.mode(0o600);
        let lock = opts.open(lock_path)?;
        lock.try_lock()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut doc = self.document()?;
        let before = appearance(&doc)?;
        let original = doc.clone();
        if !change(&mut doc, before)? {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(&doc).map_err(io::Error::other)?;
        if bytes.len() + 1 > LIMIT {
            return Err(invalid("Settings file exceeds limit"));
        }
        let temp = parent.join(format!(
            ".settings-{}-{}.tmp",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        opts.mode(0o600);
        let mut output = opts.open(&temp)?;
        let result = (|| {
            output.write_all(&bytes)?;
            output.write_all(b"\n")?;
            output.sync_all()?;
            drop(output);
            if self.document()? != original {
                return Err(invalid("Settings changed during write"));
            }
            fs::rename(&temp, &self.path)?;
            // A successful rename is the committed result; directory sync is
            // best effort for crash durability and must not replay the write.
            if let Ok(directory) = File::open(parent) {
                let _ = directory.sync_all();
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }
}
/// Validated freedesktop icon theme identifier, never a path.
pub fn valid_icon_theme(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}
fn icon_theme(doc: &Map<String, Value>) -> io::Result<Option<String>> {
    doc.get("icon_theme")
        .map(|v| {
            v.as_str()
                .filter(|s| valid_icon_theme(s))
                .map(str::to_owned)
                .ok_or_else(|| invalid("Invalid icon theme ID"))
        })
        .transpose()
}
fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn extract(doc: &Map<String, Value>) -> io::Result<Option<Theme>> {
    doc.get("theme")
        .map(|v| {
            v.as_str()
                .and_then(|name| name.parse::<Theme>().ok())
                .filter(|&theme| theme != Theme::Mono)
                .ok_or_else(|| invalid("Invalid shared theme"))
        })
        .transpose()
}

fn wallpaper(doc: &Map<String, Value>) -> io::Result<Option<Wallpaper>> {
    doc.get("wallpaper").map(wallpaper::parse).transpose()
}
fn appearance(doc: &Map<String, Value>) -> io::Result<Appearance> {
    let theme = extract(doc)?;
    let font_scale = doc
        .get("ui_font_scale")
        .map(|value| {
            value
                .as_u64()
                .and_then(|percent| u16::try_from(percent).ok())
                .and_then(FontScale::new)
                .ok_or_else(|| invalid("Invalid shared UI font scale"))
        })
        .transpose()?;
    Ok(Appearance { theme, font_scale })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "bd-theme-settings-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn reads_never_create_and_writes_preserve_other_settings() {
        let dir = Temp::new();
        let store = ThemeStore::at(dir.0.join("baby-dragon/settings.json"));
        assert_eq!(store.read().unwrap(), None);
        assert!(!store.path().exists());
        store.write(Theme::Ocean).unwrap();
        assert_eq!(store.read().unwrap(), Some(Theme::Ocean));
        fs::write(
            store.path(),
            r#"{"font":"Noto Sans","unknown":{"future":true},"theme":"ocean"}"#,
        )
        .unwrap();
        store.write(Theme::Arctic).unwrap();
        let doc: Value = serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(doc["font"], "Noto Sans");
        assert_eq!(doc["unknown"]["future"], true);
        assert_eq!(doc["theme"], "arctic");
        assert!(store.write(Theme::Mono).is_err());
    }
    #[test]
    fn independent_appearance_fields_preserve_legacy_and_unknown_data() {
        let dir = Temp::new();
        let store = ThemeStore::at(dir.0.join("settings.json"));
        assert_eq!(store.read_appearance().unwrap(), Appearance::default());
        assert!(!store.path().exists());
        fs::write(
            store.path(),
            r#"{"theme":"ocean","future":{"font":"Noto Sans"}}"#,
        )
        .unwrap();
        assert_eq!(
            store.read_appearance().unwrap(),
            Appearance {
                theme: Some(Theme::Ocean),
                font_scale: None
            }
        );
        let scale = FontScale::new(125).unwrap();
        store.write_font_scale(scale).unwrap();
        assert_eq!(store.read().unwrap(), Some(Theme::Ocean));
        assert_eq!(store.read_appearance().unwrap().font_scale, Some(scale));
        store.write(Theme::Rose).unwrap();
        let doc: Value = serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(doc["ui_font_scale"], 125);
        assert_eq!(doc["theme"], "rose");
        assert_eq!(doc["future"]["font"], "Noto Sans");
        assert_eq!(FontScale::DEFAULT.factor(), 1.0);
        assert!(FontScale::new(79).is_none());
        assert!(FontScale::new(151).is_none());
        for invalid in ["0", "151", "1.25", "null", "\"125\""] {
            let body = format!(r#"{{"theme":"rose","ui_font_scale":{invalid}}}"#);
            fs::write(store.path(), &body).unwrap();
            assert!(store.read_appearance().is_err());
            assert!(store.write_font_scale(scale).is_err());
            assert!(store.write(Theme::Ocean).is_err());
            assert_eq!(fs::read_to_string(store.path()).unwrap(), body);
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn reviewed_wallpaper_merges_only_its_field_and_refuses_stale_identity() {
        let dir = Temp::new();
        let store = ThemeStore::at(dir.0.join("settings.json"));
        let path = dir.0.join("wall.png");
        fs::write(&path, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let (candidate, _) = WallpaperCandidate::read(&path).unwrap();
        let selection = Wallpaper::Image(candidate.with_dimensions(640, 360).unwrap());
        assert_eq!(store.read_wallpaper().unwrap(), None);
        assert!(!store.path().exists());
        fs::write(
            store.path(),
            r#"{"theme":"ocean","ui_font_scale":125,"future":true}"#,
        )
        .unwrap();
        store.write_wallpaper(None, &selection).unwrap();
        assert_eq!(store.read_wallpaper().unwrap(), Some(selection.clone()));
        let body = fs::read_to_string(store.path()).unwrap();
        assert!(store.write_wallpaper(None, &Wallpaper::Default).is_err());
        assert_eq!(fs::read_to_string(store.path()).unwrap(), body);
        fs::write(&path, b"\x89PNG\r\n\x1a\nchanged!").unwrap();
        assert!(store.write_wallpaper(Some(&selection), &selection).is_err());
        assert_eq!(fs::read_to_string(store.path()).unwrap(), body);
        // An explicit default reset remains possible even if the old image is gone.
        store
            .write_wallpaper(Some(&selection), &Wallpaper::Default)
            .unwrap();
        assert_eq!(store.read_wallpaper().unwrap(), Some(Wallpaper::Default));
        assert_eq!(
            store.read_appearance().unwrap(),
            Appearance {
                theme: Some(Theme::Ocean),
                font_scale: FontScale::new(125)
            }
        );
        let doc: Value = serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
        assert_eq!(doc["future"], true);
        assert!(doc["wallpaper"].is_null());
        store.write(Theme::Forest).unwrap();
        assert_eq!(store.read_wallpaper().unwrap(), Some(Wallpaper::Default));
    }

    #[test]
    fn invalid_and_locked_settings_are_never_overwritten() {
        let dir = Temp::new();
        let store = ThemeStore::at(dir.0.join("settings.json"));
        fs::write(store.path(), "{broken").unwrap();
        assert!(store.read().is_err());
        assert!(store.write(Theme::Vesper).is_err());
        assert_eq!(fs::read_to_string(store.path()).unwrap(), "{broken");
        fs::write(store.path(), r#"{"theme":"vesper"}"#).unwrap();
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(dir.0.join("settings.lock"))
            .unwrap_or_else(|_| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(dir.0.join("settings.lock"))
                    .unwrap()
            });
        lock.lock().unwrap();
        assert!(store.write(Theme::Ocean).is_err());
        assert_eq!(store.read().unwrap(), Some(Theme::Vesper));
    }
}
