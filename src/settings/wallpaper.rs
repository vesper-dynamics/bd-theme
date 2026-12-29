//! Bounded local wallpaper identity. Image decoders belong to GUI consumers;
//! this dependency-light boundary rejects special files and stale path identity.
use serde_json::{Value, json};
use std::{
    io,
    path::{Component, Path, PathBuf},
};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use std::{fs, io::Read};

/// Maximum encoded wallpaper size.
pub const MAX_WALLPAPER_BYTES: u64 = 32 * 1024 * 1024;
/// Maximum dimension on either axis.
pub const MAX_WALLPAPER_DIMENSION: u32 = 8192;
/// Maximum decoded pixel count (128 MiB of RGBA8).
pub const MAX_WALLPAPER_PIXELS: u64 = 32 * 1024 * 1024;

/// A configured desktop background. Missing preference and explicit Default
/// are distinct: null requests a return to the suite's default background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wallpaper {
    /// Explicitly use the desktop's built-in default.
    Default,
    /// An exact, reviewed local image identity.
    Image(WallpaperFile),
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    device: u64,
    inode: u64,
    size: u64,
    mtime_seconds: i64,
    mtime_nanoseconds: i64,
    ctime_seconds: i64,
    ctime_nanoseconds: i64,
}

/// A reviewed file and its validated decoded dimensions. It never contains
/// image bytes or a remote URL in the persisted preference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperFile {
    path: PathBuf,
    stamp: Stamp,
    width: u32,
    height: u32,
}

/// An inspected candidate whose decoder dimensions must be confirmed before
/// it can be staged for explicit apply.
pub struct WallpaperCandidate {
    path: PathBuf,
    stamp: Stamp,
}
impl WallpaperCandidate {
    /// Read only one explicit absolute wallpaper path, capture exact identity
    /// and return bounded bytes for the caller's image decoder.
    pub fn read(path: &Path) -> io::Result<(Self, Vec<u8>)> {
        valid_path(path)?;
        let (stamp, bytes) = read_path(path, None)?;
        Ok((
            Self {
                path: path.to_owned(),
                stamp,
            },
            bytes,
        ))
    }
    /// Attach dimensions obtained by the caller's decoder; reject oversized
    /// images. GUI consumers must verify format and dimensions when decoding.
    pub fn with_dimensions(self, width: u32, height: u32) -> io::Result<WallpaperFile> {
        dimensions(width, height)?;
        Ok(WallpaperFile {
            path: self.path,
            stamp: self.stamp,
            width,
            height,
        })
    }
}
impl WallpaperFile {
    /// Absolute UTF-8 path selected by the user.
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// Width reported by the reviewed image decoder.
    pub fn width(&self) -> u32 {
        self.width
    }
    /// Height reported by the reviewed image decoder.
    pub fn height(&self) -> u32 {
        self.height
    }
    /// Encoded bytes in the exact reviewed file.
    pub fn size(&self) -> u64 {
        self.stamp.size
    }
    /// Cheaply verify the same checked file descriptor and pathname identity
    /// without reading image bytes, suitable for a low-frequency desktop watch.
    pub fn verify_identity(&self) -> io::Result<()> {
        valid_path(&self.path)?;
        dimensions(self.width, self.height)?;
        verify_path(&self.path, &self.stamp)
    }
    /// Return bounded bytes only if the file's identity still matches.
    /// The caller must decode only supported formats and check actual dimensions.
    pub fn read_verified(&self) -> io::Result<Vec<u8>> {
        valid_path(&self.path)?;
        dimensions(self.width, self.height)?;
        let (stamp, bytes) = read_path(&self.path, Some(&self.stamp))?;
        if stamp != self.stamp {
            return Err(invalid(
                "Wallpaper file changed; select and review it again",
            ));
        }
        Ok(bytes)
    }
}
fn invalid(s: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn valid_path(path: &Path) -> io::Result<()> {
    let text = path
        .to_str()
        .ok_or_else(|| invalid("Wallpaper path must be UTF-8"))?;
    if !path.is_absolute()
        || text.len() > 4096
        || text.chars().any(char::is_control)
        || path.components().any(|c| c == Component::ParentDir)
    {
        return Err(invalid("Wallpaper requires an absolute regular file path"));
    }
    Ok(())
}
fn dimensions(width: u32, height: u32) -> io::Result<()> {
    if width == 0
        || height == 0
        || width > MAX_WALLPAPER_DIMENSION
        || height > MAX_WALLPAPER_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_WALLPAPER_PIXELS
    {
        return Err(invalid("Wallpaper exceeds decoded dimension limits"));
    }
    Ok(())
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn stamp(meta: &fs::Metadata) -> io::Result<Stamp> {
    use std::os::unix::fs::MetadataExt;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_WALLPAPER_BYTES {
        return Err(invalid(
            "Wallpaper must be a bounded, non-empty regular file",
        ));
    }
    Ok(Stamp {
        device: meta.dev(),
        inode: meta.ino(),
        size: meta.len(),
        mtime_seconds: meta.mtime(),
        mtime_nanoseconds: meta.mtime_nsec(),
        ctime_seconds: meta.ctime(),
        ctime_nanoseconds: meta.ctime_nsec(),
    })
}
// Linux's x86-64 ABI values are stable; this avoids a new dependency in every
// shared-theme consumer's lockfile. Non-Linux/non-target architectures fail
// closed for wallpaper inspection, while palette/scale remain portable.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn checked_open(path: &Path, expected: Option<&Stamp>) -> io::Result<(fs::File, Stamp)> {
    use std::os::unix::fs::OpenOptionsExt;
    const O_NONBLOCK: i32 = 0o4000;
    const O_NOFOLLOW: i32 = 0o400000;
    let before = stamp(&fs::symlink_metadata(path)?)?;
    if expected.is_some_and(|stamp| stamp != &before) {
        return Err(invalid(
            "Wallpaper file changed; select and review it again",
        ));
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK | O_NOFOLLOW)
        .open(path)?;
    if stamp(&file.metadata()?)? != before {
        return Err(invalid("Wallpaper changed before inspection"));
    }
    Ok((file, before))
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn verify_path(path: &Path, expected: &Stamp) -> io::Result<()> {
    let (file, before) = checked_open(path, Some(expected))?;
    if stamp(&file.metadata()?)? != before || stamp(&fs::symlink_metadata(path)?)? != before {
        return Err(invalid("Wallpaper changed while checking identity"));
    }
    Ok(())
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn read_bounded(path: &Path, expected: Option<&Stamp>, limit: u64) -> io::Result<(Stamp, Vec<u8>)> {
    let (mut file, before) = checked_open(path, expected)?;
    if before.size > limit {
        return Err(invalid("File exceeds review limit"));
    }
    let mut bytes = Vec::new();
    (&mut file).take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != before.size
        || stamp(&file.metadata()?)? != before
        || stamp(&fs::symlink_metadata(path)?)? != before
    {
        return Err(invalid("Wallpaper changed while reading"));
    }
    Ok((before, bytes))
}
/// Read a bounded, regular local bundle manifest safely. The final path must
/// be an existing non-symlink appearance.json and its content is not executed.
pub fn read_bundle_manifest(path: &Path) -> io::Result<Vec<u8>> {
    valid_path(path)?;
    if path.file_name().and_then(|s| s.to_str()) != Some("appearance.json") {
        return Err(invalid("Expected appearance.json"));
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        read_bounded(path, None, 16 * 1024).map(|(_, bytes)| bytes)
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Bundle reading requires Linux x86-64",
        ))
    }
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn read_path(path: &Path, expected: Option<&Stamp>) -> io::Result<(Stamp, Vec<u8>)> {
    let (before, bytes) = read_bounded(path, expected, MAX_WALLPAPER_BYTES)?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        && !bytes.starts_with(b"\xff\xd8\xff")
        && !(bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
    {
        return Err(invalid("Wallpaper requires PNG, JPEG or WebP"));
    }
    Ok((before, bytes))
}
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn read_path(_path: &Path, _expected: Option<&Stamp>) -> io::Result<(Stamp, Vec<u8>)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Wallpaper inspection requires Linux x86-64",
    ))
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn verify_path(_path: &Path, _expected: &Stamp) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Wallpaper inspection requires Linux x86-64",
    ))
}

pub(super) fn parse(value: &Value) -> io::Result<Wallpaper> {
    if value.is_null() {
        return Ok(Wallpaper::Default);
    }
    let doc = value
        .as_object()
        .ok_or_else(|| invalid("Invalid wallpaper preference"))?;
    let path = PathBuf::from(
        doc.get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("Invalid wallpaper path"))?,
    );
    valid_path(&path)?;
    let u = |key| {
        doc.get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| invalid("Invalid wallpaper identity"))
    };
    let i = |key| {
        doc.get(key)
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid("Invalid wallpaper identity"))
    };
    let stamp = Stamp {
        device: u("device")?,
        inode: u("inode")?,
        size: u("size")?,
        mtime_seconds: i("mtime_seconds")?,
        mtime_nanoseconds: i("mtime_nanoseconds")?,
        ctime_seconds: i("ctime_seconds")?,
        ctime_nanoseconds: i("ctime_nanoseconds")?,
    };
    if stamp.size == 0
        || stamp.size > MAX_WALLPAPER_BYTES
        || !(0..1_000_000_000).contains(&stamp.mtime_nanoseconds)
        || !(0..1_000_000_000).contains(&stamp.ctime_nanoseconds)
    {
        return Err(invalid("Invalid wallpaper identity"));
    }
    let width = u32::try_from(u("width")?).map_err(|_| invalid("Invalid wallpaper dimensions"))?;
    let height =
        u32::try_from(u("height")?).map_err(|_| invalid("Invalid wallpaper dimensions"))?;
    dimensions(width, height)?;
    Ok(Wallpaper::Image(WallpaperFile {
        path,
        stamp,
        width,
        height,
    }))
}
pub(super) fn encode(value: &Wallpaper) -> io::Result<Value> {
    Ok(match value {
        Wallpaper::Default => Value::Null,
        Wallpaper::Image(file) => json!({
            "path":file.path.to_str().ok_or_else(|| invalid("Wallpaper path must be UTF-8"))?,
            "device":file.stamp.device,"inode":file.stamp.inode,"size":file.stamp.size,
            "mtime_seconds":file.stamp.mtime_seconds,"mtime_nanoseconds":file.stamp.mtime_nanoseconds,
            "ctime_seconds":file.stamp.ctime_seconds,"ctime_nanoseconds":file.stamp.ctime_nanoseconds,
            "width":file.width,"height":file.height
        }),
    })
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::{
        fs::{File, FileTimes},
        os::unix::fs::symlink,
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };
    static SEQ: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> io::Result<Self> {
            let path = std::env::temp_dir().join(format!(
                "bd-wallpaper-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    // Intentionally header-only: GUI consumer tests separately run a real decoder.
    const HEADER: &[u8] = b"\x89PNG\r\n\x1a\nfixture";
    #[test]
    fn exact_identity_catches_replacement_even_with_same_size_and_mtime() {
        let dir = Temp::new().unwrap();
        let path = dir.0.join("wall.png");
        fs::write(&path, HEADER).unwrap();
        let (candidate, bytes) = WallpaperCandidate::read(&path).unwrap();
        assert_eq!(bytes, HEADER);
        let file = candidate.with_dimensions(20, 20).unwrap();
        assert!(file.verify_identity().is_ok());
        assert_eq!(file.read_verified().unwrap(), HEADER);
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(Duration::from_millis(3));
        fs::write(&path, b"\x89PNG\r\n\x1a\nchange!").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(modified))
            .unwrap();
        let now = stamp(&fs::metadata(&path).unwrap()).unwrap();
        assert_eq!(file.stamp.size, now.size);
        assert_eq!(file.stamp.mtime_seconds, now.mtime_seconds);
        assert_eq!(file.stamp.mtime_nanoseconds, now.mtime_nanoseconds);
        assert_ne!(
            (file.stamp.ctime_seconds, file.stamp.ctime_nanoseconds),
            (now.ctime_seconds, now.ctime_nanoseconds)
        );
        assert!(file.verify_identity().is_err());
        assert!(file.read_verified().is_err());
    }
    #[test]
    fn refuses_special_links_oversize_and_invalid_dimensions() {
        let dir = Temp::new().unwrap();
        let path = dir.0.join("wall.png");
        fs::write(&path, HEADER).unwrap();
        let link = dir.0.join("link.png");
        symlink(&path, &link).unwrap();
        assert!(WallpaperCandidate::read(&link).is_err());
        assert!(WallpaperCandidate::read(&dir.0).is_err());
        assert!(WallpaperCandidate::read(Path::new("relative.png")).is_err());
        let (candidate, _) = WallpaperCandidate::read(&path).unwrap();
        assert!(candidate.with_dimensions(8192, 8192).is_err());
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MAX_WALLPAPER_BYTES + 1)
            .unwrap();
        assert!(WallpaperCandidate::read(&path).is_err());
        fs::write(&path, b"GIF89aaa").unwrap();
        assert!(WallpaperCandidate::read(&path).is_err());
    }
}
