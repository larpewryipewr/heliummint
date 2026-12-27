use super::*;
use std::time::Duration;

pub(super) struct Doc {
    pub path: RefCell<Option<PathBuf>>,
    pub buffer: sv::Buffer,
    view: sv::View,
    page: gtk::Box,
    crumb: gtk::Label,
    title: gtk::Label,
    glyph: gtk::Image,
    untitled: String,
    original: RefCell<String>,
    format: Cell<files::Format>,
    monitor: RefCell<Option<gio::FileMonitor>>,
    updating: Cell<bool>,
    settings: sv::SearchSettings,
    search: sv::SearchContext,
}

impl Doc {
    pub fn text(&self) -> String {
        let (a, b) = self.buffer.bounds();
        self.buffer.text(&a, &b, true).unwrap_or_default().into()
    }
    pub fn cursor(&self) -> gtk::TextIter {
        self.buffer.iter_at_offset(self.buffer.cursor_position())
    }
    pub fn wrap(&self, on: bool) {
        self.view.set_wrap_mode(if on {
            gtk::WrapMode::WordChar
        } else {
            gtk::WrapMode::None
        })
    }
    fn update_title(&self) {
        let s = self
            .path
            .borrow()
            .as_ref()
            .map(|p| name(p))
            .unwrap_or_else(|| self.untitled.clone());
        let tab = if self.buffer.is_modified() {
            format!("●  {s}")
        } else {
            s
        };
        self.title.set_ellipsize(gtk::pango::EllipsizeMode::None);
        self.title.set_text(&if tab.chars().count() > 25 {
            let end = tab
                .chars()
                .skip(tab.chars().count() - 10)
                .collect::<String>();
            format!("{}…{end}", tab.chars().take(12).collect::<String>())
        } else {
            tab
        });
    }
    fn configure(&self) {
        let p = self.path.borrow();
        let lang = p
            .as_ref()
            .and_then(|path| sv::LanguageManager::default()?.guess_language(Some(path), None));
        let big = self.original.borrow().len() > files::HIGHLIGHT_LIMIT;
        self.buffer.set_language(lang.as_ref());
        self.buffer.set_highlight_syntax(!big);
        self.buffer.set_highlight_matching_brackets(!big);
        self.buffer.set_max_undo_levels(if big { 25 } else { 300 });
        if let Some(path) = p.as_ref() {
            let (glyph, color) = files::file_icon(path);
            self.glyph.set_from_pixbuf(Some(&pix(glyph, 16, color)));
            self.title.set_tooltip_text(path.to_str());
        }
        self.update_title();
    }
    fn load(&self, data: files::Source) {
        let cursor = self.buffer.cursor_position();
        self.format.set(data.format);
        *self.original.borrow_mut() = data.original;
        self.configure();
        self.buffer.begin_not_undoable_action();
        self.buffer.set_text(&data.text);
        self.buffer.end_not_undoable_action();
        self.buffer.set_modified(false);
        self.buffer.place_cursor(
            &self
                .buffer
                .iter_at_offset(cursor.min(self.buffer.char_count())),
        );
    }
    pub(super) fn goto(&self, line: i32) {
        let mut iter = self
            .buffer
            .iter_at_line((line - 1).clamp(0, self.buffer.line_count() - 1));
        self.buffer.place_cursor(&iter);
        self.view.scroll_to_iter(&mut iter, 0.12, true, 0., 0.35);
    }
    fn watch(self: &Rc<Self>, app: &Rc<App>) {
        if let Some(m) = self.monitor.borrow_mut().take() {
            m.cancel();
        }
        let Some(p) = self.path.borrow().clone() else {
            return;
        };
        let Ok(m) = gio::File::for_path(p)
            .monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
        else {
            return;
        };
        let (doc, weak) = (Rc::downgrade(self), Rc::downgrade(app));
        m.connect_changed(move |_, _, _, _| {
            let Some(d) = doc.upgrade() else { return };
            if d.updating.replace(true) {
                return;
            }
            let w = weak.clone();
            glib::timeout_add_local_once(Duration::from_millis(220), move || {
                d.updating.set(false);
                let Some(a) = w.upgrade() else { return };
                let Some(p) = d.path.borrow().clone() else {
                    return;
                };
                if p.canonicalize().as_ref().ok() != Some(&p) {
                    a.status("Путь к файлу изменился · откройте его заново");
                    return;
                }
                let Ok(src) = files::load(&p) else {
                    a.status(&format!("Проверьте файл на диске · {}", name(&p)));
                    return;
                };
                if src.original == *d.original.borrow() {
                    return;
                }
                if d.buffer.is_modified() {
                    a.status("Файл изменился на диске · сохраните копию");
                } else {
                    d.load(src);
                    a.status(&format!("Обновлён с диска · {}", name(&p)));
                    if let Some(cur) = a.current() {
                        a.info(&cur)
                    }
                }
            });
        });
        *self.monitor.borrow_mut() = Some(m);
    }
}

impl App {
    pub(super) fn setup_editor(self: &Rc<Self>) {
        self.tabs.set_scrollable(true);
        self.tabs.set_show_border(false);
        class(&self.findbar, "searchbar");
        let (q, r) = (&self.query_text, &self.replacement);
        q.set_placeholder_text(Some("Найти"));
        r.set_placeholder_text(Some("Заменить на"));
        q.set_width_chars(9);
        r.set_width_chars(9);
        fill(&self.findbar, q);
        fill(&self.findbar, r);
        pack(
            &self.findbar,
            &self.button("ArrowUp", "Предыдущее", |a| a.find(true)),
        );
        pack(
            &self.findbar,
            &self.button("ArrowDown", "Следующее", |a| a.find(false)),
        );
        pack(
            &self.findbar,
            &self.button("Replace", "Заменить выделенное", |a| {
                a.replace(false)
            }),
        );
        let all = gtk::Button::with_label("Все");
        all.set_tooltip_text(Some("Заменить все совпадения"));
        self.click(&all, |a| a.replace(true));
        pack(&self.findbar, &all);
        pack(
            &self.findbar,
            &self.button("X", "Закрыть  Esc", |a| a.close_find()),
        );
        pack(&self.edit, &self.findbar);
        fill(&self.edit, &self.tabs);
        let w = Rc::downgrade(self);
        q.connect_activate(move |_| {
            if let Some(a) = w.upgrade() {
                a.find(false)
            }
        });
        let w = Rc::downgrade(self);
        q.connect_changed(move |e| {
            if let Some(a) = w.upgrade() {
                if let Some(d) = a.current() {
                    d.settings.set_search_text(Some(&e.text()));
                }
            }
        });
        let w = Rc::downgrade(self);
        r.connect_activate(move |_| {
            if let Some(a) = w.upgrade() {
                a.replace(false)
            }
        });
        let w = Rc::downgrade(self);
        self.tabs.connect_switch_page(move |_, page, _| {
            let Some(a) = w.upgrade() else { return };
            if let Some(doc) = a.by_page(page) {
                a.info(&doc);
                if a.findbar.is_visible() {
                    doc.settings.set_search_text(Some(&a.query_text.text()));
                }
                let view = doc.view.clone();
                glib::idle_add_local_once(move || {
                    view.grab_focus();
                });
            }
        });
        let plus = self.button("Plus", "Новый файл  Ctrl+N", |a| a.new_doc());
        plus.show_all();
        self.tabs.set_action_widget(&plus, gtk::PackType::End);
    }

    fn by_page(&self, p: &gtk::Widget) -> Option<Rc<Doc>> {
        let scroll = p.downcast_ref::<gtk::Box>()?;
        self.docs
            .borrow()
            .iter()
            .find(|d| d.page == *scroll)
            .cloned()
    }
    pub(super) fn current(&self) -> Option<Rc<Doc>> {
        self.by_page(&self.tabs.nth_page(self.tabs.current_page())?)
    }
    pub(super) fn focus(&self, d: &Doc) {
        self.center.set_visible_child_name("editor");
        self.tabs.set_current_page(self.tabs.page_num(&d.page));
        d.view.grab_focus();
        self.info(d);
    }
    fn info(&self, d: &Doc) {
        let path = d.path.borrow();
        let title = path
            .as_ref()
            .map(|p| {
                p.strip_prefix(&self.root)
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .unwrap_or_else(|| d.untitled.clone());
        self.window.set_title(&format!("{} — Helium Mint", title));
        let crumbs = title.replace('/', "   ›   ");
        d.crumb
            .set_text(&format!("{}   ›   {}", name(&self.root), crumbs));
        d.crumb.set_tooltip_text(Some(&title));
        self.language
            .set_text(&if d.original.borrow().len() > files::HIGHLIGHT_LIMIT {
                "Без подсветки".into()
            } else {
                d.buffer
                    .language()
                    .and_then(|l| l.name())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "Текст".into())
            });
        self.encoding.set_text(if d.format.get().crlf {
            "UTF-8   CRLF"
        } else {
            "UTF-8   LF"
        });
        self.cursor(d);
    }
    fn cursor(&self, d: &Doc) {
        let i = d.cursor();
        self.position.set_text(&format!(
            "Стр {}, стлб {}",
            i.line() + 1,
            i.line_offset() + 1
        ));
    }

    pub(super) fn choose_file(self: &Rc<Self>) {
        if let Some(p) = self.pick(gtk::FileChooserAction::Open, None) {
            self.open(&p, 0)
        }
    }
    pub(super) fn new_doc(self: &Rc<Self>) {
        self.add(None, None);
    }
    pub(super) fn open(self: &Rc<Self>, path: &Path, line: i32) {
        let path = match path.canonicalize() {
            Ok(p) => p,
            Err(e) => {
                self.message(&e.to_string());
                return;
            }
        };
        let existing = self
            .docs
            .borrow()
            .iter()
            .find(|d| d.path.borrow().as_ref() == Some(&path))
            .cloned();
        let doc = if let Some(d) = existing {
            self.focus(&d);
            d
        } else {
            match files::load(&path) {
                Ok(data) => self.add(Some(path), Some(data)),
                Err(e) => {
                    self.message(&format!("Не удалось открыть {}\n{e}", name(&path)));
                    return;
                }
            }
        };
        if line > 0 {
            doc.goto(line)
        }
    }

    fn add(self: &Rc<Self>, path: Option<PathBuf>, data: Option<files::Source>) -> Rc<Doc> {
        let buf = sv::Buffer::new(gtk::TextTagTable::NONE);
        buf.set_implicit_trailing_newline(false);
        buf.set_style_scheme(self.scheme.as_ref());
        let view = sv::View::with_buffer(&buf);
        class(&view, "code");
        view.set_monospace(true);
        view.set_show_line_numbers(true);
        view.set_highlight_current_line(true);
        view.set_tab_width(4);
        view.set_auto_indent(true);
        view.set_indent_on_tab(true);
        view.set_insert_spaces_instead_of_tabs(true);
        view.set_left_margin(12);
        view.set_right_margin(14);
        view.set_top_margin(11);
        view.set_bottom_margin(24);
        view.set_pixels_above_lines(2);
        view.set_pixels_below_lines(2);
        let page = col(0);
        let crumb = clipped("", "crumb", 80);
        pack(&page, &crumb);
        fill(&page, &scroll(&view));
        let settings = sv::SearchSettings::new();
        settings.set_wrap_around(true);
        settings.set_case_sensitive(false);
        let search = sv::SearchContext::new(&buf, Some(&settings));
        if path.is_none() {
            self.serial.set(self.serial.get() + 1);
        }
        let d = Rc::new(Doc {
            path: RefCell::new(path),
            buffer: buf,
            view,
            page,
            crumb,
            settings,
            search,
            title: clipped("", "", 22),
            glyph: icon("File", 16, FG),
            untitled: format!("Без имени {}", self.serial.get()),
            original: RefCell::new(String::new()),
            format: Cell::default(),
            monitor: RefCell::new(None),
            updating: Cell::new(false),
        });
        d.wrap(self.wrap.get());
        if let Some(src) = data {
            d.load(src);
            d.watch(self)
        } else {
            d.configure();
        }
        let tab = row(8);
        pack(&tab, &d.glyph);
        pack(&tab, &d.title);
        let close = ib("X", "Закрыть  Ctrl+W", 13);
        pack(&tab, &close);
        let weak = Rc::downgrade(&d);
        self.click(&close, move |a| {
            if let Some(d) = weak.upgrade() {
                a.close(&d)
            }
        });
        let weak = Rc::downgrade(&d);
        d.buffer.connect_modified_changed(move |_| {
            if let Some(d) = weak.upgrade() {
                d.update_title()
            }
        });
        let (weak, doc) = (Rc::downgrade(self), Rc::downgrade(&d));
        d.buffer.connect_cursor_position_notify(move |_| {
            if let (Some(a), Some(d)) = (weak.upgrade(), doc.upgrade()) {
                if a.current().is_some_and(|cur| Rc::ptr_eq(&cur, &d)) {
                    a.cursor(&d)
                }
            }
        });
        tab.show_all();
        d.page.show_all();
        self.docs.borrow_mut().push(d.clone());
        self.tabs.append_page(&d.page, Some(&tab));
        self.tabs.set_tab_reorderable(&d.page, true);
        self.focus(&d);
        self.status(if d.path.borrow().is_none() {
            "Ctrl+S для сохранения"
        } else {
            ""
        });
        d
    }

    pub(super) fn confirm_close(self: &Rc<Self>, d: &Rc<Doc>) -> bool {
        if !d.buffer.is_modified() {
            return true;
        }
        self.focus(d);
        match self.ask(
            &format!(
                "Сохранить изменения в «{}»?",
                d.title.text().trim_start_matches("●  ")
            ),
            "Сохранить",
            true,
        ) {
            gtk::ResponseType::Accept => self.save(d, false),
            gtk::ResponseType::No => true,
            _ => false,
        }
    }
    pub(super) fn close(self: &Rc<Self>, d: &Rc<Doc>) {
        if !self.confirm_close(d) {
            return;
        }
        if let Some(m) = d.monitor.borrow_mut().take() {
            m.cancel();
        }
        if let Some(idx) = self.tabs.page_num(&d.page) {
            self.tabs.remove_page(Some(idx));
        }
        self.docs.borrow_mut().retain(|v| !Rc::ptr_eq(v, d));
        if self.docs.borrow().is_empty() {
            self.close_find();
            self.center.set_visible_child_name("welcome");
            self.position.set_text("");
            self.language.set_text("");
            self.encoding.set_text("");
            self.status("Готово");
            self.window
                .set_title(&format!("{} — Helium Mint", name(&self.root)));
        }
    }
    pub(super) fn save_active(self: &Rc<Self>, as_new: bool) {
        if let Some(d) = self.current() {
            self.save(&d, as_new);
        }
    }
    pub(super) fn save(self: &Rc<Self>, d: &Rc<Doc>, as_new: bool) -> bool {
        let old = d.path.borrow().clone();
        let path = if let Some(p) = old.as_ref().filter(|_| !as_new) {
            p.clone()
        } else {
            let default = old
                .as_ref()
                .map(|p| name(p))
                .unwrap_or_else(|| "untitled.txt".into());
            let Some(p) = self.pick(gtk::FileChooserAction::Save, Some(&default)) else {
                return false;
            };
            if p.is_symlink() {
                self.message("Выберите обычный файл вместо символической ссылки");
                return false;
            }
            p.canonicalize().unwrap_or(p)
        };
        if self
            .docs
            .borrow()
            .iter()
            .any(|other| !Rc::ptr_eq(other, d) && other.path.borrow().as_ref() == Some(&path))
        {
            self.message("Этот файл уже открыт в другой вкладке");
            return false;
        }
        let same = old.as_ref() == Some(&path);
        let data = d.format.get().encode(&d.text());
        let other = if !same && path.exists() {
            match files::load(&path) {
                Ok(s) => Some(s.original),
                Err(e) => {
                    self.message(&e.to_string());
                    return false;
                }
            }
        } else {
            None
        };
        let res = if same {
            files::save(&path, &data, Some(d.original.borrow().as_str()))
        } else {
            files::save(&path, &data, other.as_deref())
        };
        if let Err(e) = res {
            self.message(&format!("Не удалось сохранить файл\n{e}"));
            return false;
        }
        *d.path.borrow_mut() = Some(path);
        *d.original.borrow_mut() = data;
        d.buffer.set_modified(false);
        d.configure();
        d.watch(self);
        self.info(d);
        if !same {
            self.refresh_tree();
        }
        self.status("Сохранено");
        true
    }

    pub(super) fn start_find(&self, replace: bool) {
        let Some(d) = self.current() else { return };
        self.findbar.show_all();
        if let Some((a, b)) = d.buffer.selection_bounds() {
            if b.offset() - a.offset() <= 180 {
                if let Some(s) = d.buffer.text(&a, &b, true) {
                    self.query_text.set_text(&s);
                }
            }
        }
        d.settings.set_search_text(Some(&self.query_text.text()));
        if replace && !self.query_text.text().is_empty() {
            self.replacement.grab_focus()
        } else {
            self.query_text.grab_focus();
            self.query_text.select_region(0, -1)
        }
    }
    pub(super) fn close_find(&self) {
        self.findbar.hide();
        for d in self.docs.borrow().iter() {
            d.settings.set_search_text(None)
        }
        if let Some(d) = self.current() {
            d.view.grab_focus();
        }
    }

    pub(super) fn find(&self, back: bool) {
        let Some(d) = self.current() else { return };
        if self.query_text.text().is_empty() {
            self.start_find(false);
            return;
        }
        d.settings.set_search_text(Some(&self.query_text.text()));
        let start = d
            .buffer
            .selection_bounds()
            .map(|(a, b)| if back { a } else { b })
            .unwrap_or_else(|| d.cursor());
        let pair = if back {
            d.search.backward(&start)
        } else {
            d.search.forward(&start)
        };
        if let Some((mut a, b, _)) = pair {
            d.buffer.select_range(&b, &a);
            d.view.scroll_to_iter(&mut a, 0.13, false, 0., 0.);
            self.status("Совпадение найдено");
        } else {
            self.status("Нет совпадений")
        }
    }
    fn replace(&self, all: bool) {
        let Some(d) = self.current() else { return };
        if self.query_text.text().is_empty() {
            return;
        }
        if all {
            // GtkSourceView returns a count; avoid calling the old Rust
            // replace_all binding on zero matches.
            if d.search.forward(&d.buffer.start_iter()).is_none() {
                self.status("Нет совпадений");
                return;
            }
            if let Err(e) = d.search.replace_all(&self.replacement.text()) {
                self.status(&e.to_string())
            } else {
                self.status("Заменены все совпадения")
            }
        } else {
            if let Some((mut a, mut b)) = d.buffer.selection_bounds() {
                if d.search.occurrence_position(&a, &b) > 0 {
                    if let Err(e) = d.search.replace(&mut a, &mut b, &self.replacement.text()) {
                        self.status(&e.to_string());
                        return;
                    }
                }
            }
            self.find(false);
        }
    }
    pub(super) fn goto_dialog(&self) {
        let Some(doc) = self.current() else { return };
        let d = gtk::Dialog::with_buttons(
            Some("Перейти к строке"),
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            &[
                ("Отмена", gtk::ResponseType::Cancel),
                ("Перейти", gtk::ResponseType::Accept),
            ],
        );
        let num = gtk::SpinButton::with_range(1., doc.buffer.line_count() as f64, 1.);
        num.set_value((doc.cursor().line() + 1) as f64);
        num.set_activates_default(true);
        d.set_default_response(gtk::ResponseType::Accept);
        d.content_area().set_border_width(15);
        d.content_area().add(&num);
        d.show_all();
        num.grab_focus();
        num.select_region(0, -1);
        if d.run() == gtk::ResponseType::Accept {
            num.update();
            doc.goto(num.value_as_int())
        }
        d.close();
    }
}
