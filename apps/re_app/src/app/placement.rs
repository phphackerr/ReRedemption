//! Where the game's window stands on the desktop.

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::window::Window;

/// Edges in pixels of the desktop: left, top, right and bottom.
type Edges = [i32; 4];

/// Gives the window's contents this size, or what the desktop has room for beside the taskbar,
/// and puts the window in the middle.
pub(super) fn place(window: &Window, wanted: PhysicalSize<u32>) {
    let Some(monitor) = window.current_monitor() else {
        let _ = window.request_inner_size(wanted);
        return;
    };
    let (at, size) = (monitor.position(), monitor.size());
    let whole = [
        at.x,
        at.y,
        at.x + size.width as i32,
        at.y + size.height as i32,
    ];
    let (outer, inner) = (window.outer_size(), window.inner_size());
    let frame = PhysicalSize::new(
        outer.width.saturating_sub(inner.width),
        outer.height.saturating_sub(inner.height),
    );
    #[cfg(windows)]
    let (free, unseen) = desktop(window).unwrap_or((whole, [0; 4]));
    #[cfg(not(windows))]
    let (free, unseen) = (whole, [0; 4]);
    let (position, size) = fit(free, frame, unseen, wanted);
    let _ = window.request_inner_size(size);
    window.set_outer_position(position);
}

/// The place of a window and the size of its contents. `frame` is what the window has around
/// them, and `unseen` the part of it at each edge that does not show.
fn fit(
    free: Edges,
    frame: PhysicalSize<u32>,
    unseen: Edges,
    wanted: PhysicalSize<u32>,
) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let along = |axis: usize, wanted: u32, frame: u32| {
        let seen = frame as i32 - unseen[axis] - unseen[axis + 2];
        let room = free[axis + 2] - free[axis];
        let size = (wanted as i32).min(room - seen).max(1);
        let place = free[axis] + (room - seen - size) / 2 - unseen[axis];
        (place, size as u32)
    };
    let (x, width) = along(0, wanted.width, frame.width);
    let (y, height) = along(1, wanted.height, frame.height);
    (
        PhysicalPosition::new(x, y),
        PhysicalSize::new(width, height),
    )
}

/// The part of the window's monitor that the taskbar leaves free, and the edges of the window
/// that do not show.
#[cfg(windows)]
fn desktop(window: &Window) -> Option<(Edges, Edges)> {
    use windows_sys::Win32::{
        Foundation::RECT,
        Graphics::{
            Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        },
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let handle = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the window is alive, and `info` knows its own size.
    let known = unsafe {
        GetMonitorInfoW(
            MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST),
            &mut info,
        )
    };
    if known == 0 {
        return None;
    }
    let free = info.rcWork;
    let mut seen = RECT::default();
    // SAFETY: the attribute is a rectangle, and the size given is that of one.
    let result = unsafe {
        DwmGetWindowAttribute(
            handle,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut seen).cast(),
            size_of::<RECT>() as u32,
        )
    };
    let (at, size) = (window.outer_position().ok()?, window.outer_size());
    let unseen = if result == 0 {
        [
            seen.left - at.x,
            seen.top - at.y,
            at.x + size.width as i32 - seen.right,
            at.y + size.height as i32 - seen.bottom,
        ]
        .map(|edge| edge.max(0))
    } else {
        [0; 4]
    };
    Some(([free.left, free.top, free.right, free.bottom], unseen))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: PhysicalSize<u32> = PhysicalSize::new(16, 39);
    const UNSEEN: Edges = [7, 0, 7, 7];

    #[test]
    fn a_small_window_stands_in_the_middle_of_the_free_part() {
        let free = [0, 0, 1920, 1032];
        let (at, size) = fit(free, FRAME, UNSEEN, PhysicalSize::new(1280, 720));
        assert_eq!(size, PhysicalSize::new(1280, 720));
        // What shows is 1282 by 752.
        assert_eq!(at, PhysicalPosition::new(319 - 7, 140));
    }

    #[test]
    fn a_window_as_large_as_the_screen_leaves_the_taskbar_alone() {
        let free = [-1280, 48, 0, 1024];
        let (at, size) = fit(free, FRAME, UNSEEN, PhysicalSize::new(1280, 1024));
        assert_eq!(size, PhysicalSize::new(1278, 976 - 32));
        assert_eq!(at, PhysicalPosition::new(-1287, 48));
    }
}
