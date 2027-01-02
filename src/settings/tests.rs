//! Synthetic tests for reviewed and atomic shared appearance settings.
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
    assert!(matches!(
        store.write(Theme::Mono),
        Err(SettingsError::Invalid(_))
    ));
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
        assert!(matches!(
            store.read_appearance(),
            Err(SettingsError::Malformed(_))
        ));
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
    assert!(matches!(
        store.write_wallpaper(None, &Wallpaper::Default),
        Err(SettingsError::Conflict(_))
    ));
    assert_eq!(fs::read_to_string(store.path()).unwrap(), body);
    fs::write(&path, b"\x89PNG\r\n\x1a\nchanged!").unwrap();
    assert!(matches!(
        store.write_wallpaper(Some(&selection), &selection),
        Err(SettingsError::Conflict(_))
    ));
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
    assert!(matches!(
        store.write(Theme::Vesper),
        Err(SettingsError::Malformed(_))
    ));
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
    assert!(matches!(
        store.write(Theme::Ocean),
        Err(SettingsError::Busy)
    ));
    assert_eq!(store.read().unwrap(), Some(Theme::Vesper));
}

#[test]
fn resolve_user_theme_follows_monochrome_explicit_saved_then_dragon() {
    let dir = Temp::new();
    let store = ThemeStore::at(dir.0.join("settings.json"));
    assert_eq!(
        resolve_user_theme_from(Some(&store), None, false),
        Theme::PRODUCT_DEFAULT
    );
    assert!(!store.path().exists());
    assert_eq!(
        resolve_user_theme_from(Some(&store), Some(Theme::Ocean), false),
        Theme::Ocean
    );
    assert_eq!(
        resolve_user_theme_from(Some(&store), Some(Theme::Ocean), true),
        Theme::Mono
    );
    store.write(Theme::Forest).unwrap();
    assert_eq!(
        resolve_user_theme_from(Some(&store), None, false),
        Theme::Forest
    );
    assert_eq!(
        resolve_user_theme_from(Some(&store), Some(Theme::Aurora), false),
        Theme::Aurora
    );
    assert_eq!(
        resolve_user_theme_from(Some(&store), None, true),
        Theme::Mono
    );
}

#[test]
fn a_saved_bad_value_is_told_apart_from_a_bad_request_and_a_refused_file() {
    let dir = Temp::new();
    let store = ThemeStore::at(dir.0.join("settings.json"));
    let expected = AppearanceSnapshot::default();
    let write = |expected, icons| {
        store.write_bundle(
            expected,
            Theme::Ocean,
            FontScale::DEFAULT,
            &Wallpaper::Default,
            icons,
        )
    };
    assert!(matches!(
        write(&expected, "../icons"),
        Err(SettingsError::Invalid(_))
    ));
    write(&expected, "hicolor").unwrap();
    assert!(matches!(
        write(&expected, "hicolor"),
        Err(SettingsError::Conflict(_))
    ));
    for body in [
        r#"{"icon_theme":"../icons"}"#,
        r#"{"wallpaper":{"path":"relative.png"}}"#,
    ] {
        fs::write(store.path(), body).unwrap();
        assert!(matches!(
            store.read_snapshot(),
            Err(SettingsError::Malformed(_))
        ));
    }
    let blocked = ThemeStore::at(store.path().join("settings.json"));
    assert!(matches!(
        blocked.write(Theme::Ocean),
        Err(SettingsError::Io(_))
    ));
}

#[test]
fn a_copy_of_the_lock_in_a_starting_program_does_not_hold_it() {
    let folder = Temp::new();
    let path = folder.0.join("settings.lock");
    let file = File::create(&path).unwrap();
    file.try_lock().unwrap();
    // What a child process has between its start and its program.
    let _inherited = file.try_clone().unwrap();
    drop(Locked(file));
    assert!(File::open(&path).unwrap().try_lock().is_ok());
}
