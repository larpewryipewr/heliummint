mod agents;
mod editor;
mod project;
mod widgets;

use crate::{files, mcp, terminal};
use editor::Doc;
use gtk::{gdk, gio, glib, prelude::*};
use sourceview4::{self as sv, prelude::*};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use widgets::*;

struct App {
    root: PathBuf,
    window: gtk::Window,
    rail: gtk::Box,
    explorer: gtk::Button,
    magnifier: gtk::Button,
    assistant: gtk::Button,
    left: gtk::Stack,
    tree: gtk::TreeView,
    store: gtk::TreeStore,
    query: gtk::Entry,
    results: gtk::ListBox,
    hit_count: gtk::Label,
    content: Cell<bool>,
    search_id: Arc<AtomicU64>,
    center: gtk::Stack,
    edit: gtk::Box,
    tabs: gtk::Notebook,
    docs: RefCell<Vec<Rc<Doc>>>,
    serial: Cell<u32>,
    findbar: gtk::Box,
    query_text: gtk::Entry,
    replacement: gtk::Entry,
    right: gtk::Box,
    terminal: gtk::Notebook,
    vertical: gtk::Paned,
    notice: gtk::Label,
    position: gtk::Label,
    language: gtk::Label,
    encoding: gtk::Label,
    mcp_status: gtk::Label,
    access: gtk::Switch,
    bridge: RefCell<Option<mcp::Bridge>>,
    reviewing: Cell<bool>,
    font: gtk::CssProvider,
    size: Cell<i32>,
    wrap: Cell<bool>,
    scheme: Option<sv::StyleScheme>,
}

pub fn launch(root: PathBuf, paths: Vec<PathBuf>) {
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
        settings.set_gtk_enable_animations(false);
    }
    css(
        &gtk::CssProvider::new(),
        include_str!("../../assets/mint.css"),
    );
    let store = gtk::TreeStore::new(&[
        gtk::gdk_pixbuf::Pixbuf::static_type(),
        String::static_type(),
        String::static_type(),
        bool::static_type(),
    ]);
    let app = Rc::new(App {
        root,
        window: gtk::Window::new(gtk::WindowType::Toplevel),
        rail: col(7),
        explorer: ib("Files", "Проводник  Ctrl+Shift+E", 20),
        magnifier: ib("Search", "Поиск в проекте  Ctrl+Shift+F", 20),
        assistant: ib("Bot", "Ассистенты и MCP  Ctrl+Alt+A", 21),
        left: gtk::Stack::new(),
        tree: gtk::TreeView::with_model(&store),
        store,
        query: gtk::Entry::new(),
        results: gtk::ListBox::new(),
        hit_count: label("", "caption"),
        content: Cell::new(false),
        search_id: Arc::new(AtomicU64::new(0)),
        center: gtk::Stack::new(),
        edit: col(0),
        tabs: gtk::Notebook::new(),
        docs: RefCell::new(vec![]),
        serial: Cell::new(0),
        findbar: row(5),
        query_text: gtk::Entry::new(),
        replacement: gtk::Entry::new(),
        right: col(0),
        terminal: gtk::Notebook::new(),
        vertical: gtk::Paned::new(gtk::Orientation::Vertical),
        notice: clipped("", "", 55),
        position: label("", ""),
        language: label("", ""),
        encoding: label("", ""),
        mcp_status: label("MCP выкл.", ""),
        access: gtk::Switch::new(),
        bridge: RefCell::new(None),
        reviewing: Cell::new(false),
        font: gtk::CssProvider::new(),
        size: Cell::new(15),
        wrap: Cell::new(false),
        scheme: theme(),
    });
    app.build();
    for p in paths {
        app.open(&p, 0);
    }
    gtk::main();
    app.bridge.borrow_mut().take();
}

impl App {
    fn build(self: &Rc<Self>) {
        let win = &self.window;
        // Measure the work area before mapping the window. An initial resize
        // after mapping otherwise gets charged to the editor pane by GTK.
        let area = gdk::Display::default()
            .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
            .map(|m| m.workarea());
        let (width, height) = area
            .map(|r| {
                (
                    (r.width() - 40).clamp(620, 1200),
                    (r.height() - 70).clamp(455, 774),
                )
            })
            .unwrap_or((1200, 774));
        win.set_default_size(width, height);
        win.set_position(gtk::WindowPosition::Center);
        win.set_title(&format!("{} — Helium Mint", name(&self.root)));
        LOGO.with(|p| win.set_icon(Some(p)));
        class(win, "mint");
        let top = gtk::HeaderBar::new();
        class(&top, "mint");
        top.set_show_close_button(true);
        let brand = row(9);
        pack(&brand, &logo(27));
        pack(&brand, &label("Helium Mint", "brand"));
        top.pack_start(&brand);
        let chooser = gtk::Button::new();
        class(&chooser, "quick");
        let holder = row(10);
        pack(&holder, &icon("Search", 15, FG));
        fill(
            &holder,
            &clipped(
                &format!("{}  /  Найти файл", name(&self.root)),
                "caption",
                31,
            ),
        );
        pack(&holder, &label("Ctrl P", "key"));
        chooser.add(&holder);
        chooser.set_size_request(310, -1);
        self.click(&chooser, |app| app.show_search(false));
        top.set_custom_title(Some(&chooser));
        top.pack_end(&self.button(
            "PanelRight",
            "Панель ассистентов  Ctrl+Alt+A",
            |app| app.toggle_agents(),
        ));
        top.pack_end(&self.button("PanelBottom", "Терминал  Ctrl+\u{60}", |app| {
            app.toggle_terminal()
        }));
        top.pack_end(&self.button("Save", "Сохранить  Ctrl+S", |app| {
            app.save_active(false)
        }));
        top.pack_end(&self.button("FolderOpen", "Открыть папку  Ctrl+K", |app| {
            app.choose_project()
        }));
        let play = gtk::Button::new();
        play.add(&icon("Play", 17, LIME));
        play.set_tooltip_text(Some("Запустить код  F5"));
        self.click(&play, |app| app.run_file());
        top.pack_end(&play);
        win.set_titlebar(Some(&top));
        let body = col(0);
        let work = row(0);
        win.add(&body);
        fill(&body, &work);
        class(&self.rail, "rail");
        pack(&work, &self.rail);
        pack(&self.rail, &self.explorer);
        pack(&self.rail, &self.magnifier);
        self.click(&self.explorer, |a| a.sidebar());
        self.click(&self.magnifier, |a| a.show_search(true));
        let term = ib("SquareTerminal", "Терминал  Ctrl+\u{60}", 20);
        self.click(&term, |a| a.toggle_terminal());
        pack(&self.rail, &term);
        pack(&self.rail, &self.assistant);
        self.click(&self.assistant, |a| a.toggle_agents());
        space(&self.rail);
        let keys = ib("Keyboard", "Горячие клавиши  F1", 20);
        self.click(&keys, |a| a.help());
        pack(&self.rail, &keys);
        let config = ib("Settings", "Настройки редактора", 20);
        self.click(&config, |a| a.settings());
        pack(&self.rail, &config);
        let horizontal = gtk::Paned::new(gtk::Orientation::Horizontal);
        horizontal.pack1(&self.left, false, false);
        horizontal.pack2(&self.vertical, true, false);
        horizontal.set_position(221);
        self.left.set_size_request(160, -1);
        class(&self.left, "panel");
        fill(&work, &horizontal);
        pack(&work, &self.right);
        self.vertical.pack1(&self.center, true, false);
        self.vertical.pack2(&self.terminal, true, true);
        self.center.set_homogeneous(false);
        self.left.set_hhomogeneous(false);
        self.center.add_named(&self.welcome(), "welcome");
        self.center.add_named(&self.edit, "editor");
        self.setup_project();
        self.setup_editor();
        self.setup_agents();
        self.setup_console();
        let bottom = row(17);
        class(&bottom, "status");
        pack(&body, &bottom);
        if let Some(branch) = files::branch(&self.root) {
            let git = row(6);
            pack(&git, &icon("GitBranch", 14, LIME));
            pack(&git, &clipped(&branch, "", 20));
            pack(&bottom, &git);
        }
        let mcp = gtk::Button::new();
        let h = row(5);
        pack(&h, &icon("Plug", 13, FG));
        pack(&h, &self.mcp_status);
        mcp.add(&h);
        pack(&bottom, &mcp);
        self.click(&mcp, |a| a.show_agents(true));
        fill(&bottom, &self.notice);
        pack(&bottom, &self.position);
        pack(&bottom, &self.encoding);
        pack(&bottom, &self.language);
        css(&self.font, "");
        self.zoom(0);
        let weak = Rc::downgrade(self);
        win.connect_delete_event(move |_, _| {
            if let Some(app) = weak.upgrade() {
                let docs = app.docs.borrow().clone();
                for d in docs {
                    if !app.confirm_close(&d) {
                        return glib::Propagation::Stop;
                    }
                }
                if app.terminal.n_pages() > 0
                    && app.ask("Закрыть окно и все сеансы терминала?", "Закрыть", false)
                        != gtk::ResponseType::Accept
                {
                    return glib::Propagation::Stop;
                }
            }
            gtk::main_quit();
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        win.connect_key_press_event(move |_, event| {
            if weak.upgrade().is_some_and(|app| app.key(event)) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        win.show_all();
        self.findbar.hide();
        self.terminal.hide();
        self.show_agents(width >= 1040);
        self.center.set_visible_child_name("welcome");
        self.show_explorer();
        self.status("Готово");
    }

    fn welcome(self: &Rc<Self>) -> gtk::Box {
        let v = col(5);
        class(&v, "welcome");
        v.set_valign(gtk::Align::Center);
        v.set_halign(gtk::Align::Center);
        let heading = row(16);
        pack(&heading, &logo(68));
        let t = col(2);
        let title = row(10);
        pack(&title, &label("Helium Mint", "headline"));
        let version = label(env!("CARGO_PKG_VERSION"), "version");
        version.set_valign(gtk::Align::Center);
        pack(&title, &version);
        pack(&t, &title);
        pack(
            &t,
            &clipped(&self.root.display().to_string(), "subheading", 38),
        );
        pack(&heading, &t);
        pack(&v, &heading);
        heading.set_margin_bottom(23);
        type Action = fn(&Rc<App>);
        let actions: [(&str, &str, &str, Action); 5] = [
            ("FolderOpen", "Открыть папку", "Ctrl K", |a| {
                a.choose_project()
            }),
            ("FilePlus2", "Создать файл", "Ctrl N", |a| {
                a.new_doc()
            }),
            ("FileCode", "Открыть файл", "Ctrl O", |a| {
                a.choose_file()
            }),
            (
                "Search",
                "Найти в проекте",
                "Ctrl Shift F",
                |a| a.show_search(true),
            ),
            (
                "SquareTerminal",
                "Запустить терминал",
                "Ctrl \u{60}",
                |a| a.toggle_terminal(),
            ),
        ];
        for (i, (svg, title, key, action)) in actions.into_iter().enumerate() {
            let b = gtk::Button::new();
            let h = row(12);
            if i == 0 {
                class(&b, "primary");
                b.set_margin_bottom(5);
            }
            pack(&h, &icon(svg, 18, if i == 0 { "#172109" } else { FG }));
            fill(&h, &label(title, ""));
            pack(&h, &label(key, "key"));
            b.add(&h);
            self.click(&b, action);
            pack(&v, &b);
        }
        v
    }

    fn help(&self) {
        self.message("Горячие клавиши Helium Mint\n\nCtrl+N    Создать файл\nCtrl+O    Открыть файл\nCtrl+K    Открыть папку в новом окне\nCtrl+P    Найти файл по имени\nCtrl+Shift+F    Поиск по проекту\nCtrl+S / Ctrl+Shift+S    Сохранить / Сохранить как\nCtrl+W    Закрыть вкладку\nCtrl+Tab    Следующая вкладка\nCtrl+Z / Ctrl+Shift+Z    Отменить / Повторить\nCtrl+F / Ctrl+H    Поиск / Замена\nF3 / Shift+F3    Следующее / Предыдущее\nCtrl+G    Перейти к строке\nF5    Сохранить и запустить код\nCtrl+B    Проводник\nCtrl+\u{60}    Терминал\nCtrl+Alt+A    Ассистенты и MCP\nCtrl+плюс / минус    Размер шрифта\nAlt+Z    Перенос строк\nEsc    Скрыть поиск");
    }
    fn settings(self: &Rc<Self>) {
        let d = gtk::Dialog::with_buttons(
            Some("Настройки редактора"),
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            &[("Готово", gtk::ResponseType::Close)],
        );
        let v = d.content_area();
        v.set_spacing(12);
        v.set_border_width(20);
        let h = row(15);
        pack(&h, &label("Размер шрифта", ""));
        let size = gtk::SpinButton::with_range(10., 28., 1.);
        size.set_value(self.size.get() as f64);
        pack(&h, &size);
        pack(&v, &h);
        let wrap = gtk::CheckButton::with_label("Переносить длинные строки");
        wrap.set_active(self.wrap.get());
        pack(&v, &wrap);
        d.show_all();
        d.run();
        self.zoom(size.value_as_int() - self.size.get());
        self.set_wrap(wrap.is_active());
        d.close();
    }
    fn zoom(&self, delta: i32) {
        self.size.set((self.size.get() + delta).clamp(10, 28));
        let _ = self.font.load_from_data(
            format!(".mint .code {{ font-size:{}px; }}", self.size.get()).as_bytes(),
        );
    }
    fn set_wrap(&self, value: bool) {
        self.wrap.set(value);
        for d in self.docs.borrow().iter() {
            d.wrap(value);
        }
    }
    fn key(self: &Rc<Self>, event: &gdk::EventKey) -> bool {
        use gdk::{keys::constants as K, ModifierType as M};
        let k = event.keyval();
        let ctrl = event.state().contains(M::CONTROL_MASK);
        let shift = event.state().contains(M::SHIFT_MASK);
        let alt = event.state().contains(M::MOD1_MASK);
        let ch = k
            .to_unicode()
            .unwrap_or('\0')
            .to_lowercase()
            .next()
            .unwrap_or('\0');
        let ch = "йцукенгшщзхъфывапролджэячсмитьбю"
            .chars()
            .position(|v| v == ch)
            .and_then(|i| "qwertyuiop[]asdfghjkl;'zxcvbnm,.".chars().nth(i))
            .unwrap_or(ch);
        if ctrl && (k == K::grave || k == K::asciitilde || ch == 'ё') {
            self.toggle_terminal();
            return true;
        }
        if ctrl && alt && ch == 'a' {
            self.toggle_agents();
            return true;
        }
        if self.terminal.is_visible()
            && self
                .terminal
                .nth_page(self.terminal.current_page())
                .is_some_and(|p| {
                    p.has_focus()
                        || p.downcast_ref::<gtk::Box>()
                            .is_some_and(|b| b.focus_child().is_some())
                })
        {
            return false;
        }
        if k == K::Escape {
            if self.findbar.is_visible() {
                self.close_find()
            } else if self.left.visible_child_name().as_deref() == Some("search") {
                self.show_explorer()
            } else {
                return false;
            }
            return true;
        }
        if k == K::F1 {
            self.help();
            return true;
        }
        if k == K::F5 {
            self.run_file();
            return true;
        }
        if k == K::F3 {
            self.find(shift);
            return true;
        }
        if alt && ch == 'z' {
            self.set_wrap(!self.wrap.get());
            return true;
        }
        if !ctrl {
            return false;
        }
        if k == K::Tab || k == K::ISO_Left_Tab {
            let n = self.tabs.n_pages();
            if n > 0 {
                let i = self.tabs.current_page().unwrap_or(0);
                self.tabs
                    .set_current_page(Some((i + if shift { n - 1 } else { 1 }) % n));
            }
            return true;
        }
        match ch {
            'n' => self.new_doc(),
            'o' => self.choose_file(),
            'k' => self.choose_project(),
            'p' => self.show_search(false),
            's' => self.save_active(shift),
            'w' => {
                if let Some(d) = self.current() {
                    self.close(&d)
                }
            }
            'b' => self.sidebar(),
            'e' if shift => self.show_explorer(),
            'f' if shift => self.show_search(true),
            'f' | 'h' => self.start_find(ch == 'h'),
            'g' => self.goto_dialog(),
            '=' | '+' => self.zoom(1),
            '-' => self.zoom(-1),
            '0' => self.zoom(15 - self.size.get()),
            'q' => self.window.close(),
            _ => return false,
        }
        true
    }
}
