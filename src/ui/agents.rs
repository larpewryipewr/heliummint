use super::*;
use serde_json::{json, Value};

impl App {
    pub(super) fn setup_agents(self: &Rc<Self>) {
        let pane = &self.right;
        class(pane, "panel");
        class(pane, "agents");
        pane.set_size_request(244, -1);
        let head = row(8);
        class(&head, "panel-title");
        pack(&head, &icon("Bot", 18, LIME));
        fill(&head, &label("Ассистенты", "title"));
        let x = ib("X", "Скрыть панель", 15);
        self.click(&x, |a| a.show_agents(false));
        pack(&head, &x);
        pack(pane, &head);
        let contents = col(0);
        let v = col(8);
        v.set_border_width(13);
        let l = label("ЗАПУСК В ТЕРМИНАЛЕ", "kicker");
        l.set_margin_bottom(4);
        pack(&v, &l);
        for (title, glyph, names, color) in terminal::AGENTS {
            let b = gtk::Button::new();
            class(&b, "agent");
            let h = row(9);
            let symbol = icon(glyph, 18, color);
            class(&symbol, "agenticon");
            pack(&h, &symbol);
            let block = col(1);
            pack(&block, &label(title, ""));
            let exe = terminal::locate(names);
            let hint = if let Some(path) = &exe {
                name(path)
            } else {
                format!("{} · нет в PATH", names[0])
            };
            let t = label(&hint, "micro");
            if exe.is_some() {
                class(&t, "accent");
            }
            pack(&block, &t);
            fill(&h, &block);
            pack(
                &h,
                &icon("ArrowUpRight", 15, if exe.is_some() { LIME } else { FG }),
            );
            b.add(&h);
            b.set_tooltip_text(Some(&format!(
                "Запустить {} в папке проекта",
                names.join(" / ")
            )));
            self.click(&b,move|a|{
                if let Some(exe)=terminal::locate(names){a.new_terminal(title,&exe)}
                else{a.message(&format!("Не найден {title}. Установите CLI и добавьте команду {} в PATH.\n\nHelium Mint использует авторизацию самой утилиты.",names.join(" или ")))}
            });
            pack(&v, &b);
        }
        let note =
            paragraph("Каждый агент запускается в своей вкладке с правами вашего пользователя.");
        note.set_margin_top(5);
        pack(&v, &note);
        pack(&contents, &v);
        let card = col(10);
        class(&card, "mcp-card");
        let line = row(8);
        pack(&line, &icon("Plug", 16, FG));
        fill(&line, &label("Доступ MCP", "title"));
        self.access.set_valign(gtk::Align::Center);
        pack(&line, &self.access);
        pack(&card, &line);
        let l = label("ChatGPT  ·  Claude", "");
        pack(&card, &l);
        pack(
            &card,
            &paragraph("Чтение открытых вкладок проекта. Каждая правка требует подтверждения."),
        );
        let config = gtk::Button::new();
        class(&config, "quick");
        let h = row(7);
        pack(&h, &icon("Copy", 15, FG));
        pack(&h, &label("Копировать конфиг", "caption"));
        config.add(&h);
        self.click(&config, |a| match std::env::current_exe() {
            Ok(exe) => a.copy(
                &serde_json::to_string_pretty(
                    &json!({"mcpServers":{"helium-mint":{"command":exe,"args":["--mcp",a.root]}}}),
                )
                .unwrap_or_default(),
            ),
            Err(e) => a.message(&e.to_string()),
        });
        pack(&card, &config);
        let how = gtk::Button::with_label("Как подключить?");
        self.click(&how, |a| a.connection_help());
        pack(&card, &how);
        pack(&contents, &card);
        let s = scroll(&contents);
        s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        fill(pane, &s);
        let weak = Rc::downgrade(self);
        self.access.connect_active_notify(move |s| {
            if let Some(a) = weak.upgrade() {
                a.mcp_toggle(s.is_active());
            }
        });
    }
    pub(super) fn toggle_agents(&self) {
        self.show_agents(!self.right.is_visible());
    }
    pub(super) fn show_agents(&self, on: bool) {
        self.right.set_visible(on);
        active(&self.assistant, on);
    }
    pub(super) fn setup_console(self: &Rc<Self>) {
        let nb = &self.terminal;
        nb.set_scrollable(true);
        nb.set_show_border(false);
        class(nb, "console");
        let controls = row(3);
        pack(
            &controls,
            &self.button("Plus", "Новый терминал", |a| a.shell()),
        );
        pack(
            &controls,
            &self.button("ChevronDown", "Скрыть терминал", |a| {
                a.toggle_terminal()
            }),
        );
        controls.show_all();
        nb.set_action_widget(&controls, gtk::PackType::End);
    }
    pub(super) fn toggle_terminal(self: &Rc<Self>) {
        if self.terminal.is_visible() {
            self.terminal.hide();
            if let Some(d) = self.current() {
                self.focus(&d)
            }
        } else if self.terminal.n_pages() == 0 {
            self.shell()
        } else {
            self.terminal.show();
        }
    }
    fn shell(self: &Rc<Self>) {
        let exe = std::env::var_os("SHELL")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file())
            .unwrap_or_else(|| PathBuf::from("/bin/sh"));
        self.new_terminal(&name(&exe), &exe);
    }
    fn new_terminal(self: &Rc<Self>, title: &str, exe: &Path) {
        self.start_program(title, exe, &[]);
    }

    pub(super) fn run_file(self: &Rc<Self>) {
        let Some(doc) = self.current() else {
            self.message("Сначала откройте файл с кодом.");
            return;
        };
        if (doc.path.borrow().is_none() || doc.buffer.is_modified()) && !self.save(&doc, false) {
            return;
        }
        let Some(path) = doc.path.borrow().clone() else {
            return;
        };
        let spec = match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
        {
            "rs" if self.root.join("Cargo.toml").is_file() => ("cargo", vec![PathBuf::from("run")]),
            "py" => ("python3", vec![path]),
            "js" | "cjs" | "mjs" => ("node", vec![path]),
            "sh" => ("sh", vec![path]),
            "bash" => ("bash", vec![path]),
            "rb" => ("ruby", vec![path]),
            "go" => ("go", vec![PathBuf::from("run"), path]),
            _ => {
                self.message("Быстрый запуск доступен для Rust с Cargo.toml в корне, Python, JavaScript, Go, Ruby и Shell. Другие команды можно выполнить в терминале.");
                return;
            }
        };
        let Some(exe) = terminal::locate(&[spec.0]) else {
            self.message(&format!("Не найдена программа {} в PATH.", spec.0));
            return;
        };
        let args = spec
            .1
            .iter()
            .map(|a| format!("{a:?}"))
            .collect::<Vec<_>>()
            .join(" ");
        if self.ask(
            &format!(
                "Запустить {} {}?\n\nРабочая папка — {}\nЗапускайте только доверенный код.",
                spec.0,
                args,
                self.root.display()
            ),
            "Запустить",
            false,
        ) == gtk::ResponseType::Accept
        {
            self.start_program(spec.0, &exe, &spec.1);
        }
    }

    fn start_program(self: &Rc<Self>, title: &str, exe: &Path, args: &[PathBuf]) {
        let active = self.current().and_then(|d| {
            let p = d.path.borrow().clone()?;
            p.starts_with(&self.root)
                .then(|| (p, d.cursor().line() + 1))
        });
        let term = terminal::spawn(&self.root, exe, args, active);
        class(&term, "term");
        // Key releases from the opening shortcut can arrive before GTK
        // maps the child. Only direct keyboard focus to a mapped terminal.
        term.connect_map(|widget| widget.grab_focus());
        let tab = row(8);
        pack(&tab, &icon("Terminal", 14, LIME));
        let title = label(title, "");
        pack(&tab, &title);
        let close = ib("X", "Завершить сеанс", 13);
        pack(&tab, &close);
        let live = Rc::new(Cell::new(true));
        let running = live.clone();
        let weak_title = title.downgrade();
        term.connect_local("child-exited", false, move |_| {
            running.set(false);
            if let Some(l) = weak_title.upgrade() {
                l.set_text(&format!("{} · завершён", l.text()));
            }
            None
        });
        let w = term.downgrade();
        self.click(&close, move |a| {
            if live.get()
                && a.ask("Завершить сеанс терминала?", "Завершить", false)
                    != gtk::ResponseType::Accept
            {
                return;
            }
            if let Some(term) = w.upgrade() {
                if let Some(i) = a.terminal.page_num(&term) {
                    a.terminal.remove_page(Some(i));
                }
            }
            if a.terminal.n_pages() == 0 {
                a.terminal.hide();
            }
        });
        tab.show_all();
        term.show();
        let was_hidden = !self.terminal.is_visible();
        let i = self.terminal.append_page(&term, Some(&tab));
        self.terminal.show();
        self.terminal.set_current_page(Some(i));
        if was_hidden {
            self.vertical
                .set_position((self.vertical.allocated_height() * 63 / 100).max(145));
        }
    }

    fn connection_help(&self) {
        let extra = if let Some(bridge) = self.bridge.borrow().as_ref() {
            format!("Локальный HTTP  {}\nНужен Bearer-токен из закрытого файла сеанса. Для stdio токен подставляется автоматически.",bridge.url)
        } else {
            "Доступ пока выключен.".to_owned()
        };
        self.message(&format!("1. Откройте нужные файлы и включите MCP.\n2. Для Claude Desktop скопируйте конфиг в настройки MCP и перезапустите клиент.\n3. Для ChatGPT подключите эту же команду stdio через Secure MCP Tunnel, если он доступен, либо настройте защищённый HTTPS-шлюз.\n\n{extra}\n\nПодробности и примеры для CLI в docs/MCP.md."));
    }
    fn mcp_toggle(self: &Rc<Self>, on: bool) {
        if !on {
            self.bridge.borrow_mut().take();
            self.mcp_status.set_text("MCP выкл.");
            self.mcp_status.style_context().remove_class("accent");
            self.status("Доступ MCP закрыт");
            return;
        }
        if self.bridge.borrow().is_some() {
            return;
        }
        if self.ask(&format!("Дать MCP-клиентам доступ к открытым вкладкам проекта «{}»?\n\nКлиенты смогут прочитать текст, включая несохранённые изменения и выделение, и предложить правки. Закройте вкладки с личными данными.",name(&self.root)),"Разрешить",false)!=gtk::ResponseType::Accept{
            self.access.set_active(false);return
        }
        match mcp::Bridge::start(&self.root) {
            Ok((bridge, rx)) => {
                let token = bridge.token.clone();
                *self.bridge.borrow_mut() = Some(bridge);
                self.mcp_status.set_text("MCP вкл.");
                class(&self.mcp_status, "accent");
                self.status("Вкладки проекта доступны по MCP");
                let w = Rc::downgrade(self);
                glib::MainContext::default().spawn_local(async move {
                    while let Ok(call) = rx.recv().await {
                        let Some(app) = w.upgrade() else { break };
                        if app
                            .bridge
                            .borrow()
                            .as_ref()
                            .is_none_or(|s| s.token != token)
                        {
                            break;
                        }
                        let result = app.tool(&call.name, &call.args);
                        let _ = call.answer.send(result);
                    }
                });
            }
            Err(e) => {
                self.access.set_active(false);
                self.message(&e.to_string());
            }
        }
    }

    fn shared(&self, d: &Doc) -> Option<String> {
        mcp::shareable(&self.root, d.path.borrow().as_deref()?)
    }

    fn tool(self: &Rc<Self>, name: &str, args: &Value) -> Result<Value, String> {
        let tabs = self.docs.borrow().clone();
        self.status(&format!("MCP · {name}"));
        if name == "list_open_files" {
            let paths:Vec<_>=tabs.iter().filter_map(|d|Some(json!({"path":self.shared(d)?,"modified":d.buffer.is_modified(),"lines":d.buffer.line_count()}))).collect();
            return Ok(json!({"files":paths}));
        }
        if name == "editor_context" {
            let doc = self.current().ok_or("No active tab")?;
            let path = self.shared(&doc).ok_or("Active tab is not shared")?;
            let cur = doc.cursor();
            let selection = doc.buffer.selection_bounds().and_then(|(a, b)| {
                let end = doc
                    .buffer
                    .iter_at_offset(b.offset().min(a.offset() + 16000));
                doc.buffer.text(&a, &end, true).map(|s| s.to_string())
            });
            return Ok(
                json!({"path":path,"line":cur.line()+1,"column":cur.line_offset()+1,"selection":selection,"modified":doc.buffer.is_modified()}),
            );
        }
        let path = args["path"].as_str().ok_or("path is required")?;
        let d = tabs
            .iter()
            .find(|d| self.shared(d).as_deref() == Some(path))
            .ok_or("Only open, shared project files are accessible")?;
        match name {
            "read_file" => {
                let first = args
                    .get("start_line")
                    .map_or(Some(1), |n| n.as_u64())
                    .ok_or("Invalid start_line")?;
                let count = args
                    .get("line_count")
                    .map_or(Some(200), |n| n.as_u64())
                    .ok_or("Invalid line_count")?;
                let lines = d.buffer.line_count() as u64;
                if first < 1 || first > lines || !(1..=400).contains(&count) {
                    return Err("Line range out of bounds".into());
                }
                let a = d.buffer.iter_at_line((first - 1) as i32);
                let b = if first + count > lines {
                    d.buffer.end_iter()
                } else {
                    d.buffer.iter_at_line((first + count - 1) as i32)
                };
                if b.offset() - a.offset() > 64000 {
                    return Err("Request fewer lines (64k characters maximum)".into());
                }
                Ok(
                    json!({"path":path,"start_line":first,"total_lines":lines,"text":d.buffer.text(&a,&b,true).unwrap_or_default().as_str()}),
                )
            }
            "propose_edit" => {
                let old = args["before"].as_str().ok_or("before is required")?;
                let new = args["after"].as_str().ok_or("after is required")?;
                if old.is_empty()
                    || old == new
                    || old.contains('\0')
                    || new.contains('\0')
                    || old.chars().count() > 8000
                    || new.chars().count() > 8000
                {
                    return Err("Invalid replacement".into());
                }
                if self.reviewing.get() {
                    return Err("An edit is already pending review".into());
                }
                let text = d.text();
                let offset = unique_offset(&text, old).ok_or("before must match exactly once")?;
                self.review(d, path, old, new, offset);
                Ok(json!({"state":"pending_user_review","saved":false}))
            }
            _ => Err("Unknown tool".into()),
        }
    }
    fn review(self: &Rc<Self>, doc: &Rc<Doc>, path: &str, before: &str, after: &str, offset: i32) {
        self.reviewing.set(true);
        let line = doc.buffer.iter_at_offset(offset).line() + 1;
        let dialog = gtk::Dialog::with_buttons(
            Some("Правка от MCP"),
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            &[
                ("Отклонить", gtk::ResponseType::Cancel),
                ("Применить в редакторе", gtk::ResponseType::Accept),
            ],
        );
        class(&dialog, "mint");
        dialog.set_default_size(620, 380);
        dialog.set_default_response(gtk::ResponseType::Cancel);
        let v = dialog.content_area();
        v.set_spacing(10);
        v.set_border_width(16);
        pack(
            &v,
            &clipped(&format!("{path}  ·  строка {line}"), "title", 68),
        );
        for (title, s, style) in [("БЫЛО", before, "removed"), ("СТАНЕТ", after, "added")]
        {
            pack(&v, &label(title, "kicker"));
            let l = label(s, "changes");
            class(&l, style);
            l.set_selectable(true);
            l.set_yalign(0.);
            let area = scroll(&l);
            area.set_min_content_height(80);
            fill(&v, &area);
        }
        pack(
            &v,
            &label("Файл на диске останется прежним до сохранения.", "caption"),
        );
        let (w, doc) = (Rc::downgrade(self), Rc::downgrade(doc));
        let (path, before, after) = (path.to_owned(), before.to_owned(), after.to_owned());
        dialog.connect_response(move |dlg, resp| {
            if !dlg.is_visible() {
                return;
            }
            dlg.hide();
            if let Some(a) = w.upgrade() {
                a.reviewing.set(false);
                a.status("Правка отклонена");
                if let Some(d) = doc.upgrade().filter(|_| resp == gtk::ResponseType::Accept) {
                    if a.bridge.borrow().is_some()
                        && a.shared(&d).as_deref() == Some(&path)
                        && unique_offset(&d.text(), &before) == Some(offset)
                    {
                        a.focus(&d);
                        let mut start = d.buffer.iter_at_offset(offset);
                        let mut end = d
                            .buffer
                            .iter_at_offset(offset + before.chars().count() as i32);
                        d.buffer.begin_user_action();
                        d.buffer.delete(&mut start, &mut end);
                        d.buffer.insert(&mut start, &after);
                        d.buffer.end_user_action();
                        d.goto(line);
                        a.status("Правка применена · Ctrl+S для сохранения");
                    } else {
                        a.status("Текст изменился · правка отменена")
                    }
                }
            }
            dlg.close();
        });
        dialog.show_all();
    }
}

fn unique_offset(text: &str, before: &str) -> Option<i32> {
    let first = text.find(before)?;
    (Some(first) == text.rfind(before)).then(|| text[..first].chars().count() as i32)
}

#[test]
fn edit_uses_character_offsets_and_rejects_ambiguous_edits() {
    assert_eq!(unique_offset("🍋 привет", "привет"), Some(2));
    assert_eq!(unique_offset("aaa", "aa"), None);
    assert_eq!(unique_offset("abc", "xyz"), None);
}
