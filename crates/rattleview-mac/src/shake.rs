//! `rk shake`: uses an app at random through its real controls, as no user would. After each step,
//! the controls have to show what the app says. The app's logic can't panic, which is proved; this
//! is about the shell, and where the two meet.

use std::path::Path;
use std::time::Instant;

use objc2::MainThreadOnly;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSAccessibility, NSControlStateValueOn, NSSearchField, NSTextField, NSUserInterfaceItemIdentification};
use rattleview::{Dialog, Key, Node, Point, Show, Step, Time, View};

use crate::checks::Driver;
use crate::views::{Native, arrow, color_of, font_of, place_in, popup_titles, tab_titles};

/// SplitMix64: the same steps for the same seed.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        n ^ (n >> 31)
    }

    fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        of.get(self.below(of.len()))
    }

    fn text(&mut self) -> String {
        const WORDS: [&str; 12] = ["a", " ", "Milk", "12.50", "-1", "é", "漢字", "🎉", "👩‍👩‍👧", "\t", "\"\\", "e\u{301}"];
        (0..1 + self.below(4)).filter_map(|_| self.pick(&WORDS).copied()).collect()
    }
}

/// How much memory the process has, as Activity Monitor counts it.
fn memory() -> u64 {
    // SAFETY: fills in a struct of the kind that the number says.
    unsafe {
        let mut usage: libc::rusage_info_v4 = std::mem::zeroed();
        let done = libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V4, (&raw mut usage).cast());
        if done == 0 { usage.ri_phys_footprint } else { 0 }
    }
}

impl Driver {
    /// Does `count` random steps, and says what went wrong with the first bad one.
    pub(crate) fn shake(&mut self, count: usize, seed: u64, checks: &[Step], folder: &Path) {
        let mut random = Random(seed);
        let (mut done, mut last, mut bad) = (0, Vec::new(), None);
        let start = Instant::now();
        self.hurries.set(true);
        while done < count && bad.is_none() {
            // AppKit's own loop gives back after each event what was only for that one.
            bad = autoreleasepool(|_| {
                let step = self.random_step(&mut random, checks);
                let (pass, seen) = self.step(&step, folder);
                last.push(format!("{step:?}"));
                self.settle(0);
                let wrong = if pass { self.differs() } else { Some(format!("it couldn't be done: {seen}")) };
                wrong.map(|wrong| format!("after step {}: {wrong}", done + 1))
            });
            done += 1;
        }
        let before = last[last.len().saturating_sub(12)..].join("\n    ");
        let seen = bad.as_ref().map_or_else(|| format!("in {:.0?}", start.elapsed()), |bad| format!("{bad}\n  The last steps:\n    {before}"));
        self.check(&format!("{count} random steps with seed {seed} show what the app says"), bad.is_none(), seen);

        // The same thing over and over, always from nothing, so what grows isn't the app's own data.
        let round = |driver: &mut Driver| {
            autoreleasepool(|_| driver.shell.forget());
            for step in checks {
                autoreleasepool(|_| {
                    driver.step(step, folder);
                    driver.settle(0);
                });
            }
            driver.settle(300);
        };
        // AppKit makes much once and keeps it.
        let times = 6;
        for _ in 0..times {
            round(self);
        }
        // AppKit also takes some MB at once now and then. What is lost each time grows again.
        let (mut all, mut grown) = (memory(), 0);
        for _ in 0..3 {
            let before = all;
            for _ in 0..times {
                round(self);
            }
            all = memory();
            grown = all.saturating_sub(before) / 1024 / times;
            if grown < 300 {
                break;
            }
        }
        self.check("memory stays the same", grown < 300, format!("{} MB, and {grown} KB more for each time that the app's checks are done", all / 1_048_576));
    }

    /// Something that a user could do now.
    fn random_step(&self, random: &mut Random, checks: &[Step]) -> Step {
        const FILES: [&str; 4] = ["a.txt", "b.txt", "empty.png", "not there"];
        let name = random.pick(&FILES).copied().unwrap_or_default().to_string();
        // A question waits on one window, which can't close meanwhile, and the others go on.
        let extras: Vec<u32> = self.shell.panes().iter().filter_map(|p| p.id).collect();
        if self.shell.dialogs.now().is_some() {
            match (random.below(8), random.pick(&extras)) {
                (0, _) => return Step::Reopen,
                (1 | 2, Some(window)) => return Step::Close { window: *window },
                _ => {}
            }
        }
        match self.shell.dialogs.now() {
            Some(Dialog::Ask { choices, .. }) => {
                return Step::Answer { title: random.pick(&choices).cloned().unwrap_or_else(|| "OK".into()) };
            }
            Some(Dialog::Save { .. }) => return Step::File { name: FILES[random.below(2)].into() },
            Some(Dialog::Pdf { .. }) => return Step::File { name: "a.pdf".into() },
            Some(Dialog::Print { .. }) => return Step::Print,
            Some(_) => return Step::File { name },
            None => {}
        }
        let lucky = random.below(3) == 0;
        if let Some(fetch) = random.pick(&self.shell.web.open()).filter(|_| lucky) {
            let id = fetch.id;
            if random.below(4) == 0 {
                return Step::Unreachable { id };
            }
            // What a server says in the app's own checks, all or a part of it, or just anything.
            let answers: Vec<(u32, &String)> = checks.iter().filter_map(|step| if let Step::Fetched { status, text, .. } = step { Some((*status, text)) } else { None }).collect();
            return match random.pick(&answers) {
                Some((status, text)) if random.below(4) > 0 => {
                    let most = if random.below(4) == 0 { random.below(text.chars().count()) } else { usize::MAX };
                    Step::Fetched { id, status: *status, text: text.chars().take(most).collect() }
                }
                _ => Step::Fetched { id, status: [200, 200, 404, 500][random.below(4)], text: random.text() },
            };
        }
        let offered = self.offered.borrow().as_ref().map(|menu| crate::menus::offered(menu)).unwrap_or_default();
        // Mostly one of them, and now and then something else, which closes it.
        let chooses = random.below(5) > 0;
        if let Some(title) = random.pick(&offered).filter(|_| chooses) {
            return Step::Choose { title: title.clone() };
        }
        // A button of a toolbar, in any window.
        let tools: Vec<u32> = self.shell.panes().iter().flat_map(|pane| pane.bar.real()).filter(|(_, _, enabled)| *enabled).map(|(id, ..)| id).collect();
        if let Some(id) = random.pick(&tools).filter(|_| random.below(12) == 0) {
            return Step::Tool { id: *id };
        }
        match random.below(40) {
            0 => return Step::Reopen,
            1 => {
                let Time { day, .. } = self.shell.time.get();
                let now = Time { day: day + random.below(3) as u32, hour: random.below(24) as u32, minute: random.below(60) as u32, second: random.below(60) as u32 };
                return Step::Time { now };
            }
            2..5 if offered.is_empty() => {
                let (menus, status) = (self.shell.core.borrow().menus(), self.shell.core.borrow().status());
                let items: Vec<String> = menus.iter().flat_map(|m| &m.items).chain(status.iter().flat_map(|s| &s.items)).filter(|i| i.enabled && !i.title.is_empty()).map(|i| i.title.clone()).collect();
                if let Some(title) = random.pick(&items) {
                    return Step::Choose { title: title.clone() };
                }
            }
            5..10 if self.shell.core.borrow().timer().is_some() => return Step::Tick { ms: [16, 100, 60_000, 10_000_000][random.below(4)] },
            10..15 if self.types() => return Step::Type { text: random.text() },
            15..17 if self.types() => return Step::Return,
            17 if self.types() => return Step::Compose { texts: vec!["n".into(), "に".into(), "日".into()] },
            // The Edit menu's own: the user's typing, or what the app can take back.
            18..20 if crate::menus::offers_back(false, self.shell.main.window.mtm()).is_some() => return Step::Undo,
            20 if crate::menus::offers_back(true, self.shell.main.window.mtm()).is_some() => return Step::Redo,
            // For a button that takes the key, from wherever the user is. Return in a text is the text's.
            21 => return Step::Escape,
            22 if !self.types() => return Step::Return,
            _ => {}
        }
        let panes = self.shell.panes();
        let Some(pane) = random.pick(&panes) else { return Step::Reopen };
        if let Some(window) = pane.id.filter(|_| random.below(12) == 0) {
            return Step::Close { window };
        }
        let shown = pane.shown.borrow();
        let nodes = shown.nodes();
        // The first that can be used, from some place on.
        let from = random.below(nodes.len());
        for (at, node) in nodes.iter().enumerate().cycle().skip(from).take(nodes.len()) {
            let (id, item) = (node.id, node.item);
            let native = pane.natives.borrow().get(at).cloned();
            let rows = match &node.show {
                Show::Table { rows, .. } => Some(*rows),
                // As many as show now: the lines in one that the user closed don't.
                Show::Outline { .. } => match &native {
                    Some(Native::Outline(outline, ..)) => usize::try_from(outline.numberOfRows()).ok(),
                    _ => None,
                },
                _ => None,
            };
            if rows.is_some_and(|rows| rows > 0) && random.below(6) == 0 {
                return Step::RightClick { id, item, row: rows.map(|rows| random.below(rows)) };
            }
            let has_menu = !node.menu.is_empty() && !matches!(node.show, Show::Column { .. } | Show::Row { .. } | Show::Space | Show::Scroll | Show::Split { .. } | Show::Popup { .. } | Show::Field { .. } | Show::Editor { .. });
            if rows.is_none() && has_menu && random.below(6) == 0 {
                return Step::RightClick { id, item, row: None };
            }
            return match &node.show {
                Show::Button { enabled: true, .. } | Show::PictureButton { enabled: true, .. } | Show::Toggle { .. } => Step::Click { id, item },
                Show::Field { .. } | Show::Editor { .. } if self.shell.drops(pane.id) != rattleview::Drops::Nothing && random.below(8) == 0 && crate::drags::can_drag() => {
                    let is_text = matches!(self.shell.drops(pane.id), rattleview::Drops::Text { .. });
                    Step::Drop { id, item, name: FILES[if is_text { random.below(2) } else { 2 }].into() }
                }
                Show::Field { text, search: true, .. } if !text.is_empty() && random.below(3) == 0 => Step::Clear { id, item },
                Show::Field { .. } | Show::Editor { .. } => Step::Focus { id, item },
                Show::Slider { least, most, .. } if most > least => Step::Slide { id, item, value: least + random.below((most - least) as usize + 1) as u32 },
                Show::Popup { titles, .. } | Show::Tabs { titles, .. } if !titles.is_empty() => Step::PickChoice { id, item, choice: random.below(titles.len()) },
                Show::Drawing { .. } if id != 0 && random.below(4) == 0 => {
                    const KEYS: [Key; 7] = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Return, Key::Escape, Key::Delete];
                    let key = random.pick(&KEYS).cloned().filter(|_| random.below(3) > 0);
                    Step::Press { id, item, key: key.unwrap_or(Key::Text { text: "a".into() }) }
                }
                Show::Drawing { width, height, .. } if id != 0 => {
                    // Also a little outside, where a drag can go.
                    let place = |random: &mut Random, size: u32| random.below(size as usize + 40) as i32 - 20;
                    let first = Point { x: random.below(*width as usize) as i32, y: random.below(*height as usize) as i32 };
                    let rest = (0..random.below(5)).map(|_| Point { x: place(random, *width), y: place(random, *height) }).collect::<Vec<_>>();
                    Step::Draw { id, item, points: std::iter::once(first).chain(rest).collect() }
                }
                // Some days before or after, and now and then before the first day there is.
                Show::DatePicker { day } => Step::PickDay { id, item, day: day.saturating_add(random.below(800) as u32).saturating_sub(400) },
                // Also to where there's no room for it.
                Show::Split { .. } => Step::Divide { id, item, at: random.below(1200) as u32 },
                Show::Table { rows, movable: true, .. } if *rows > 1 && random.below(2) == 0 => {
                    let (row, to) = (random.below(*rows), random.below(*rows));
                    if row == to { Step::SelectRow { id, item, row } } else { Step::MoveRow { id, item, row, to } }
                }
                Show::Table { rows, movable: false, several: true, .. } if *rows > 0 && random.below(2) == 0 => {
                    // None, one or a few, as with ⌘ and clicks.
                    let mut some: Vec<usize> = (0..random.below(5)).map(|_| random.below(*rows)).collect();
                    some.sort_unstable();
                    some.dedup();
                    Step::SelectRows { id, item, rows: some }
                }
                // The edge of a column's title, or the title itself.
                Show::Table { titles, .. } if !titles.is_empty() && random.below(10) == 0 => {
                    let column = random.below(titles.len());
                    if random.below(2) == 0 { Step::DragColumn { id, item, column, points: 12 + random.below(400) as u32 } } else { Step::MoveColumn { id, item, column, to: random.below(titles.len()) } }
                }
                Show::Table { rows, titles, .. } if *rows > 0 && random.below(4) == 0 && !self.checkboxes(&native, id, titles.len()).is_empty() => {
                    let boxes = self.checkboxes(&native, id, titles.len());
                    let Some((row, column)) = random.pick(&boxes) else { continue };
                    Step::Mark { id, item, row: *row, column: *column }
                }
                Show::Table { rows, titles, editable, .. } if *rows > 0 && random.below(4) == 0 && editable.iter().take(titles.len()).any(|can| *can) => {
                    // Where the user left the column wide enough for some of its text to show, and to click on.
                    let columns: Vec<usize> = editable.iter().take(titles.len()).enumerate().filter(|(column, can)| **can && roomy(&native, *column)).map(|(column, _)| column).collect();
                    let Some(column) = random.pick(&columns) else { continue };
                    Step::EditCell { id, item, row: random.below(*rows), column: *column }
                }
                Show::Table { titles, sorted: Some(_), .. } if !titles.is_empty() && random.below(3) == 0 => Step::SortBy { id, item, column: random.below(titles.len()) },
                // A double click opens a row where it isn't for a cell's text.
                Show::Table { rows, titles, editable, .. } if *rows > 0 && random.below(3) == 0 && editable.iter().filter(|can| **can).count() < titles.len() => {
                    // Beside text that can be changed, the click is on the first column without such text.
                    let beside = match &native {
                        Some(Native::Table(table, target, _)) if editable.iter().any(|can| *can) => target.first_edited(table, false).and_then(|place| table.tableColumns().iter().nth(place as usize)),
                        _ => None,
                    };
                    if beside.is_some_and(|column| column.width() < ROOMY) {
                        continue;
                    }
                    Step::OpenRow { id, item, row: random.below(*rows) }
                }
                Show::Table { rows, .. } if *rows > 0 => Step::SelectRow { id, item, row: random.below(*rows) },
                Show::Outline { lines } if !lines.is_empty() => {
                    // One that shows: a line in one that the user closed can't be clicked.
                    let Some(Native::Outline(outline, target, _)) = &native else { continue };
                    let showing: Vec<u32> = lines.iter().filter(|l| target.row(outline, l.line).is_some()).map(|l| l.line).collect();
                    let Some(line) = random.pick(&showing) else { continue };
                    Step::PickLine { id, item, line: *line }
                }
                Show::Grip => {
                    let others: Vec<u32> = nodes.iter().filter(|n| n.show == Show::Grip && n.id == id).map(|n| n.item).collect();
                    let Some(to) = random.pick(&others) else { continue };
                    Step::Move { id, item, to: *to }
                }
                _ => continue,
            };
        }
        Step::Reopen
    }

    /// Whether some field or editor has the caret.
    fn types(&self) -> bool {
        self.caret().is_some_and(|view| view.isEditable())
    }

    /// The first thing on screen that isn't as the app says.
    fn differs(&self) -> Option<String> {
        let (view, windows, dialog) = {
            let core = self.shell.core.borrow();
            (core.view(), core.windows(), core.dialog())
        };
        if self.shell.dialogs.now() != dialog {
            return Some(format!("the question is {:?}, and should be {dialog:?}", self.shell.dialogs.now()));
        }
        let status = self.shell.core.borrow().status().map(|status| status.title);
        if self.shell.bar.title(self.shell.main.window.mtm()) != status {
            return Some(format!("the menu bar should show {status:?}"));
        }
        let panes = self.shell.panes();
        if self.shell.dialogs.window().is_some_and(|on| !panes.iter().any(|p| p.window == on)) {
            return Some("the question is on a window that has gone".into());
        }
        if panes.len() != windows.len() + 1 {
            return Some(format!("{} windows are open, and should be {}", panes.len(), windows.len() + 1));
        }
        let extras = windows.iter().map(|w| (Some(w.id), &w.view, Some(&w.window.title)));
        for (id, view, title) in std::iter::once((None, &view, None)).chain(extras) {
            let Some(pane) = panes.iter().find(|p| p.id == id) else { return Some(format!("window {id:?} isn't open")) };
            if title.is_some_and(|title| pane.window.title().to_string() != *title) {
                return Some(format!("window {id:?} has another title than {title:?}"));
            }
            if let Some(wrong) = self.view_differs(&pane.natives.borrow(), &pane.shown.borrow(), view) {
                return Some(wrong);
            }
            // Its toolbar's buttons, from the left: which they are, what they're called, and which can be clicked.
            let wanted: Vec<(u32, String, bool)> = crate::toolbar::buttons(&self.shell.toolbar(id)).into_iter().filter(|tool| !tool.title.is_empty() || !tool.symbol.is_empty()).map(|tool| (tool.id, tool.title, tool.enabled)).collect();
            if pane.bar.real() != wanted {
                return Some(format!("the toolbar of window {id:?} has {:?}, and should have {wanted:?}", pane.bar.real()));
            }
        }
        None
    }

    fn view_differs(&self, natives: &[Native], shown: &View, view: &View) -> Option<String> {
        if shown != view || natives.len() != view.nodes().len() {
            return Some("the window shows an earlier view".into());
        }
        for (native, node) in natives.iter().zip(view.nodes()) {
            // SAFETY: reads the view's parent, on the main thread.
            if native.outer().is_some_and(|view| unsafe { view.superview() }.is_none()) {
                return Some(format!("{node:?} isn't in its window"));
            }
            if let Some(wrong) = menu_differs(native, node) {
                return Some(format!("{node:?} offers {wrong:?} on a right click"));
            }
            let said = native.element().and_then(|view| view.accessibilityLabel()).map(|label| label.to_string());
            if !node.called.is_empty() && said.as_ref() != Some(&node.called) {
                return Some(format!("{node:?} is called {said:?}"));
            }
            let tip = native.element().and_then(|view| view.toolTip()).map(|tip| tip.to_string()).unwrap_or_default();
            if tip != node.tip && !matches!(native, Native::Nothing) {
                return Some(format!("{node:?} has the tip {tip:?}"));
            }
            let seen = match (native, &node.show) {
                (Native::Text(label), Show::Text { text, .. }) if label.stringValue().to_string() != *text => label.stringValue().to_string(),
                (Native::Text(label), Show::Text { font, color, .. }) if label.font().as_deref() != Some(&*font_of(*font)) || label.textColor().as_deref() != Some(&*color_of(*color)) => {
                    "another font or color".to_string()
                }
                // AppKit takes the key from a default button while another window has the keys, and gives it back.
                (Native::Button(b), Show::Button { key, .. })
                    if b.keyEquivalent().to_string() != crate::views::key_of(*key) && (!b.keyEquivalent().is_empty() || b.window().is_some_and(|window| window.isKeyWindow())) =>
                {
                    format!("the key {:?}", b.keyEquivalent().to_string())
                }
                (Native::Button(b), Show::Button { title, enabled, .. }) if b.title().to_string() != *title || b.isEnabled() != *enabled => {
                    format!("{} {}", b.title(), b.isEnabled())
                }
                (Native::Button(b), Show::PictureButton { name, enabled, .. }) if b.isEnabled() != *enabled || b.identifier().is_none_or(|shown| shown.to_string() != *name) => {
                    format!("{:?} {}", b.identifier(), b.isEnabled())
                }
                (Native::Toggle(b), Show::Toggle { title, on }) if b.title().to_string() != *title || (b.state() == NSControlStateValueOn) != *on => {
                    format!("{} {}", b.title(), b.state())
                }
                (Native::DatePicker(picker), Show::DatePicker { day }) if crate::dates::day_of(&picker.dateValue()) != (*day).min(crate::dates::LAST) => {
                    format!("day {}", crate::dates::day_of(&picker.dateValue()))
                }
                (Native::Progress(it), Show::Spinner) if !it.isIndeterminate() => "a bar".to_string(),
                (Native::Progress(bar), Show::Progress { done, of }) if bar.isIndeterminate() || bar.doubleValue() != f64::from((*done).min(*of)) || bar.maxValue() != f64::from((*of).max(1)) => {
                    format!("{} of {}", bar.doubleValue(), bar.maxValue())
                }
                (Native::Slider(s), Show::Slider { value, least, most }) if s.doubleValue() != f64::from((*value).min(*most).max(*least)) => s.doubleValue().to_string(),
                (Native::Popup(p), Show::Popup { titles, chosen }) if popup_titles(p) != *titles || p.indexOfSelectedItem() != place_in(titles, *chosen) => {
                    format!("{:?} {}", popup_titles(p), p.indexOfSelectedItem())
                }
                (Native::Tabs(t), Show::Tabs { titles, chosen }) if tab_titles(t) != *titles || t.selectedSegment() != place_in(titles, *chosen) => {
                    format!("{:?} {}", tab_titles(t), t.selectedSegment())
                }
                (Native::Drawing(canvas), Show::Drawing { shapes, .. }) if canvas.shapes() != *shapes => format!("{:?}", canvas.shapes()),
                (Native::Field(field, _), Show::Field { text, .. }) if field.stringValue().to_string() != *text => field.stringValue().to_string(),
                (Native::Field(field, _), Show::Field { search, .. }) if field.downcast_ref::<NSSearchField>().is_some() != *search => "another kind of field".to_string(),
                (Native::Editor(editor, _), Show::Editor { text }) if editor.string().to_string() != *text => editor.string().to_string(),
                (Native::Table(table, ..), Show::Table { movable, several, .. }) if table.allowsMultipleSelection() != (*several && !*movable) => {
                    format!("several rows to select: {}", table.allowsMultipleSelection())
                }
                (Native::Table(table, ..), Show::Table { rows, movable, several, follows: true, selected, .. })
                    if crate::tables::selection(table) != held(selected, *rows, *several && !*movable) =>
                {
                    format!("rows {:?} as selected", crate::tables::selection(table))
                }
                (Native::Table(table, ..), Show::Table { titles, sorted, .. })
                    if arrow(table) != sorted.map(|by| (by.column, by.down)).filter(|(column, _)| *column < titles.len()) =>
                {
                    format!("the arrow at {:?}", arrow(table))
                }
                (Native::Table(table, ..), Show::Table { rows, editable, .. }) => match self.table_differs(table, node.id, *rows, editable) {
                    Some(wrong) => wrong,
                    None => continue,
                },
                (Native::Outline(outline, ..), Show::Outline { lines }) => match outline_differs(outline, lines) {
                    Some(wrong) => wrong,
                    None => continue,
                },
                _ => continue,
            };
            return Some(format!("{node:?} shows {seen:?}"));
        }
        None
    }

    /// The cells of a table's rows that show now in which the app has a checkbox: each one's row and column.
    fn checkboxes(&self, native: &Option<Native>, id: u32, columns: usize) -> Vec<(usize, usize)> {
        let Some(Native::Table(table, ..)) = native else { return Vec::new() };
        let visible = table.rowsInRect(table.visibleRect());
        let cells = (visible.location..visible.location + visible.length).flat_map(|row| (0..columns).map(move |column| (row, column)));
        cells.filter(|(row, column)| matches!(self.shell.mark(id, *row, *column), rattleview::Mark::Check { .. })).collect()
    }

    fn table_differs(&self, table: &objc2_app_kit::NSTableView, id: u32, rows: usize, editable: &[bool]) -> Option<String> {
        if usize::try_from(table.numberOfRows()) != Ok(rows) {
            return Some(format!("{} rows", table.numberOfRows()));
        }
        let visible = table.rowsInRect(table.visibleRect());
        for row in visible.location..visible.location + visible.length {
            for column in 0..table.numberOfColumns() {
                let Some(view) = table.viewAtColumn_row_makeIfNecessary(column, row as isize, false) else { continue };
                let Some((label, own)) = crate::cells::label_of(&view).zip(crate::cells::column_of(&view)) else { continue };
                let (should, mark) = (self.shell.cell(id, row, own), self.shell.mark(id, row, own));
                // What the user is typing in a cell is theirs until they're done with it. And a field that is asked for
                // its text meanwhile takes what was typed for its own, which Escape then couldn't take back.
                if label.currentEditor().is_none() && label.stringValue().to_string() != should {
                    return Some(format!("{} at row {row}, column {own}, for {should}", label.stringValue()));
                }
                let can = editable.get(own).copied().unwrap_or(false);
                if label.isEditable() != can {
                    return Some(format!("text that {} be changed at row {row}, column {own}", if can { "can't" } else { "can" }));
                }
                if !crate::cells::agrees(&view, &mark) {
                    return Some(format!("{} before the text at row {row}, column {own}, for {mark:?}", crate::cells::seen(&view)));
                }
            }
        }
        None
    }
}

/// A column this many points wide shows some of its cells' text, also after a checkbox.
const ROOMY: f64 = 40.0;

/// Whether the table's column with this number of the app's is that wide now.
fn roomy(native: &Option<Native>, column: usize) -> bool {
    let Some(Native::Table(table, ..)) = native else { return false };
    table.tableColumns().iter().any(|native| native.identifier().to_string() == column.to_string() && native.width() >= ROOMY)
}

/// What a right click on the control offers, if that isn't what the app says: each item's title, and whether it can
/// be chosen.
fn menu_differs(native: &Native, node: &Node) -> Option<Vec<(String, bool)>> {
    let (menu, copies) = match native {
        Native::Table(table, ..) => (table.menu(), true),
        Native::Outline(outline, ..) => (outline.menu(), true),
        // These have none of the app's.
        Native::Nothing | Native::Scroll(..) | Native::Divider(_) | Native::Popup(_) | Native::Field(..) | Native::Editor(..) => return None,
        other => (other.outer().and_then(|view| view.menu()), false),
    };
    let offered: Vec<(String, bool)> = menu.iter().flat_map(|menu| menu.itemArray()).filter(|item| !item.isSeparatorItem()).map(|item| (item.title().to_string(), item.isEnabled())).collect();
    let mut wanted: Vec<(String, bool)> = node.menu.iter().filter(|item| !item.title.is_empty()).map(|item| (item.title.clone(), item.enabled)).collect();
    // The kit's own, at the end of a table's and an outline's.
    if copies && wanted.iter().all(|(title, _)| title != "Copy") {
        wanted.push(("Copy".into(), true));
    }
    (offered != wanted).then_some(offered)
}

/// The first row of an outline that doesn't show its line's title.
fn outline_differs(outline: &objc2_app_kit::NSOutlineView, lines: &[rattleview::Line]) -> Option<String> {
    for row in 0..outline.numberOfRows() {
        let label = outline.viewAtColumn_row_makeIfNecessary(0, row, false).and_then(|view| view.downcast::<NSTextField>().ok());
        let Some((label, line)) = label.zip(crate::outline::line_at(outline, row)) else { continue };
        // A line that is there twice shows as its first.
        let should = lines.iter().find(|l| l.line == line).map(|l| l.title.as_str());
        if should != Some(label.stringValue().to_string().as_str()) {
            return Some(format!("{} at row {row}, for {should:?}", label.stringValue()));
        }
    }
    None
}

/// The rows that a table has selected, if the app says these: those that are there, and one of them unless it takes several.
fn held(selected: &[usize], rows: usize, several: bool) -> Vec<usize> {
    let mut held: Vec<usize> = selected.iter().copied().filter(|row| *row < rows).collect();
    if !several {
        held.truncate(1);
    }
    held.sort_unstable();
    held.dedup();
    held
}

/// "STEPS SEED", as `rk shake` gives them.
pub(crate) fn wanted() -> Option<(usize, u64)> {
    let text = std::env::var("SHAKE").ok()?;
    let (count, seed) = text.split_once(' ')?;
    Some((count.parse().ok()?, seed.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_counted() {
        let before = memory();
        let more = std::hint::black_box(vec![1u8; 30_000_000]);
        assert!(before > 0 && memory() > before + 20_000_000, "{before} {}", memory());
        drop(more);
    }
}
