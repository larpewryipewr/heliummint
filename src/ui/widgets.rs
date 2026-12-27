use super::*;
use gtk::gdk_pixbuf::{InterpType, Pixbuf};
use std::collections::HashMap;

const PATHS: &[(&str, &str)] = include!("../../assets/lucide/paths.rs");
pub const LIME: &str = "#b9f468";
pub const FG: &str = "#aab7c2";

thread_local! {
    static CACHE:RefCell<HashMap<String,Pixbuf>>=RefCell::new(HashMap::new());
    pub static LOGO:Pixbuf=Pixbuf::from_read(std::io::Cursor::new(include_bytes!("../../assets/heliummint.png"))).unwrap();
}

pub fn logo(size: i32) -> gtk::Image {
    LOGO.with(|p| {
        gtk::Image::from_pixbuf(p.scale_simple(size, size, InterpType::Bilinear).as_ref())
    })
}
pub fn pix(name: &str, size: i32, color: &str) -> Pixbuf {
    let key = format!("{name}{size}{color}");
    CACHE.with(|cache|cache.borrow_mut().entry(key).or_insert_with(|| {
        let path=PATHS.iter().find(|(k,_)|*k==name).expect("missing Lucide icon").1;
        let svg=format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#);
        Pixbuf::from_read(std::io::Cursor::new(svg.into_bytes())).unwrap_or_else(|_|LOGO.with(|p|p.scale_simple(size,size,InterpType::Bilinear).unwrap()))
    }).clone())
}
pub fn icon(name: &str, size: i32, color: &str) -> gtk::Image {
    gtk::Image::from_pixbuf(Some(&pix(name, size, color)))
}
pub fn class(w: &impl IsA<gtk::Widget>, name: &str) {
    w.style_context().add_class(name);
}
pub fn active(w: &impl IsA<gtk::Widget>, value: bool) {
    if value {
        class(w, "selected")
    } else {
        w.style_context().remove_class("selected")
    }
}
pub fn row(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, gap)
}
pub fn col(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, gap)
}
pub fn label(text: &str, style: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    if !style.is_empty() {
        class(&l, style)
    }
    l
}
pub fn clipped(text: &str, style: &str, n: i32) -> gtk::Label {
    let l = label(text, style);
    l.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    l.set_max_width_chars(n);
    l
}
pub fn paragraph(text: &str) -> gtk::Label {
    let l = label(text, "caption");
    l.set_line_wrap(true);
    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_max_width_chars(24);
    l
}
pub fn line() -> gtk::Separator {
    gtk::Separator::new(gtk::Orientation::Horizontal)
}
pub fn pack(parent: &gtk::Box, child: &impl IsA<gtk::Widget>) {
    parent.pack_start(child, false, false, 0)
}
pub fn fill(parent: &gtk::Box, child: &impl IsA<gtk::Widget>) {
    parent.pack_start(child, true, true, 0)
}
pub fn space(parent: &gtk::Box) {
    fill(parent, &row(0))
}
pub fn scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let s = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    s.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    s.add(child);
    s
}
pub fn ib(name: &str, tooltip: &str, size: i32) -> gtk::Button {
    let b = gtk::Button::new();
    b.add(&icon(name, size, FG));
    b.set_tooltip_text(Some(tooltip));
    b.set_focus_on_click(false);
    if size < 16 {
        class(&b, "compact")
    }
    b
}
pub fn css(provider: &gtk::CssProvider, data: &str) {
    if let Err(e) = provider.load_from_data(data.as_bytes()) {
        eprintln!("Theme: {e}")
    }
    gtk::StyleContext::add_provider_for_screen(
        &gdk::Screen::default().unwrap(),
        provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 5,
    );
}
pub fn theme() -> Option<sv::StyleScheme> {
    let dir = tempfile::tempdir().ok()?;
    std::fs::write(
        dir.path().join("mint.xml"),
        include_str!("../../assets/mint.xml"),
    )
    .ok()?;
    let manager = sv::StyleSchemeManager::new();
    manager.set_search_path(&[dir.path().to_str()?]);
    manager.scheme("helium-mint")
}
pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl App {
    pub(super) fn click(self: &Rc<Self>, b: &gtk::Button, call: impl Fn(&Rc<Self>) + 'static) {
        let weak = Rc::downgrade(self);
        b.connect_clicked(move |_| {
            if let Some(app) = weak.upgrade() {
                call(&app)
            }
        });
    }
    pub(super) fn button(
        self: &Rc<Self>,
        svg: &str,
        tip: &str,
        call: impl Fn(&Rc<Self>) + 'static,
    ) -> gtk::Button {
        let b = ib(svg, tip, 17);
        self.click(&b, call);
        b
    }

    pub(super) fn message(&self, text: &str) {
        let d = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Info,
            gtk::ButtonsType::Close,
            text,
        );
        d.set_title("Helium Mint");
        d.run();
        d.close();
    }
    pub(super) fn ask(&self, text: &str, accept: &str, discard: bool) -> gtk::ResponseType {
        use gtk::ResponseType::*;
        let d = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Question,
            gtk::ButtonsType::None,
            text,
        );
        d.add_button("Отмена", Cancel);
        if discard {
            d.add_button("Не сохранять", No);
        }
        d.add_button(accept, Accept);
        d.set_default_response(Cancel);
        let r = d.run();
        d.close();
        r
    }
    pub(super) fn pick(
        &self,
        action: gtk::FileChooserAction,
        default: Option<&str>,
    ) -> Option<PathBuf> {
        let (title, ok) = match action {
            gtk::FileChooserAction::Save => ("Сохранить как", "Сохранить"),
            gtk::FileChooserAction::SelectFolder => ("Открыть папку", "Открыть"),
            _ => ("Открыть файл", "Открыть"),
        };
        let d = gtk::FileChooserDialog::new(Some(title), Some(&self.window), action);
        d.add_buttons(&[
            ("Отмена", gtk::ResponseType::Cancel),
            (ok, gtk::ResponseType::Accept),
        ]);
        d.set_default_response(gtk::ResponseType::Accept);
        d.set_current_folder(&self.root);
        if let Some(s) = default {
            d.set_current_name(s);
        }
        d.set_do_overwrite_confirmation(true);
        let path = if d.run() == gtk::ResponseType::Accept {
            d.filename()
        } else {
            None
        };
        d.close();
        path
    }
    pub(super) fn status(&self, text: &str) {
        self.notice.set_text(text);
        self.notice.set_tooltip_text(Some(text));
    }
    pub(super) fn copy(&self, text: &str) {
        let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        cb.set_text(text);
        cb.store();
        self.status("Скопировано");
    }
}
