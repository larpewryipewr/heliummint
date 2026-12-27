use super::*;
use std::time::Duration;

impl App {
    pub(super) fn setup_project(self: &Rc<Self>) {
        let pane = col(0);
        let head = row(2);
        class(&head, "panel-title");
        fill(&head, &label("ПРОВОДНИК", "kicker"));
        pack(
            &head,
            &self.button("FilePlus2", "Новый файл", |a| a.new_doc()),
        );
        pack(
            &head,
            &self.button("RefreshCw", "Обновить дерево", |a| {
                a.refresh_tree()
            }),
        );
        pack(&pane, &head);
        let folder = row(8);
        class(&folder, "folder-title");
        pack(&folder, &icon("FolderOpen", 16, LIME));
        fill(&folder, &clipped(&name(&self.root), "", 20));
        folder.set_tooltip_text(self.root.to_str());
        pack(&pane, &folder);
        let tree = &self.tree;
        tree.set_headers_visible(false);
        tree.set_activate_on_single_click(true);
        tree.set_enable_search(true);
        tree.set_search_column(1);
        let column = gtk::TreeViewColumn::new();
        let image = gtk::CellRendererPixbuf::new();
        let text = gtk::CellRendererText::new();
        column.set_spacing(6);
        text.set_ellipsize(gtk::pango::EllipsizeMode::End);
        gtk::prelude::TreeViewColumnExt::pack_start(&column, &image, false);
        gtk::prelude::TreeViewColumnExt::add_attribute(&column, &image, "pixbuf", 0);
        gtk::prelude::TreeViewColumnExt::pack_start(&column, &text, true);
        gtk::prelude::TreeViewColumnExt::add_attribute(&column, &text, "text", 1);
        tree.append_column(&column);
        let weak = Rc::downgrade(self);
        tree.connect_row_activated(move |tree, path, _| {
            let Some(app) = weak.upgrade() else { return };
            let Some(iter) = app.store.iter(path) else {
                return;
            };
            if app.store.value(&iter, 3).get::<bool>().unwrap_or(false) {
                if tree.row_expanded(path) {
                    tree.collapse_row(path);
                } else {
                    tree.expand_row(path, false);
                }
            } else if let Ok(p) = app.store.value(&iter, 2).get::<String>() {
                if !p.is_empty() {
                    app.open(Path::new(&p), 0)
                }
            }
        });
        let weak = Rc::downgrade(self);
        tree.connect_test_expand_row(move |_, iter, _| {
            if let Some(app) = weak.upgrade() {
                if let Some(first) = app.store.iter_children(Some(iter)) {
                    if app
                        .store
                        .value(&first, 2)
                        .get::<String>()
                        .unwrap_or_default()
                        .is_empty()
                    {
                        let p = app.store.value(iter, 2).get::<String>().unwrap();
                        app.populate(Path::new(&p), Some(iter));
                        app.store.remove(&first);
                    }
                }
            }
            glib::Propagation::Proceed
        });
        let s = scroll(tree);
        s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        fill(&pane, &s);
        let footer = row(5);
        footer.set_border_width(7);
        let button = gtk::Button::new();
        let h = row(8);
        pack(&h, &icon("FolderOpen", 15, FG));
        pack(&h, &label("Открыть папку", "caption"));
        button.add(&h);
        self.click(&button, |a| a.choose_project());
        fill(&footer, &button);
        pack(&pane, &line());
        pack(&pane, &footer);
        self.left.add_named(&pane, "files");
        let search = col(7);
        let header = row(4);
        class(&header, "panel-title");
        fill(&header, &label("ПОИСК", "kicker"));
        pack(
            &header,
            &self.button("X", "Проводник", |a| a.show_explorer()),
        );
        pack(&search, &header);
        let e = &self.query;
        e.set_width_chars(10);
        e.set_margin_start(10);
        e.set_margin_end(10);
        pack(&search, e);
        self.hit_count.set_margin_start(12);
        pack(&search, &self.hit_count);
        self.results.set_selection_mode(gtk::SelectionMode::Single);
        self.results.set_activate_on_single_click(true);
        let list = scroll(&self.results);
        list.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        fill(&search, &list);
        self.left.add_named(&search, "search");
        let weak = Rc::downgrade(self);
        e.connect_changed(move |_| {
            if let Some(a) = weak.upgrade() {
                a.search()
            }
        });
        let weak = Rc::downgrade(self);
        e.connect_activate(move |_| {
            if let Some(a) = weak.upgrade() {
                if let Some(row) = a.results.row_at_index(0) {
                    row.activate();
                }
            }
        });
        self.refresh_tree();
    }

    fn populate(&self, dir: &Path, parent: Option<&gtk::TreeIter>) {
        let entries = match files::children(dir, 4002) {
            Ok(e) => e,
            Err(e) => {
                self.status(&e.to_string());
                return;
            }
        };
        if entries.len() > 4000 {
            self.status("Показано 4000 объектов · Ctrl+P для поиска");
        }
        for (folder, path) in entries.into_iter().take(4000) {
            let Some(p) = path.to_str() else { continue };
            let (glyph, color) = if folder {
                ("Folder", "#93aec5")
            } else {
                files::file_icon(&path)
            };
            let icon = pix(glyph, 16, color);
            let iter = self.store.insert_with_values(
                parent,
                None,
                &[(0, &icon), (1, &name(&path)), (2, &p), (3, &folder)],
            );
            if folder {
                self.store
                    .insert_with_values(Some(&iter), None, &[(2, &"")]);
            }
        }
    }

    pub(super) fn refresh_tree(&self) {
        self.store.clear();
        self.populate(&self.root, None);
        self.tree.selection().unselect_all();
    }

    pub(super) fn show_explorer(&self) {
        self.search_id.fetch_add(1, Ordering::Relaxed);
        self.left.set_visible_child_name("files");
        self.left.show();
        active(&self.explorer, true);
        active(&self.magnifier, false);
    }
    pub(super) fn sidebar(&self) {
        if self.left.is_visible() && self.left.visible_child_name().as_deref() == Some("files") {
            self.left.hide();
            active(&self.explorer, false);
        } else {
            self.show_explorer()
        }
    }
    pub(super) fn show_search(self: &Rc<Self>, content: bool) {
        self.left.show();
        self.left.set_visible_child_name("search");
        active(&self.explorer, false);
        active(&self.magnifier, true);
        self.content.set(content);
        self.query.set_placeholder_text(Some(if content {
            "Текст в проекте"
        } else {
            "Имя файла"
        }));
        self.query.set_text("");
        self.search();
        self.query.grab_focus();
    }

    fn search(self: &Rc<Self>) {
        let id = self.search_id.fetch_add(1, Ordering::Relaxed) + 1;
        let generation = self.search_id.clone();
        let content = self.content.get();
        let q = self.query.text().to_string();
        for row in self.results.children() {
            self.results.remove(&row)
        }
        if content && q.is_empty() {
            self.hit_count.set_text("Введите текст");
            return;
        }
        self.hit_count.set_text("Поиск…");
        let root = self.root.clone();
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(170), move || {
            if generation.load(Ordering::Relaxed) != id {
                return;
            }
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let _ = tx.send_blocking(files::search(&root, &q, content, &generation, id));
            });
            glib::MainContext::default().spawn_local(async move {
                let Ok((hits, limit)) = rx.recv().await else {
                    return;
                };
                let Some(app) = weak.upgrade() else { return };
                if app.search_id.load(Ordering::Relaxed) != id {
                    return;
                }
                app.hit_count.set_text(&format!(
                    "Найдено  {}{}",
                    hits.len(),
                    if limit { " · лимит" } else { "" }
                ));
                for hit in hits {
                    let r = gtk::ListBoxRow::new();
                    let v = col(2);
                    v.set_border_width(7);
                    let rel = hit
                        .file
                        .strip_prefix(&app.root)
                        .unwrap_or(&hit.file)
                        .to_string_lossy();
                    let title = if content {
                        format!("{rel} · {}", hit.line)
                    } else {
                        rel.to_string()
                    };
                    pack(&v, &clipped(&title, "", 27));
                    if content {
                        pack(&v, &clipped(&hit.preview, "micro", 30));
                    }
                    r.set_tooltip_text(Some(&title));
                    // The list emits row-activated for a click; the row's
                    // activate signal is also used for Enter in the search box.
                    let b = gtk::Button::new();
                    b.set_focus_on_click(false);
                    app.click(&b, move |a| a.open(&hit.file, hit.line));
                    b.add(&v);
                    r.add(&b);
                    let child = b.downgrade();
                    r.connect_activate(move |_| {
                        if let Some(b) = child.upgrade() {
                            b.emit_clicked()
                        }
                    });
                    app.results.add(&r);
                }
                app.results.show_all();
            });
        });
    }

    pub(super) fn choose_project(self: &Rc<Self>) {
        if let Some(root) = self.pick(gtk::FileChooserAction::SelectFolder, None) {
            if root == self.root {
                self.refresh_tree();
                return;
            }
            match std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe)
                    .arg(&root)
                    .current_dir(&root)
                    .spawn()
            }) {
                Ok(mut child) => {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                    if self.docs.borrow().is_empty()
                        && self.terminal.n_pages() == 0
                        && self.bridge.borrow().is_none()
                    {
                        self.window.close();
                    }
                }
                Err(e) => self.message(&e.to_string()),
            }
        }
    }
}
