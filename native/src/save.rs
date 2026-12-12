//! The transcripts made since Discord started, and the files beside them.

use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::shell;

/// A transcript this library made. Nothing else on disk is ever written to.
struct Transcript {
    path: PathBuf,
    /// Files beside it, in a folder of their own.
    attached: Vec<PathBuf>,
}

impl Transcript {
    fn folder(&self) -> PathBuf {
        files_of(&self.path)
    }
}

static MADE: Mutex<Vec<Transcript>> = Mutex::new(Vec::new());

fn all() -> MutexGuard<'static, Vec<Transcript>> {
    MADE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Chat.html` keeps its pictures in `Chat_files`, as browsers do when they save a page.
fn files_of(transcript: &Path) -> PathBuf {
    let stem = transcript.file_stem().unwrap_or_default().to_string_lossy();
    transcript.with_file_name(format!("{stem}_files"))
}

fn explain(path: &Path, err: &std::io::Error) -> String {
    format!("{}: {err}", path.display())
}

/// Makes a name that every system accepts and that can't point anywhere else.
pub fn safe_name(name: &str, longest: usize) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let c = if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c };
        if out.len() + c.len_utf8() > longest {
            break;
        }
        out.push(c);
    }
    let trimmed = out.trim().trim_matches('.').trim();
    let base = trimmed.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()));
    if trimmed.is_empty() || device { format!("_{trimmed}") } else { trimmed.to_owned() }
}

/// The folder transcripts go to: the one named in the settings, or one in Downloads.
fn root(named: &str) -> Result<PathBuf, String> {
    let named = named.trim().trim_matches('"');
    if named.is_empty() {
        return Ok(shell::downloads().ok_or("no Downloads folder")?.join("Discord Exports"));
    }
    let path = match named.strip_prefix('~') {
        Some(rest) => shell::home().ok_or("no home folder")?.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(named),
    };
    if path.is_absolute() { Ok(path) } else { Err(format!("{named} is not a full path")) }
}

pub fn begin(named: &str, stem: &str, extension: &str) -> Result<String, String> {
    if !matches!(extension, "html" | "txt" | "json" | "csv") {
        return Err(format!("{extension} is not a transcript"));
    }
    let root = root(named)?;
    fs::create_dir_all(&root).map_err(|err| explain(&root, &err))?;
    let stem = safe_name(stem, 120);
    for copy in 1..10_000 {
        let name = if copy == 1 { stem.clone() } else { format!("{stem} ({copy})") };
        let path = root.join(format!("{name}.{extension}"));
        if extension == "html" && files_of(&path).exists() {
            continue;
        }
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => {
                let shown = path.to_str().ok_or("the folder's name isn't Unicode")?.to_owned();
                all().push(Transcript { path, attached: Vec::new() });
                return Ok(shown);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(explain(&path, &err)),
        }
    }
    Err("too many transcripts with this name".to_owned())
}

fn find<'a>(made: &'a mut [Transcript], path: &str) -> Result<&'a mut Transcript, String> {
    made.iter_mut().find(|one| one.path == Path::new(path)).ok_or_else(|| "no such transcript".to_owned())
}

pub fn made(path: &str) -> Result<PathBuf, String> {
    find(&mut all(), path).map(|one| one.path.clone())
}

pub fn append(path: &str, bytes: &[u8]) -> Result<String, String> {
    let path = made(path)?;
    let mut file = OpenOptions::new().append(true).open(&path).map_err(|err| explain(&path, &err))?;
    file.write_all(bytes).map_err(|err| explain(&path, &err))?;
    Ok(String::new())
}

pub fn attach(path: &str, name: &str, bytes: &[u8]) -> Result<String, String> {
    let mut made = all();
    let transcript = find(&mut made, path)?;
    let folder = transcript.folder();
    fs::create_dir_all(&folder).map_err(|err| explain(&folder, &err))?;
    let name = safe_name(name, 120);
    let (stem, extension) = name.rsplit_once('.').map_or((name.as_str(), ""), |(a, b)| (a, b));
    for copy in 1..10_000 {
        let tried = match (copy, extension) {
            (1, _) => name.clone(),
            (_, "") => format!("{stem}-{copy}"),
            _ => format!("{stem}-{copy}.{extension}"),
        };
        let path = folder.join(&tried);
        match File::create_new(&path) {
            Ok(mut file) => {
                transcript.attached.push(path.clone());
                file.write_all(bytes).map_err(|err| explain(&path, &err))?;
                return Ok(tried);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(explain(&path, &err)),
        }
    }
    Err("too many files with this name".to_owned())
}

/// Takes back an export that was stopped: exactly the files it made.
pub fn discard(path: &str) -> Result<String, String> {
    let mut made = all();
    let at = made.iter().position(|one| one.path == Path::new(path)).ok_or("no such transcript")?;
    let transcript = made.remove(at);
    for file in &transcript.attached {
        let _ = fs::remove_file(file);
    }
    // Only goes when it is empty.
    let _ = fs::remove_dir(transcript.folder());
    fs::remove_file(&transcript.path).map_err(|err| explain(&transcript.path, &err))?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("chat-export-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn names_stay_in_their_folder() {
        assert_eq!(safe_name("../../evil.html", 120), "_.._evil.html");
        assert_eq!(safe_name("a/b\\c:d", 120), "a_b_c_d");
        assert_eq!(safe_name("..", 120), "_");
        assert_eq!(safe_name("con.txt", 120), "_con.txt");
        assert_eq!(safe_name("COM1", 120), "_COM1");
        assert_eq!(safe_name("größe.png", 4), "grö");
        assert_eq!(safe_name("trailing. ", 120), "trailing");
    }

    #[test]
    fn writes_and_takes_back() {
        let root = folder("write");
        let shown = root.to_str().unwrap();
        let first = begin(shown, "Chat", "html").unwrap();
        append(&first, b"one ").unwrap();
        append(&first, b"two").unwrap();
        assert_eq!(attach(&first, "a.png", b"1").unwrap(), "a.png");
        assert_eq!(attach(&first, "a.png", b"2").unwrap(), "a-2.png");
        assert_eq!(fs::read(&first).unwrap(), b"one two");
        let second = begin(shown, "Chat", "html").unwrap();
        assert!(second.ends_with("Chat (2).html"));
        fs::write(root.join("Chat_files/mine.txt"), b"keep").unwrap();
        discard(&first).unwrap();
        discard(&second).unwrap();
        assert!(!Path::new(&first).exists());
        assert!(root.join("Chat_files/mine.txt").exists(), "a file it didn't make is gone");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn touches_only_its_own_files() {
        let root = folder("own");
        let other = root.join("other.html");
        fs::write(&other, b"mine").unwrap();
        assert!(append(other.to_str().unwrap(), b"x").is_err());
        assert!(discard(other.to_str().unwrap()).is_err());
        assert!(begin("relative/path", "a", "html").is_err());
        assert!(begin(root.to_str().unwrap(), "a", "exe").is_err());
        assert_eq!(fs::read(&other).unwrap(), b"mine");
        fs::remove_dir_all(&root).unwrap();
    }
}
