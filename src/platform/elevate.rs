/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 19:29:51.982558
+ Revised: 	2026/12/25 02:49:51.413963
*/

//! Running this program again with administrator rights, for a folder only an administrator may write, and the one
//! thing such a run needs besides files: having the old program, still in use, deleted at the next restart. Only
//! Windows has either; elsewhere both answer that they aren't supported.

use std::io;
use std::path::Path;

/// The Windows error for a no to the administrator prompt (`ERROR_CANCELLED`).
const DECLINED: i32 = 1223;
/// The one it gives where a policy refuses without asking (`ERROR_ACCESS_DISABLED_BY_POLICY`).
const REFUSED_BY_POLICY: i32 = 1260;

/// Runs `program` with `arguments` as an administrator, waits for it and returns its exit code. A no to the prompt is
/// an error [`is_declined`] recognises.
pub fn run(program: &Path, arguments: &[String]) -> io::Result<u32> {
    let line = arguments.iter().map(|argument| quoted(argument)).collect::<Vec<_>>().join(" ");
    system::run(program, &line)
}

/// Whether the elevated run never started because the user said no, or a policy says no for them.
pub fn is_declined(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(DECLINED | REFUSED_BY_POLICY))
}

/// Has the system delete `path` as it next starts. It needs administrator rights.
pub fn delete_at_restart(path: &Path) -> io::Result<()> {
    system::delete_at_restart(path)
}

/// `argument` quoted so Windows' own parser reads it back unchanged: quotes are escaped, and backslashes before a
/// quote are doubled.
fn quoted(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"']) {
        return argument.to_owned();
    }
    let mut text = String::from('"');
    let mut backslashes = 0;
    for ch in argument.chars() {
        if ch == '\\' {
            backslashes += 1;
            continue;
        }
        let written = if ch == '"' { backslashes * 2 + 1 } else { backslashes };
        text.extend(std::iter::repeat_n('\\', written));
        text.push(ch);
        backslashes = 0;
    }
    text.extend(std::iter::repeat_n('\\', backslashes * 2));
    text.push('"');
    text
}

#[cfg(windows)]
mod system {
    use std::ffi::OsStr;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    /// `ShellExecuteExW` with the `runas` verb, then a wait without a time limit: the prompt may stay open, and no
    /// moment is safe to stop waiting while the other run may still replace the program.
    pub fn run(program: &Path, line: &str) -> io::Result<u32> {
        let process = start(&wide(program.as_os_str()), &wide(OsStr::new(line)))?;
        let code = wait(process);
        // SAFETY: the handle is ours (SEE_MASK_NOCLOSEPROCESS) and is closed once, here, after its last use.
        #[expect(unsafe_code, reason = "releases the process handle ShellExecuteExW returned")]
        let closed = unsafe { CloseHandle(process) };
        if closed == 0 && code.is_ok() {
            return Err(io::Error::last_os_error());
        }
        code
    }

    pub fn delete_at_restart(path: &Path) -> io::Result<()> {
        let path = wide(path.as_os_str());
        // SAFETY: a NUL-terminated path that outlives the call; no destination means delete.
        #[expect(unsafe_code, reason = "the system's only way to delete a file at the next restart")]
        let planned = unsafe { MoveFileExW(path.as_ptr(), ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
        if planned == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }

    /// NUL-terminated UTF-16, as Win32 takes strings.
    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(Some(0)).collect()
    }

    fn start(program: &[u16], line: &[u16]) -> io::Result<HANDLE> {
        let verb = wide(OsStr::new("runas"));
        // SAFETY: integers and null pointers only, for which all zeros is a valid value.
        #[expect(unsafe_code, reason = "a zeroed plain-data struct, filled in below")]
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(io::Error::other)?;
        // no error box of Windows' own (the prompt still shows): it would hold this call until somebody closes it
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = verb.as_ptr();
        info.lpFile = program.as_ptr();
        info.lpParameters = line.as_ptr();
        info.nShow = SW_HIDE;
        // SAFETY: `info` is filled in, and each string is NUL-terminated and lives until the call returns.
        #[expect(unsafe_code, reason = "the one call that runs a program as an administrator")]
        let started = unsafe { ShellExecuteExW(&raw mut info) };
        if started == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.hProcess.is_null() {
            return Err(io::Error::other("it started without a process to wait for"));
        }
        Ok(info.hProcess)
    }

    fn wait(process: HANDLE) -> io::Result<u32> {
        // SAFETY: an open process handle.
        #[expect(unsafe_code, reason = "waits for the process started above")]
        let waited = unsafe { WaitForSingleObject(process, INFINITE) };
        if waited != WAIT_OBJECT_0 {
            return Err(io::Error::last_os_error());
        }
        let mut code = 0;
        // SAFETY: the handle is still open, and `code` is a valid u32 to write to.
        #[expect(unsafe_code, reason = "reads the exit code of the process waited for above")]
        let read = unsafe { GetExitCodeProcess(process, &raw mut code) };
        if read == 0 { Err(io::Error::last_os_error()) } else { Ok(code) }
    }
}

#[cfg(not(windows))]
mod system {
    use std::io;
    use std::path::Path;

    pub fn run(_program: &Path, _line: &str) -> io::Result<u32> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    pub fn delete_at_restart(_path: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_arguments_that_need_it_are_quoted() {
        assert_eq!(quoted("--replace-installed"), "--replace-installed");
        assert_eq!(quoted(r"C:\a b\c"), r#""C:\a b\c""#);
        assert_eq!(quoted(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(quoted(r#"say \"hi""#), r#""say \\\"hi\"""#);
        assert_eq!(quoted(""), r#""""#);
    }

    #[test]
    fn only_a_no_to_the_prompt_is_declined() {
        for code in [1223, 1260] {
            assert!(is_declined(&io::Error::from_raw_os_error(code)), "{code}");
        }
        assert!(!is_declined(&io::Error::from(io::ErrorKind::PermissionDenied)));
    }
}
