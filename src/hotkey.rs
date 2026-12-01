//! Global F12 watcher for X11/XWayland game sessions. Work: djultra64.
//!
//! XRecord is used first because SDL can hold an active keyboard grab in
//! fullscreen, which blocks a normal passive XGrabKey hotkey. XGrabKey remains
//! as a fallback for servers without the RECORD extension.

use crate::install::Shared;
use std::env;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use std::thread;
use std::time::Duration;

const XK_F12: c_ulong = 0xffbf;
const ANY_MODIFIER: c_uint = 1 << 15;
const KEY_PRESS: c_int = 2;
const KEY_PRESS_MASK: c_long = 1 << 0;
const GRAB_MODE_ASYNC: c_int = 1;

const XRECORD_ALL_CLIENTS: c_ulong = 3;
const XRECORD_FROM_SERVER: c_int = 0;
const WIRE_KEY_PRESS: u8 = 2;

#[link(name = "X11")]
extern "C" {
    fn XOpenDisplay(display_name: *const c_char) -> *mut c_void;
    fn XDefaultRootWindow(display: *mut c_void) -> c_ulong;
    fn XKeysymToKeycode(display: *mut c_void, keysym: c_ulong) -> c_uint;
    fn XGrabKey(
        display: *mut c_void,
        keycode: c_int,
        modifiers: c_uint,
        grab_window: c_ulong,
        owner_events: c_int,
        pointer_mode: c_int,
        keyboard_mode: c_int,
    ) -> c_int;
    fn XUngrabKey(display: *mut c_void, keycode: c_int, modifiers: c_uint, grab_window: c_ulong)
        -> c_int;
    fn XSelectInput(display: *mut c_void, window: c_ulong, event_mask: c_long) -> c_int;
    fn XPending(display: *mut c_void) -> c_int;
    fn XNextEvent(display: *mut c_void, event: *mut c_void) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
    fn XCloseDisplay(display: *mut c_void) -> c_int;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XRecordRange8 {
    first: u8,
    last: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XRecordRange16 {
    first: u16,
    last: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XRecordExtRange {
    ext_major: XRecordRange8,
    ext_minor: XRecordRange16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XRecordRange {
    core_requests: XRecordRange8,
    core_replies: XRecordRange8,
    ext_requests: XRecordExtRange,
    ext_replies: XRecordExtRange,
    delivered_events: XRecordRange8,
    device_events: XRecordRange8,
    errors: XRecordRange8,
    client_started: c_int,
    client_died: c_int,
}

#[repr(C)]
struct XRecordInterceptData {
    id_base: c_ulong,
    server_time: c_ulong,
    client_seq: c_ulong,
    category: c_int,
    client_swapped: c_int,
    data: *mut c_uchar,
    data_len: c_ulong,
}

struct RecordClosure {
    shared: *const Shared,
    keycode: c_uint,
}

type XRecordInterceptProc = unsafe extern "C" fn(*mut c_void, *mut XRecordInterceptData);

#[link(name = "Xtst")]
extern "C" {
    fn XRecordQueryVersion(display: *mut c_void, major: *mut c_int, minor: *mut c_int) -> c_int;
    fn XRecordCreateContext(
        display: *mut c_void,
        datum_flags: c_int,
        clients: *mut c_ulong,
        nclients: c_int,
        ranges: *const *mut XRecordRange,
        nranges: c_int,
    ) -> c_ulong;
    fn XRecordEnableContextAsync(
        display: *mut c_void,
        context: c_ulong,
        callback: Option<XRecordInterceptProc>,
        closure: *mut c_void,
    ) -> c_int;
    fn XRecordProcessReplies(display: *mut c_void);
    fn XRecordDisableContext(display: *mut c_void, context: c_ulong) -> c_int;
    fn XRecordFreeContext(display: *mut c_void, context: c_ulong) -> c_int;
    fn XRecordFreeData(data: *mut XRecordInterceptData);
}

unsafe extern "C" fn on_record_event(closure: *mut c_void, data: *mut XRecordInterceptData) {
    if data.is_null() {
        return;
    }

    if !closure.is_null() && !(*data).data.is_null() && (*data).data_len >= 1 {
        let ctx = &*(closure as *const RecordClosure);
        let bytes = std::slice::from_raw_parts((*data).data, 4);
        // XRecordFromServer data is the raw X wire event: byte 0 is the event
        // type and byte 1 is the detail (keycode for key events).
        if (*data).category == XRECORD_FROM_SERVER
            && bytes[0] == WIRE_KEY_PRESS
            && c_uint::from(bytes[1]) == ctx.keycode
        {
            (&*ctx.shared).kill_children();
        }
    }

    XRecordFreeData(data);
}

fn open_display() -> Result<(CString, *mut c_void), String> {
    let display_name = env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    let name = CString::new(display_name).map_err(|e| format!("Invalid DISPLAY: {e}"))?;
    let display = unsafe { XOpenDisplay(name.as_ptr()) };
    if display.is_null() {
        return Err("Cannot open X display for F12 hotkey".into());
    }
    Ok((name, display))
}

fn record_watch(shared: &Shared) -> Result<(), String> {
    let (_name, display) = open_display()?;
    let mut major = 0;
    let mut minor = 0;
    if unsafe { XRecordQueryVersion(display, &mut major, &mut minor) } == 0 {
        unsafe { XCloseDisplay(display) };
        return Err("X RECORD extension is unavailable".into());
    }

    let keycode = unsafe { XKeysymToKeycode(display, XK_F12) };
    if keycode == 0 {
        unsafe { XCloseDisplay(display) };
        return Err("X display has no F12 keycode".into());
    }

    let mut range: XRecordRange = unsafe { std::mem::zeroed() };
    range.device_events.first = WIRE_KEY_PRESS;
    range.device_events.last = 3; // KeyRelease
    let mut clients: c_ulong = XRECORD_ALL_CLIENTS;
    let ranges: [*mut XRecordRange; 1] = [&mut range as *mut XRecordRange];
    let context = unsafe {
        XRecordCreateContext(
            display,
            0,
            &mut clients,
            1,
            ranges.as_ptr(),
            1,
        )
    };
    if context == 0 {
        unsafe { XCloseDisplay(display) };
        return Err("Cannot create X RECORD context".into());
    }

    let closure = RecordClosure {
        shared: shared as *const Shared,
        keycode,
    };
    let enabled = unsafe {
        XRecordEnableContextAsync(
            display,
            context,
            Some(on_record_event),
            &closure as *const RecordClosure as *const c_void as *mut c_void,
        )
    };
    if enabled == 0 {
        unsafe {
            XRecordFreeContext(display, context);
            XCloseDisplay(display);
        }
        return Err("Cannot enable X RECORD context".into());
    }

    while shared
        .runtime
        .lock()
        .map(|runtime| runtime.game_running)
        .unwrap_or(false)
    {
        unsafe { XRecordProcessReplies(display) };
        thread::sleep(Duration::from_millis(50));
    }

    unsafe {
        XRecordDisableContext(display, context);
        XRecordFreeContext(display, context);
        XCloseDisplay(display);
    }
    Ok(())
}

fn grab_watch(shared: &Shared) -> Result<(), String> {
    let (_name, display) = open_display()?;
    unsafe {
        let root = XDefaultRootWindow(display);
        let keycode = XKeysymToKeycode(display, XK_F12) as c_int;
        if keycode == 0 {
            XCloseDisplay(display);
            return Err("X display has no F12 keycode".into());
        }
        XSelectInput(display, root, KEY_PRESS_MASK);
        XGrabKey(
            display,
            keycode,
            ANY_MODIFIER,
            root,
            0,
            GRAB_MODE_ASYNC,
            GRAB_MODE_ASYNC,
        );
        XFlush(display);

        loop {
            let running = shared
                .runtime
                .lock()
                .map(|runtime| runtime.game_running)
                .unwrap_or(false);
            if !running {
                break;
            }
            if XPending(display) > 0 {
                let mut event = [0u8; 192];
                XNextEvent(display, event.as_mut_ptr() as *mut c_void);
                let event_type = std::ptr::read_unaligned(event.as_ptr() as *const c_int);
                if event_type == KEY_PRESS {
                    shared.kill_children();
                    break;
                }
            }
            thread::sleep(Duration::from_millis(80));
        }

        XUngrabKey(display, keycode, ANY_MODIFIER, root);
        XFlush(display);
        XCloseDisplay(display);
    }
    Ok(())
}

pub fn spawn_f12_watcher(shared: Shared) {
    thread::spawn(move || {
        if let Err(record_error) = record_watch(&shared) {
            eprintln!("XRecord F12 hotkey unavailable: {record_error}; using fallback");
            if let Err(error) = grab_watch(&shared) {
                eprintln!("F12 hotkey unavailable: {error}");
            }
        }
    });
}
