//! The console window that Windows opens for a program started from a folder.

use std::sync::OnceLock;

static PRESENT: OnceLock<bool> = OnceLock::new();

/// Whether what is written to the console can be read by anybody.
pub(super) fn present() -> bool {
    *PRESENT.get().unwrap_or(&true)
}

/// Closes the console if it was opened for this program alone.
pub(super) fn leave_own() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
        let mut processes = [0; 2];
        // SAFETY: the list has room for as many entries as it is said to have.
        let count = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), 2) };
        if count == 1 {
            // SAFETY: takes no arguments and only affects this process.
            unsafe { FreeConsole() };
        }
        let _ = PRESENT.set(count > 1);
    }
}
