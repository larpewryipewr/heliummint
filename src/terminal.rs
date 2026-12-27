//! GTK3 VTE. This small boundary only passes argv arrays, never a shell string.
//! Calls are confined to the GTK main thread.
use gtk::{
    glib::{self, translate::*},
    prelude::*,
};
use std::{
    env,
    ffi::{c_char, c_int, c_long, c_void, CStr, CString},
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    ptr,
};

pub const AGENTS: [(&str, &str, &[&str], &str); 4] = [
    ("Codex", "SquareCode", &["codex"], "#8cdaca"),
    ("Claude Code", "Sparkles", &["claude"], "#f5a781"),
    (
        "Helium Code",
        "Snowflake",
        &["helium", "defcode", "defcode-rs"],
        "#8acbff",
    ),
    ("OpenCode", "SquareTerminal", &["opencode"], "#d7b6fc"),
];

pub fn locate(names: &[&str]) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    names.iter().find_map(|name| {
        env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(name))
            .find(|f| {
                f.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    })
}

type Widget = *mut gtk::ffi::GtkWidget;
type Callback = unsafe extern "C" fn(Widget, c_int, *mut glib::ffi::GError, *mut c_void);
#[link(name = "vte-2.91")]
extern "C" {
    fn vte_terminal_new() -> Widget;
    fn vte_terminal_spawn_async(
        terminal: Widget,
        pty_flags: c_int,
        cwd: *const c_char,
        argv: *mut *mut c_char,
        envv: *mut *mut c_char,
        flags: c_int,
        setup: Option<unsafe extern "C" fn(*mut c_void)>,
        data: *mut c_void,
        destroy: Option<unsafe extern "C" fn(*mut c_void)>,
        timeout: c_int,
        cancellable: *mut c_void,
        callback: Callback,
        context: *mut c_void,
    );
    fn vte_terminal_set_scrollback_lines(terminal: Widget, lines: c_long);
    fn vte_terminal_set_colors(
        terminal: Widget,
        fg: *const gtk::gdk::ffi::GdkRGBA,
        bg: *const gtk::gdk::ffi::GdkRGBA,
        colors: *const gtk::gdk::ffi::GdkRGBA,
        size: usize,
    );
    fn vte_terminal_feed(terminal: Widget, data: *const c_char, size: isize);
    fn vte_terminal_copy_clipboard_format(terminal: Widget, format: c_int);
    fn vte_terminal_paste_clipboard(terminal: Widget);
}

unsafe extern "C" fn spawned(
    term: Widget,
    _pid: c_int,
    err: *mut glib::ffi::GError,
    _data: *mut c_void,
) {
    if !term.is_null() && !err.is_null() {
        let msg = CStr::from_ptr((*err).message).to_bytes();
        vte_terminal_feed(term, msg.as_ptr().cast(), msg.len() as isize);
    }
}

pub fn spawn(
    root: &Path,
    exe: &Path,
    args: &[PathBuf],
    active: Option<(PathBuf, i32)>,
) -> gtk::Widget {
    let cwd = CString::new(root.as_os_str().as_bytes()).unwrap();
    let command = std::iter::once(exe)
        .chain(args.iter().map(PathBuf::as_path))
        .map(|s| CString::new(s.as_os_str().as_bytes()).unwrap())
        .collect::<Vec<_>>();
    let mut argv = command
        .iter()
        .map(|s| s.as_ptr().cast_mut())
        .chain([ptr::null_mut()])
        .collect::<Vec<_>>();
    let (path, line) = active.unwrap_or_default();
    let variables = [("HELIUM_MINT_ROOT", root), ("HELIUM_MINT_FILE", &path)]
        .iter()
        .map(|(key, value)| {
            let mut s = format!("{key}=").into_bytes();
            s.extend_from_slice(value.as_os_str().as_bytes());
            CString::new(s).unwrap()
        })
        .chain([CString::new(format!("HELIUM_MINT_LINE={line}")).unwrap()])
        .collect::<Vec<_>>();
    let mut envv = variables
        .iter()
        .map(|s| s.as_ptr().cast_mut())
        .chain([ptr::null_mut()])
        .collect::<Vec<_>>();
    let fg = gtk::gdk::RGBA::parse("#d4dfe2").unwrap();
    let bg = gtk::gdk::RGBA::parse("#111417").unwrap();
    // VTE copies cwd, argv and envv before returning. from_glib_none sinks the
    // floating reference returned by vte_terminal_new.
    unsafe {
        let raw = vte_terminal_new();
        let widget: gtk::Widget = from_glib_none(raw);
        vte_terminal_set_scrollback_lines(raw, 2000);
        vte_terminal_set_colors(
            raw,
            fg.to_glib_none().0,
            bg.to_glib_none().0,
            ptr::null(),
            0,
        );
        vte_terminal_spawn_async(
            raw,
            0,
            cwd.as_ptr(),
            argv.as_mut_ptr(),
            envv.as_mut_ptr(),
            0,
            None,
            ptr::null_mut(),
            None,
            10000,
            ptr::null_mut(),
            spawned,
            ptr::null_mut(),
        );
        widget.connect_key_press_event(|term, event| {
            use gtk::gdk::ModifierType as M;
            if event.state().contains(M::CONTROL_MASK | M::SHIFT_MASK) {
                match event.keyval().to_unicode().map(|c| c.to_ascii_lowercase()) {
                    Some('c') => {
                        vte_terminal_copy_clipboard_format(term.as_ptr(), 1);
                        return glib::Propagation::Stop;
                    }
                    Some('v') => {
                        vte_terminal_paste_clipboard(term.as_ptr());
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        });
        widget
    }
}
