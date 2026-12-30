//! A native child window inside the main window. mpv renders video into it,
//! and we move/resize it each frame to match the video area of the egui layout.

use std::ffi::c_void;

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *const c_void,
    ) -> isize;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32)
        -> i32;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn DestroyWindow(hwnd: isize) -> i32;
    fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
}

const GWL_STYLE: i32 = -16;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SW_HIDE: i32 = 0;

pub struct VideoSurface {
    pub hwnd: isize,
    last: (i32, i32, i32, i32),
    visible: bool,
}

impl VideoSurface {
    pub fn new(parent: isize) -> Option<Self> {
        unsafe {
            // Stop the parent's OpenGL surface from painting over the child.
            let style = GetWindowLongPtrW(parent, GWL_STYLE);
            SetWindowLongPtrW(parent, GWL_STYLE, style | WS_CLIPCHILDREN as isize);

            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                0,
                0,
                16,
                16,
                parent,
                0,
                0,
                std::ptr::null(),
            );
            if hwnd == 0 {
                None
            } else {
                Some(Self {
                    hwnd,
                    last: (0, 0, 0, 0),
                    visible: true,
                })
            }
        }
    }

    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let rect = (x, y, w.max(1), h.max(1));
        if rect != self.last || !self.visible {
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    0,
                    rect.0,
                    rect.1,
                    rect.2,
                    rect.3,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            self.last = rect;
            self.visible = true;
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }
}

impl Drop for VideoSurface {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
