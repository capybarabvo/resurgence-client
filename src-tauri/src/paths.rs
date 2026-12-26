use std::path::PathBuf;

/// Replaces a file in one step, so a reader (or a crash) never sees it half written.
pub fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let tmp = path.with_extension(format!("tmp{}", N.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
}

/// Everything the launcher stores lives under one folder in the user's data dir.
pub struct Dirs {
    pub root: PathBuf,
}

impl Dirs {
    pub fn new() -> Result<Self, String> {
        // Development builds can point at a throwaway folder instead of the real one.
        #[cfg(debug_assertions)]
        if let Some(root) = std::env::var_os("RESURGENCE_DATA_DIR") {
            return Ok(Dirs { root: PathBuf::from(root) });
        }
        dirs::data_dir()
            .map(|d| Dirs { root: d.join("ResurgenceClient") })
            .ok_or_else(|| "Could not find your user data folder".to_string())
    }
    pub fn libraries(&self) -> PathBuf { self.root.join("libraries") }
    pub fn client(&self) -> PathBuf { self.root.join("client") }
    pub fn assets(&self) -> PathBuf { self.root.join("assets") }
    pub fn versions(&self) -> PathBuf { self.root.join("versions") }
    pub fn natives(&self, version: &str) -> PathBuf { self.root.join("natives").join(version) }
    pub fn instance(&self, name: &str) -> PathBuf { self.root.join("instances").join(name) }
    pub fn instances(&self) -> PathBuf { self.root.join("instances") }
}
