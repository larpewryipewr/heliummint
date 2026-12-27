//! Disk I/O and bounded project search. No GTK calls here.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_FILE: u64 = 8 * 1024 * 1024;
pub const HIGHLIGHT_LIMIT: usize = 1024 * 1024;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub crlf: bool,
    pub bom: bool,
}

impl Format {
    pub fn encode(self, text: &str) -> String {
        let mut s = if self.crlf {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        if self.bom {
            s.insert(0, '\u{feff}');
        }
        s
    }
}

pub struct Source {
    pub text: String,
    pub format: Format,
    pub original: String,
}

pub fn load(path: &Path) -> io::Result<Source> {
    let m = path.symlink_metadata()?;
    if !m.is_file() || m.len() > MAX_FILE {
        return Err(io::Error::other("Нужен обычный текстовый файл до 8 МиБ"));
    }
    let mut original = String::new();
    File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_string(&mut original)?;
    if original.len() as u64 > MAX_FILE || original.contains('\0') {
        return Err(io::Error::other("Слишком большой или двоичный файл"));
    }
    let bom = original.starts_with('\u{feff}');
    let s = original.strip_prefix('\u{feff}').unwrap_or(&original);
    // Leave mixed line endings untouched.
    let crlf = s.contains("\r\n")
        && s.split_inclusive('\n')
            .all(|line| !line.ends_with('\n') || line.ends_with("\r\n"));
    let text = if crlf {
        s.replace("\r\n", "\n")
    } else {
        s.to_owned()
    };
    Ok(Source {
        text,
        format: Format { crlf, bom },
        original,
    })
}

/// Use a temporary file in the same directory. Fail closed if a file changed
/// while the editor held an older version or the target became a symlink.
pub fn save(path: &Path, data: &str, expected: Option<&str>) -> io::Result<()> {
    if data.len() as u64 > MAX_FILE {
        return Err(io::Error::other("Размер файла превышает 8 МиБ"));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(data.as_bytes())?;
    if let Some(old) = expected {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.permissions().readonly() || load(path)?.original != old {
            return Err(io::Error::other(
                "Файл изменён на диске или защищён от записи. Сохраните копию через Ctrl+Shift+S.",
            ));
        }
        tmp.as_file().set_permissions(meta.permissions())?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
    } else {
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path).map_err(|e| e.error)?;
    }
    Ok(())
}

pub fn branch(root: &Path) -> Option<String> {
    let file = root.join(".git/HEAD");
    if !file.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut value = String::new();
    File::open(file)
        .ok()?
        .take(512)
        .read_to_string(&mut value)
        .ok()?;
    if value.contains('\0') {
        return None;
    }
    Some(
        value
            .trim()
            .strip_prefix("ref: refs/heads/")
            .map(str::to_string)
            .unwrap_or_else(|| value.chars().take(8).collect()),
    )
}

pub fn file_icon(path: &Path) -> (&'static str, &'static str) {
    match path.extension().and_then(|v| v.to_str()).unwrap_or("") {
        "rs" => ("Braces", "#f7a878"),
        "py" | "pyi" => ("FileCode", "#f2cc71"),
        "js" | "jsx" | "mjs" => ("Braces", "#efda76"),
        "ts" | "tsx" | "go" | "c" | "cpp" | "h" => ("FileCode", "#81b8fb"),
        "html" | "xml" | "vue" | "svg" => ("CodeXml", "#f99073"),
        "md" | "txt" => ("FileText", "#87c2fc"),
        "toml" | "yaml" | "yml" | "json" | "lock" => ("FileJson", "#bf9bfc"),
        "css" | "scss" => ("Hash", "#7fe0cc"),
        "sh" | "bash" => ("Terminal", "#b6ed76"),
        "png" | "jpg" | "webp" | "gif" => ("Image", "#de93d2"),
        _ => ("File", "#a3afb4"),
    }
}

pub fn children(dir: &Path, limit: usize) -> io::Result<Vec<(bool, PathBuf)>> {
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .take(limit)
        .filter_map(Result::ok)
        .filter(|e| e.file_name() != ".git")
        .filter_map(|e| {
            let ft = e.file_type().ok()?;
            if !ft.is_dir() && !ft.is_file() {
                return None;
            }
            Some((ft.is_dir(), e.path()))
        })
        .collect();
    paths.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(paths)
}

pub struct Hit {
    pub file: PathBuf,
    pub line: i32,
    pub preview: String,
}

pub fn search(
    root: &Path,
    query: &str,
    content: bool,
    generation: &AtomicU64,
    id: u64,
) -> (Vec<Hit>, bool) {
    let mut stack = vec![root.to_owned()];
    let mut hits = vec![];
    let mut remaining = 20_000usize;
    let mut bytes = 48 * 1024 * 1024;
    let needle = query.to_lowercase();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = children(&dir, remaining + 1) else {
            continue;
        };
        for (is_dir, path) in entries {
            if generation.load(Ordering::Relaxed) != id {
                return (vec![], false);
            }
            if remaining == 0 || hits.len() == 160 {
                return (hits, true);
            }
            remaining -= 1;
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if is_dir {
                if !matches!(
                    &*name,
                    "target" | "node_modules" | "dist" | "build" | ".venv" | "__pycache__"
                ) {
                    stack.push(path);
                }
            } else if !content {
                let rel = path.strip_prefix(root).unwrap_or(&path);
                if rel.to_string_lossy().to_lowercase().contains(&needle) {
                    hits.push(Hit {
                        file: path,
                        line: 0,
                        preview: String::new(),
                    });
                }
            } else if let Ok(meta) = path.symlink_metadata() {
                if !meta.is_file() || meta.len() > 512 * 1024 {
                    continue;
                }
                if meta.len() > bytes {
                    return (hits, true);
                }
                bytes -= meta.len();
                let Ok(source) = load(&path) else { continue };
                for (idx, line) in source.text.lines().enumerate() {
                    if line.to_lowercase().contains(&needle) {
                        hits.push(Hit {
                            file: path.clone(),
                            line: idx as i32 + 1,
                            preview: line.trim().chars().take(120).collect(),
                        });
                        if hits.len() == 160 {
                            return (hits, true);
                        }
                    }
                }
            }
        }
    }
    (hits, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_formats() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("test");
        for s in ["a\nb", "\u{feff}Привет\r\nмир\r\n", "a\r\nb\nc", "", "🚀\n"] {
            fs::write(&p, s).unwrap();
            let f = load(&p).unwrap();
            assert_eq!(f.format.encode(&f.text), s);
        }
    }
    #[test]
    fn no_lost_edits_or_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("file");
        save(&p, "one", None).unwrap();
        assert!(save(&p, "two", None).is_err());
        assert!(save(&p, "two", Some("wrong")).is_err());
        assert_eq!(load(&p).unwrap().original, "one");
        save(&p, "two", Some("one")).unwrap();
        assert_eq!(load(&p).unwrap().original, "two");
    }
    #[test]
    fn rejects_binary_and_symlink_swap() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bin");
        fs::write(&p, b"x\0xx").unwrap();
        assert!(load(&p).is_err());
        fs::write(&p, "safe").unwrap();
        let link = dir.path().join("ln");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert!(load(&link).is_err());
        assert!(save(&link, "changed", Some("safe")).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "safe");
    }
    #[test]
    fn bounded_search() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("abc.rs"), "Привет\nЛайм").unwrap();
        fs::create_dir(dir.path().join("target")).unwrap();
        fs::write(dir.path().join("target/test.rs"), "Лайм").unwrap();
        let gen = AtomicU64::new(1);
        assert_eq!(search(dir.path(), "лайм", true, &gen, 1).0[0].line, 2);
        assert_eq!(search(dir.path(), ".rs", false, &gen, 1).0.len(), 1);
        assert!(search(dir.path(), ".rs", false, &gen, 2).0.is_empty());
    }
}
