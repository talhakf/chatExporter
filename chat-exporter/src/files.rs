//! Saving, through the small native library that ships with the plugin.

use std::cell::Cell;

use crate::discord::Fail;
use crate::sunbird::plugin::host::running_on;
use crate::sunbird::plugin::native;
use crate::sunbird::plugin::types::Platform;

/// Where each release keeps its libraries.
const RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/download/v", env!("CARGO_PKG_VERSION"), "/");

/// A library's file name and SHA-256, which `scripts/build.mjs` hands to the build.
type Library = (&'static str, Option<&'static str>);

const WINDOWS: &[Library] = &[
    ("file-writer-windows-x86_64.dll", option_env!("FILE_WRITER_WINDOWS_X86_64")),
    ("file-writer-windows-aarch64.dll", option_env!("FILE_WRITER_WINDOWS_AARCH64")),
];
const LINUX: &[Library] = &[
    ("file-writer-linux-x86_64.so", option_env!("FILE_WRITER_LINUX_X86_64")),
    ("file-writer-linux-aarch64.so", option_env!("FILE_WRITER_LINUX_AARCH64")),
];
/// One file for both kinds of Mac.
const MACOS: &[Library] = &[("file-writer-macos.dylib", option_env!("FILE_WRITER_MACOS"))];

thread_local! {
    static LIBRARY: Cell<Option<u32>> = const { Cell::new(None) };
}

async fn library() -> Result<u32, Fail> {
    if let Some(id) = LIBRARY.get() {
        return Ok(id);
    }
    let libraries = match running_on() {
        Platform::Windows => WINDOWS,
        Platform::Linux => LINUX,
        Platform::Macos => MACOS,
        Platform::Android | Platform::Ios => &[],
    };
    // Plugins can't ask which processor they run on, so the rarer one is tried second.
    let mut last = Fail::Save("this build has no file writer for your system".to_owned());
    for (name, sha256) in libraries {
        let Some(sha256) = sha256 else { continue };
        match native::load(format!("{RELEASE}{name}"), (*sha256).to_owned()).await {
            Ok(id) => {
                LIBRARY.set(Some(id));
                return Ok(id);
            }
            Err(reason) if asks(&reason) => return Err(Fail::NotAllowed),
            Err(reason) => last = Fail::Save(reason),
        }
    }
    Err(last)
}

/// Whether Sunbird is asking the user about native code, for the plugin or for this library.
fn asks(reason: &str) -> bool {
    reason.contains("hasn't allowed") || reason.contains("to allow native code")
}

fn call(library: u32, name: &str, fields: &[&str], bytes: &[u8]) -> Result<String, Fail> {
    let mut arg = Vec::with_capacity(bytes.len() + 256);
    for field in fields {
        arg.extend(field.bytes().filter(|byte| *byte != 0));
        arg.push(0);
    }
    arg.extend_from_slice(bytes);
    let answer = native::call(library, name, &arg).map_err(Fail::Save)?.unwrap_or_default();
    let answer = String::from_utf8_lossy(&answer);
    match answer.split_at_checked(1) {
        Some(("+", value)) => Ok(value.to_owned()),
        Some(("-", reason)) => Err(Fail::Save(reason.to_owned())),
        _ => Err(Fail::Save("no answer".to_owned())),
    }
}

/// A transcript on disk.
#[derive(Clone, Debug)]
pub struct File {
    library: u32,
    pub path: String,
}

impl File {
    pub async fn begin(folder: &str, stem: &str, extension: &str) -> Result<Self, Fail> {
        let library = library().await?;
        let path = call(library, "chat_export_begin", &[folder, stem, extension], &[])?;
        Ok(Self { library, path })
    }

    pub fn write(&self, text: &str) -> Result<(), Fail> {
        call(self.library, "chat_export_append", &[&self.path], text.as_bytes()).map(drop)
    }

    /// Saves a file beside the transcript and answers the name it got.
    pub fn attach(&self, name: &str, bytes: &[u8]) -> Result<String, Fail> {
        call(self.library, "chat_export_attach", &[&self.path, name], bytes)
    }

    /// The name of the folder attached files go to.
    pub fn folder(&self) -> String {
        let name = self.path.rsplit(['/', '\\']).next().unwrap_or_default();
        format!("{}_files", name.rsplit_once('.').map_or(name, |(stem, _)| stem))
    }

    pub fn discard(&self) {
        let _ = call(self.library, "chat_export_discard", &[&self.path], &[]);
    }

    pub fn open(&self) -> Result<(), Fail> {
        call(self.library, "chat_export_open", &[&self.path], &[]).map(drop)
    }

    pub fn reveal(&self) -> Result<(), Fail> {
        call(self.library, "chat_export_reveal", &[&self.path], &[]).map(drop)
    }
}
