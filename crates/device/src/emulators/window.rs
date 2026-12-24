//! Hides the window an emulator plays in, and shows it again. The game goes on without it, and
//! the bot looks through adb.

use super::processes::Process;
use super::{ask, words};
use crate::{Error, Result};

/// Hides or shows everything a process has on the screen. Afterwards a Mac says whether it's
/// hidden, and Windows whether there was a window.
fn command(process: &Process, hide: bool) -> (&'static str, Vec<String>) {
    let id = process.id;
    if cfg!(windows) {
        // 0 hides, 5 shows. A hidden window isn't the process's main one any more, so all of its
        // windows with a title are asked for.
        let how = if hide { 0 } else { 5 };
        let script = format!(
            "Add-Type -TypeDefinition 'using System; using System.Text; \
             using System.Runtime.InteropServices; public static class W {{ \
             delegate bool Each(IntPtr w, IntPtr l); \
             [DllImport(\"user32.dll\")] static extern bool EnumWindows(Each e, IntPtr l); \
             [DllImport(\"user32.dll\")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p); \
             [DllImport(\"user32.dll\")] static extern int GetWindowTextLength(IntPtr w); \
             [DllImport(\"user32.dll\")] static extern bool ShowWindowAsync(IntPtr w, int n); \
             public static bool Set(uint id, int how) {{ bool any = false; \
             EnumWindows((w, l) => {{ uint p; GetWindowThreadProcessId(w, out p); \
             if (p == id && GetWindowTextLength(w) > 0) {{ ShowWindowAsync(w, how); any = true; }} \
             return true; }}, IntPtr.Zero); return any; }} }}'; [W]::Set({id}, {how})"
        );
        let mut all = words("-NoProfile -NonInteractive -Command");
        all.push(script);
        return ("powershell.exe", all);
    }
    let what = if hide { "hide" } else { "unhide" };
    let script = format!(
        "ObjC.import('AppKit'); \
         const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier({id}); \
         app.{what}; delay(0.5); app.hidden == {hide}"
    );
    let all = words("-l JavaScript -e").into_iter().chain([script]);
    ("/usr/bin/osascript", all.collect())
}

pub async fn set(process: &Process, hide: bool) -> Result<()> {
    let (program, arguments) = command(process, hide);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let said = ask(program.as_ref(), &arguments).await.unwrap_or_default();
    if said.trim().eq_ignore_ascii_case("true") {
        Ok(())
    } else {
        Err(Error::Odd(
            "Can't hide or show the emulator's window".into(),
        ))
    }
}
