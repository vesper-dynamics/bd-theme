//! Explicit, bounded shared appearance settings. Reads never create or rewrite
//! files. Writers cooperate through a lock and atomically replace the JSON.
mod error;
mod wallpaper;
pub use error::SettingsError;
pub use wallpaper::{
    MAX_WALLPAPER_BYTES, MAX_WALLPAPER_DIMENSION, MAX_WALLPAPER_PIXELS, Wallpaper,
    WallpaperCandidate, WallpaperFile, read_bundle_manifest,
};

use crate::Theme;
use serde_json::{Map, Value};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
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

/// Resolve the effective terminal theme from an optional explicit override
/// (for example `--theme NAME`), the user's saved shared appearance in
/// `ThemeStore::user()`, and `Theme::PRODUCT_DEFAULT` (`Dragon`).
///
/// When `monochrome` is `true` (for example under `NO_COLOR`), returns
/// `Theme::Mono` without mutating saved settings. Missing or unreadable
/// settings files never create a file and cleanly fall back to
/// `Theme::PRODUCT_DEFAULT`.
pub fn resolve_user_theme(explicit: Option<Theme>, monochrome: bool) -> Theme {
    let store = if explicit.is_none() && !monochrome {
        ThemeStore::user()
    } else {
        None
    };
    resolve_user_theme_from(store.as_ref(), explicit, monochrome)
}

/// Resolve the effective theme against a specific [`ThemeStore`] (for isolated
/// sessions and tests).
pub fn resolve_user_theme_from(
    store: Option<&ThemeStore>,
    explicit: Option<Theme>,
    monochrome: bool,
) -> Theme {
    if monochrome {
        return Theme::Mono;
    }
    if let Some(theme) = explicit {
        return theme;
    }
    store
        .and_then(|s| s.read().ok().flatten())
        .unwrap_or(Theme::PRODUCT_DEFAULT)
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
    pub fn read(&self) -> Result<Option<Theme>, SettingsError> {
        extract(&self.document()?)
    }
    /// Read both known appearance fields atomically from a bounded JSON object.
    /// A malformed known field is an error; unknown fields are ignored.
    pub fn read_appearance(&self) -> Result<Appearance, SettingsError> {
        appearance(&self.document()?)
    }
    /// Read all bundle-controlled settings from a single bounded JSON document.
    pub fn read_snapshot(&self) -> Result<AppearanceSnapshot, SettingsError> {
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
    ) -> Result<(), SettingsError> {
        if !valid_icon_theme(icons) {
            return Err(SettingsError::Invalid("Invalid icon theme ID"));
        }
        if theme == Theme::Mono {
            return Err(SettingsError::Invalid("Monochrome is a local override"));
        }
        self.update(|doc, before| {
            let current = AppearanceSnapshot {
                appearance: before,
                wallpaper: wallpaper(doc)?,
                icon_theme: icon_theme(doc)?,
            };
            if &current != expected {
                return Err(SettingsError::Conflict(
                    "Appearance changed; review the bundle again",
                ));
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
    pub fn read_icon_theme(&self) -> Result<Option<String>, SettingsError> {
        icon_theme(&self.document()?)
    }
    /// Read only the configured background preference; absent is not reset.
    /// This validates metadata in the settings object without opening the image.
    pub fn read_wallpaper(&self) -> Result<Option<Wallpaper>, SettingsError> {
        wallpaper(&self.document()?)
    }
    /// Persist only the explicitly reviewed wallpaper. Reject a stale previously
    /// observed preference or changed image under the existing settings lock.
    /// Independent palette/font-scale/unknown fields are preserved.
    pub fn write_wallpaper(
        &self,
        expected: Option<&Wallpaper>,
        choice: &Wallpaper,
    ) -> Result<(), SettingsError> {
        self.update(|doc, _| {
            let before = wallpaper(doc)?;
            if before.as_ref() != expected {
                return Err(SettingsError::Conflict(
                    "Wallpaper preference changed; review again",
                ));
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
    fn document(&self) -> Result<Map<String, Value>, SettingsError> {
        match fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
            Err(e) => return Err(e.into()),
            Ok(m) if !m.is_file() || m.len() > LIMIT as u64 => {
                return Err(SettingsError::Malformed(
                    "Not a bounded regular settings file",
                ));
            }
            Ok(_) => {}
        }
        let mut text = Vec::new();
        File::open(&self.path)?
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut text)?;
        if text.len() > LIMIT {
            return Err(SettingsError::Malformed("Settings file exceeds limit"));
        }
        serde_json::from_slice::<Map<String, Value>>(&text)
            .map_err(|_| SettingsError::Malformed("Invalid settings object"))
    }
    /// Persist an explicitly selected shared color palette. Unknown fields are
    /// retained. A contended lock or invalid existing document causes no write.
    pub fn write(&self, theme: Theme) -> Result<(), SettingsError> {
        if theme == Theme::Mono {
            return Err(SettingsError::Invalid("Monochrome is a local override"));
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
    pub fn write_font_scale(&self, scale: FontScale) -> Result<(), SettingsError> {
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
        change: impl FnOnce(&mut Map<String, Value>, Appearance) -> Result<bool, SettingsError>,
    ) -> Result<(), SettingsError> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or(SettingsError::Invalid("Missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let lock_path = parent.join("settings.lock");
        match fs::symlink_metadata(&lock_path) {
            Ok(meta) if !meta.is_file() => {
                return Err(SettingsError::Malformed("Invalid settings lock"));
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        opts.mode(0o600);
        let lock = opts.open(lock_path)?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => SettingsError::Busy,
            TryLockError::Error(error) => error.into(),
        })?;
        let _lock = Locked(lock);
        let mut doc = self.document()?;
        let before = appearance(&doc)?;
        let original = doc.clone();
        if !change(&mut doc, before)? {
            return Ok(());
        }
        let bytes = serde_json::to_vec_pretty(&doc).map_err(io::Error::from)?;
        if bytes.len() + 1 > LIMIT {
            return Err(SettingsError::Malformed("Settings file exceeds limit"));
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
                return Err(SettingsError::Conflict("Settings changed during write"));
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
/// Unlocks when dropped. Closing the file is not enough: a program that is being
/// started at that moment holds a copy of it, and with it the lock.
struct Locked(File);
impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.0.unlock();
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
fn icon_theme(doc: &Map<String, Value>) -> Result<Option<String>, SettingsError> {
    doc.get("icon_theme")
        .map(|v| {
            v.as_str()
                .filter(|s| valid_icon_theme(s))
                .map(str::to_owned)
                .ok_or(SettingsError::Malformed("Invalid icon theme ID"))
        })
        .transpose()
}
fn extract(doc: &Map<String, Value>) -> Result<Option<Theme>, SettingsError> {
    doc.get("theme")
        .map(|v| {
            v.as_str()
                .and_then(|name| name.parse::<Theme>().ok())
                .filter(|&theme| theme != Theme::Mono)
                .ok_or(SettingsError::Malformed("Invalid shared theme"))
        })
        .transpose()
}

fn wallpaper(doc: &Map<String, Value>) -> Result<Option<Wallpaper>, SettingsError> {
    doc.get("wallpaper").map(wallpaper::parse).transpose()
}
fn appearance(doc: &Map<String, Value>) -> Result<Appearance, SettingsError> {
    let theme = extract(doc)?;
    let font_scale = doc
        .get("ui_font_scale")
        .map(|value| {
            value
                .as_u64()
                .and_then(|percent| u16::try_from(percent).ok())
                .and_then(FontScale::new)
                .ok_or(SettingsError::Malformed("Invalid shared UI font scale"))
        })
        .transpose()?;
    Ok(Appearance { theme, font_scale })
}

#[cfg(test)]
mod tests;
