//! Writes transcripts to disk.
//!
//! Plugins run in a sandbox that has no files, so this library does the one thing the sandbox
//! can't: it makes new files in the folder the user picked and shows them afterwards. It never
//! reads, changes or replaces a file it didn't make itself.
//!
//! Sunbird calls the `chat_export_*` functions with one block of bytes whose fields end in a NUL
//! byte. Each answers `+value` when it worked and `-reason` when it didn't.

mod save;
mod shell;

use std::ffi::c_void;
use std::panic::catch_unwind;

type Reply = unsafe extern "C" fn(slot: *mut c_void, bytes: *const u8, len: usize);

/// Takes the next field off a call's bytes.
fn field<'a>(rest: &mut &'a [u8]) -> Result<&'a str, String> {
    let end = rest.iter().position(|byte| *byte == 0).ok_or("a field is missing")?;
    let text = std::str::from_utf8(&rest[..end]).map_err(|_| "a field isn't UTF-8")?;
    *rest = &rest[end + 1..];
    Ok(text)
}

/// Runs a call and answers it. A panic must not reach Discord, so it becomes an answer too.
///
/// # Safety
/// `arg` points at `len` readable bytes, and `reply` takes `slot`.
unsafe fn answer(
    arg: *const u8,
    len: usize,
    reply: Reply,
    slot: *mut c_void,
    run: fn(&[u8]) -> Result<String, String>,
) {
    let bytes = if arg.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller passes `len` readable bytes that outlive this call.
        unsafe { std::slice::from_raw_parts(arg, len) }
    };
    let text = match catch_unwind(|| run(bytes)) {
        Ok(Ok(value)) => format!("+{value}"),
        Ok(Err(reason)) => format!("-{reason}"),
        Err(_) => "-the file writer failed".to_owned(),
    };
    // SAFETY: `reply` copies the bytes before it returns.
    unsafe { reply(slot, text.as_ptr(), text.len()) };
}

macro_rules! calls {
    ($($(#[$doc:meta])* $name:ident => $run:expr;)*) => {$(
        $(#[$doc])*
        ///
        /// # Safety
        /// Only Sunbird calls this, with `len` readable bytes at `arg` and a `reply` for `slot`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(arg: *const u8, len: usize, reply: Reply, slot: *mut c_void) {
            // SAFETY: passed on from the caller.
            unsafe { answer(arg, len, reply, slot, $run) }
        }
    )*};
}

calls! {
    /// `root`, `stem`, `extension`: makes an empty transcript and answers its path.
    chat_export_begin => |mut arg| {
        let (root, stem, extension) = (field(&mut arg)?, field(&mut arg)?, field(&mut arg)?);
        save::begin(root, stem, extension)
    };
    /// `transcript`, then bytes: adds them to its end.
    chat_export_append => |mut arg| {
        let transcript = field(&mut arg)?;
        save::append(transcript, arg)
    };
    /// `transcript`, `name`, then bytes: saves a file beside it and answers the name it got.
    chat_export_attach => |mut arg| {
        let (transcript, name) = (field(&mut arg)?, field(&mut arg)?);
        save::attach(transcript, name, arg)
    };
    /// `transcript`: deletes it again, with the files beside it.
    chat_export_discard => |mut arg| save::discard(field(&mut arg)?);
    /// `transcript`: opens it in the program for its kind.
    chat_export_open => |mut arg| shell::open(save::made(field(&mut arg)?)?);
    /// `transcript`: shows it in the file manager.
    chat_export_reveal => |mut arg| shell::reveal(save::made(field(&mut arg)?)?);
}

/// Sunbird calls this first. There is nothing to set up.
#[unsafe(no_mangle)]
pub const extern "C" fn sunbird_native_init(_api: *const c_void) -> i32 {
    0
}
