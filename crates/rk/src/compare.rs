//! Sends an app random events, and prints each event and all that the shell would then read: the
//! views, how they changed, where they go, the menus and the question. `rk compare` builds this file
//! with Rattle and for the Mac, and what the two print has to be the same.
//!
//! It is Rust that Rattle accepts too. Text is printed by its characters' numbers, so that neither
//! library's way to show a string matters.

use myapp::Main;
use rattleview::{Align, App, Color, Dialog, Difference, Drops, Event, Extra, Fetch, Font, Item, Key, Mark, Menu, Node, Paper, Point, Shape, Shortcut, Show, Size, Sound, Status, Step, Time, Tool, View, apply, date, day_of, difference, iso, line_height, measure, place, wrap};

const SEED: u64 = SEED_HERE;
const EVENTS: u64 = EVENTS_HERE;
/// Then the app starts anew, so that its lists stay short and its first steps come often.
const LIFE: u64 = 500;

/// Text that two libraries could treat differently: spaces of many kinds, line ends, marks of the
/// to-do list's file, and characters of one to four bytes.
const PIECES: [&str; 40] = [
    "a", "b", "Milk", "rye", "0", " ", "  ", "\t", "\n", "\n\n", "\r\n", "\r", "\u{b}", "\u{c}", "\u{1c}", "\u{1f}", "\u{0}", "\u{7f}", "\u{85}",
    "\u{a0}", "\u{1680}", "\u{180e}", "\u{2003}", "\u{200b}", "\u{2028}", "\u{2029}", "\u{202f}", "\u{205f}", "\u{3000}", "\u{feff}", "é", "e\u{301}",
    "ß", "漢", "🎉", "👩\u{200d}🚀", "- [x] ", "- [ ] ", "- [", "\u{10ffff}",
];

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: u64) -> u64 {
        (self.next() >> 16) % limit
    }

    fn one_in(&mut self, many: u64) -> bool {
        self.below(many) == 0
    }

    fn text(&mut self) -> String {
        let mut text = String::new();
        let most = if self.one_in(8) { 40 } else { 5 };
        for _ in 0..self.below(most) {
            text.push_str(PIECES[self.below(PIECES.len() as u64) as usize]);
        }
        text
    }

    /// Mostly small, and now and then as large as can be.
    fn number(&mut self) -> u32 {
        match self.below(16) {
            0 => u32::MAX,
            1 => self.next() as u32,
            _ => self.below(14) as u32,
        }
    }

    fn place(&mut self) -> usize {
        match self.below(16) {
            0 => usize::MAX,
            _ => self.below(14) as usize,
        }
    }

    /// Mostly these days, and now and then a time that no clock shows.
    fn now(&mut self) -> Time {
        match self.below(8) {
            0 => Time { day: self.next() as u32, hour: self.number(), minute: self.number(), second: self.number() },
            _ => Time { day: 20_440 + self.below(500) as u32, hour: self.below(24) as u32, minute: self.below(60) as u32, second: self.below(60) as u32 },
        }
    }

    /// Mostly about as long as a timer waits, or far longer, as after sleep.
    fn time(&mut self) -> u64 {
        match self.below(16) {
            0 => u64::MAX,
            1 => self.next() >> self.below(64),
            2 => 0,
            _ => self.below(3000),
        }
    }

    /// Any event at all, also one that no view would send.
    fn any(&mut self) -> Event {
        let (id, item) = (self.number(), self.number());
        match self.below(35) {
            0 => Event::Click { id, item },
            1 => Event::Toggle { id, item, on: self.one_in(2) },
            2 => Event::Edit { id, item, text: self.text() },
            3 => Event::Submit { id, item },
            4 => Event::Select { id, item, row: if self.one_in(4) { None } else { Some(self.place()) } },
            5 => Event::Pick { id, item, line: if self.one_in(4) { None } else { Some(self.number()) } },
            6 => Event::Answer { id, choice: self.place() },
            7 => Event::Opened { id, name: self.text(), text: self.text() },
            8 => Event::Saved { id, name: self.text() },
            9 => Event::Canceled { id },
            10 => Event::Restored { text: self.text() },
            11 => Event::Tick { ms: self.time() },
            12 => Event::Time { now: self.now() },
            13 => Event::Pictured { id, name: self.text() },
            14 => Event::Close { window: self.number() },
            15 => Event::Move { id, item, to: self.number() },
            16 => Event::MoveRow { id, item, row: self.place(), to: self.place() },
            17 => Event::Slide { id, item, value: self.number() },
            18 => Event::Choose { id, item, choice: self.place() },
            19 => Event::Press { id, item, x: self.point(400), y: self.point(400) },
            20 => Event::Drag { id, item, x: self.point(400), y: self.point(400) },
            21 => Event::Release { id, item, x: self.point(400), y: self.point(400) },
            23 => Event::Fetched { id, status: self.status(), text: self.text() },
            22 => Event::Key { id, item, key: self.key() },
            24 => Event::OpenRow { id, item, row: self.place() },
            25 => Event::SortBy { id, item, column: self.place() },
            26 => Event::Undo,
            27 => Event::Redo,
            29 => Event::Divide { id, item, at: self.number() },
            30 => Event::PickDay { id, item, day: self.number() },
            28 => Event::SelectRows { id, item, rows: (0..self.below(4)).map(|_| self.place()).collect() },
            31 => Event::Printed { id },
            32 => Event::Mark { id, item, row: self.place(), column: self.place(), on: self.one_in(2) },
            33 => Event::EditCell { id, item, row: self.place(), column: self.place(), text: self.text() },
            _ => Event::Failed { id, message: self.text() },
        }
    }

    /// Mostly in a drawing this large, or a little outside, and now and then as far as can be.
    fn point(&mut self, size: u32) -> i32 {
        match self.below(32) {
            0 => i32::MAX,
            1 => i32::MIN,
            _ => self.below(size.min(10_000) as u64 + 40) as i32 - 20,
        }
    }

    fn status(&mut self) -> u32 {
        match self.below(8) {
            0 => 404,
            1 => 500,
            2 => self.number(),
            _ => 200,
        }
    }

    /// What a server says: mostly as in the app's own checks, though it may be cut off or have something else in it.
    fn served(&mut self, id: u32) -> Event {
        if self.one_in(8) {
            return Event::Failed { id, message: self.text() };
        }
        let mut answers = Vec::new();
        for step in Main::checks().iter() {
            if let Step::Fetched { text, .. } = step {
                answers.push(text.clone());
            }
        }
        if answers.is_empty() || self.one_in(8) {
            return Event::Fetched { id, status: self.status(), text: self.text() };
        }
        let answer = &answers[self.below(answers.len() as u64) as usize];
        if self.one_in(2) {
            return Event::Fetched { id, status: 200, text: answer.clone() };
        }
        let at = self.below(answer.len() as u64 + 1);
        let goes_on = self.one_in(2);
        let mut text = String::new();
        let mut place = 0u64;
        for c in answer.chars() {
            if place == at {
                text.push_str(&self.text());
                if !goes_on {
                    break;
                }
            } else {
                text.push(c);
            }
            place += 1;
        }
        Event::Fetched { id, status: self.status(), text }
    }

    fn key(&mut self) -> Key {
        match self.below(9) {
            0 => Key::Up,
            1 => Key::Down,
            2 => Key::Left,
            3 => Key::Right,
            4 => Key::Return,
            5 => Key::Escape,
            6 => Key::Delete,
            _ => Key::Text { text: self.text() },
        }
    }

    /// What a user could do to this view, if anything.
    fn act(&mut self, node: &Node) -> Option<Event> {
        let (id, item) = (node.id, node.item);
        if !node.menu.is_empty() && self.one_in(4) {
            let chosen = &node.menu[self.below(node.menu.len() as u64) as usize];
            if chosen.enabled {
                return Some(Event::Click { id: chosen.id, item });
            }
        }
        match &node.show {
            Show::Button { enabled: true, .. } | Show::PictureButton { enabled: true, .. } => Some(Event::Click { id, item }),
            Show::Toggle { on, .. } => Some(Event::Toggle { id, item, on: !*on }),
            Show::Slider { least, most, .. } if *least < *most => Some(Event::Slide { id, item, value: *least + self.below((*most - *least) as u64 + 1) as u32 }),
            Show::Popup { titles, .. } | Show::Tabs { titles, .. } if !titles.is_empty() => {
                Some(Event::Choose { id, item, choice: self.below(titles.len() as u64) as usize })
            }
            Show::Drawing { width, height, .. } if id != 0 => {
                let (x, y) = (self.point(*width), self.point(*height));
                Some(match self.below(6) {
                    0 | 1 => Event::Press { id, item, x, y },
                    2 | 3 => Event::Drag { id, item, x, y },
                    4 => Event::Release { id, item, x, y },
                    _ => Event::Key { id, item, key: self.key() },
                })
            }
            Show::Grip => Some(Event::Move { id, item, to: self.number() }),
            Show::Split { .. } => Some(Event::Divide { id, item, at: self.below(1200) as u32 }),
            Show::DatePicker { day } => Some(Event::PickDay { id, item, day: day.saturating_add(self.below(800) as u32).saturating_sub(400) }),
            Show::Field { .. } if self.one_in(3) => Some(Event::Submit { id, item }),
            // As a user types, or something else altogether.
            Show::Field { text, .. } | Show::Editor { text } => {
                let mut typed = if self.one_in(2) { text.clone() } else { String::new() };
                if typed.len() > 400 {
                    typed = String::new();
                }
                typed.push_str(&self.text());
                Some(Event::Edit { id, item, text: typed })
            }
            Show::Table { rows, movable: true, .. } if *rows > 0 && self.one_in(2) => {
                Some(Event::MoveRow { id, item, row: self.below(*rows as u64) as usize, to: self.below(*rows as u64) as usize })
            }
            // A click on a cell's checkbox, if it has one. The app hears the same of a cell that has none.
            Show::Table { rows, titles, .. } if *rows > 0 && !titles.is_empty() && self.one_in(4) => {
                Some(Event::Mark { id, item, row: self.below(*rows as u64) as usize, column: self.below(titles.len() as u64) as usize, on: self.one_in(2) })
            }
            // New text in a cell of a column that lets the user change it.
            Show::Table { rows, titles, editable, .. } if *rows > 0 && editable.iter().take(titles.len()).any(|can| *can) && self.one_in(4) => {
                let columns: Vec<usize> = editable.iter().take(titles.len()).enumerate().filter(|(_, can)| **can).map(|(column, _)| column).collect();
                let column = columns[self.below(columns.len() as u64) as usize];
                Some(Event::EditCell { id, item, row: self.below(*rows as u64) as usize, column, text: self.text() })
            }
            Show::Table { titles, sorted: Some(_), .. } if !titles.is_empty() && self.one_in(3) => {
                Some(Event::SortBy { id, item, column: self.below(titles.len() as u64) as usize })
            }
            // A double click opens a row where it isn't for a cell's text.
            Show::Table { rows, titles, editable, .. } if *rows > 0 && editable.iter().filter(|can| **can).count() < titles.len() && self.one_in(3) => {
                Some(Event::OpenRow { id, item, row: self.below(*rows as u64) as usize })
            }
            // As the Mac says them: each once, from the first to the last.
            Show::Table { rows, movable: false, several: true, .. } if *rows > 0 => {
                let mut some: Vec<usize> = (0..self.below(5)).map(|_| self.below(*rows as u64) as usize).collect();
                some.sort_unstable();
                some.dedup();
                Some(Event::SelectRows { id, item, rows: some })
            }
            Show::Table { rows, .. } if *rows > 0 => Some(Event::Select { id, item, row: Some(self.below(*rows as u64) as usize) }),
            Show::Outline { lines } if self.one_in(8) || lines.is_empty() => Some(Event::Pick { id, item, line: None }),
            Show::Outline { lines } => Some(Event::Pick { id, item, line: Some(lines[self.below(lines.len() as u64) as usize].line) }),
            _ => None,
        }
    }

    fn answer(&mut self, dialog: &Dialog) -> Event {
        match dialog {
            Dialog::Ask { id, choices, .. } => Event::Answer { id: *id, choice: self.below(choices.len() as u64 + 1) as usize },
            Dialog::Picture { id } if self.one_in(2) => Event::Pictured { id: *id, name: self.text() },
            Dialog::Picture { id } => Event::Canceled { id: *id },
            Dialog::Open { id } if self.one_in(4) => Event::Failed { id: *id, message: self.text() },
            Dialog::Open { id } if self.one_in(4) => Event::Canceled { id: *id },
            Dialog::Open { id } => {
                let mut text = String::new();
                for _ in 0..self.below(9) {
                    text.push_str(["", "- [ ] ", "- [x] "][self.below(3) as usize]);
                    text.push_str(&self.text());
                    text.push_str(["\n", "\r\n", ""][self.below(3) as usize]);
                }
                Event::Opened { id: *id, name: self.text(), text }
            }
            // Mostly opened again, just as it was written.
            Dialog::Save { id, name, text } if !self.one_in(3) => Event::Opened { id: *id, name: name.clone(), text: text.clone() },
            Dialog::Save { id, .. } if self.one_in(3) => Event::Failed { id: *id, message: self.text() },
            Dialog::Save { id, name, .. } => Event::Saved { id: *id, name: name.clone() },
            Dialog::Pdf { id, .. } if self.one_in(4) => Event::Failed { id: *id, message: self.text() },
            Dialog::Pdf { id, .. } | Dialog::Print { id, .. } if self.one_in(3) => Event::Canceled { id: *id },
            Dialog::Pdf { id, name, .. } => Event::Saved { id: *id, name: name.clone() },
            Dialog::Print { id, .. } => Event::Printed { id: *id },
        }
    }

    fn event(&mut self, app: &Main, view: &View, windows: &[Extra]) -> Event {
        if self.one_in(8) {
            return self.any();
        }
        // A button of a toolbar that can be clicked, in any window.
        let mut tools = app.toolbar(None);
        for extra in windows.iter() {
            tools.extend(app.toolbar(Some(extra.id)));
        }
        tools.retain(|tool| tool.enabled && !(tool.title.is_empty() && tool.symbol.is_empty()));
        if !tools.is_empty() && self.one_in(8) {
            return Event::Click { id: tools[self.below(tools.len() as u64) as usize].id, item: 0 };
        }
        let fetches = app.fetches();
        if !fetches.is_empty() && self.one_in(3) {
            let at = self.below(fetches.len() as u64) as usize;
            return self.served(fetches[at].id);
        }
        if app.timer().is_some() && self.one_in(2) {
            return Event::Tick { ms: self.time() };
        }
        if let Some(dialog) = app.dialog() {
            if !self.one_in(4) {
                return self.answer(&dialog);
            }
        }
        if self.one_in(16) {
            // On any window, as the shell asks for each.
            let window = if windows.is_empty() || self.one_in(2) { None } else { Some(windows[self.below(windows.len() as u64) as usize].id) };
            match app.drops(window) {
                Drops::Nothing => {}
                Drops::Text { id } => return self.answer(&Dialog::Open { id }),
                Drops::Picture { id } => return self.answer(&Dialog::Picture { id }),
            }
        }
        // As often as not, what a user would take back or do again, they do.
        if self.one_in(12) {
            if app.undoes().is_some() && self.one_in(2) {
                return Event::Undo;
            }
            if app.redoes().is_some() {
                return Event::Redo;
            }
        }
        if self.one_in(8) {
            let mut commands = Vec::new();
            for menu in app.menus().iter() {
                for item in menu.items.iter() {
                    if item.enabled {
                        commands.push(item.id);
                    }
                }
            }
            if let Some(status) = app.status() {
                for item in status.items.iter() {
                    if item.enabled {
                        commands.push(item.id);
                    }
                }
            }
            if !commands.is_empty() {
                return Event::Click { id: commands[self.below(commands.len() as u64) as usize], item: 0 };
            }
        }
        let mut view = view;
        if !windows.is_empty() && self.one_in(2) {
            let extra = &windows[self.below(windows.len() as u64) as usize];
            if self.one_in(6) {
                return Event::Close { window: extra.id };
            }
            view = &extra.view;
        }
        // The first view that can be used, from some place on.
        let nodes = view.nodes();
        if nodes.is_empty() {
            return self.any();
        }
        let from = self.below(nodes.len() as u64) as usize;
        for i in 0..nodes.len() {
            if let Some(event) = self.act(&nodes[(from + i) % nodes.len()]) {
                return event;
            }
        }
        self.any()
    }
}

/// What a step prints.
struct Out(String);

impl Out {
    fn word(&mut self, word: &str) {
        self.0.push_str(word);
        self.0.push(' ');
    }

    fn number(&mut self, number: u64) {
        self.0.push_str(&format!("{number} "));
    }

    fn yes(&mut self, yes: bool) {
        self.word(if yes { "yes" } else { "no" });
    }

    fn text(&mut self, text: &str) {
        self.0.push('"');
        for c in text.chars() {
            if c >= ' ' && c <= '~' && c != '"' && c != '\\' {
                self.0.push(c);
            } else {
                self.0.push_str(&format!("\\{} ", c as u32));
            }
        }
        self.0.push_str("\" ");
    }

    fn end(&mut self) {
        self.0.push('\n');
    }

    fn sound(&mut self, sound: &Option<Sound>) {
        match sound {
            None => self.word("none"),
            Some(Sound::Alert) => self.word("alert"),
            Some(Sound::Named { name }) => self.text(name),
        }
    }

    fn both(&mut self, name: &str, id: u32, item: u32) {
        self.word(name);
        self.number(id as u64);
        self.number(item as u64);
    }

    /// Also below zero.
    fn point(&mut self, x: i32, y: i32) {
        self.0.push_str(&format!("{x},{y} "));
    }

    fn points(&mut self, points: &[Point]) {
        for point in points.iter() {
            self.point(point.x, point.y);
        }
    }

    fn key(&mut self, key: &Key) {
        match key {
            Key::Up => self.word("up"),
            Key::Down => self.word("down"),
            Key::Left => self.word("left"),
            Key::Right => self.word("right"),
            Key::Return => self.word("return"),
            Key::Escape => self.word("escape"),
            Key::Delete => self.word("delete"),
            Key::Text { text } => self.text(text),
        }
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Fetched { id, status, text } => {
                self.word("fetched");
                self.number(*id as u64);
                self.number(*status as u64);
                self.text(text);
            }
            Event::Slide { id, item, value } => {
                self.both("slide", *id, *item);
                self.number(*value as u64);
            }
            Event::Choose { id, item, choice } => {
                self.both("choose", *id, *item);
                self.number(*choice as u64);
            }
            Event::Press { id, item, x, y } => {
                self.both("press", *id, *item);
                self.point(*x, *y);
            }
            Event::Drag { id, item, x, y } => {
                self.both("drag", *id, *item);
                self.point(*x, *y);
            }
            Event::Release { id, item, x, y } => {
                self.both("release", *id, *item);
                self.point(*x, *y);
            }
            Event::Key { id, item, key } => {
                self.both("key", *id, *item);
                self.key(key);
            }
            Event::Click { id, item } => self.both("click", *id, *item),
            Event::Toggle { id, item, on } => {
                self.both("toggle", *id, *item);
                self.yes(*on);
            }
            Event::Edit { id, item, text } => {
                self.both("edit", *id, *item);
                self.text(text);
            }
            Event::Submit { id, item } => self.both("submit", *id, *item),
            Event::Select { id, item, row } => {
                self.both("select", *id, *item);
                if let Some(row) = row {
                    self.number(*row as u64);
                }
            }
            Event::SelectRows { id, item, rows } => {
                self.both("select rows", *id, *item);
                for row in rows.iter() {
                    self.number(*row as u64);
                }
            }
            Event::Divide { id, item, at } => {
                self.both("divide", *id, *item);
                self.number(*at as u64);
            }
            Event::PickDay { id, item, day } => {
                self.both("pick day", *id, *item);
                self.number(*day as u64);
            }
            Event::Pick { id, item, line } => {
                self.both("pick", *id, *item);
                if let Some(line) = line {
                    self.number(*line as u64);
                }
            }
            Event::Answer { id, choice } => {
                self.both("answer", *id, 0);
                self.number(*choice as u64);
            }
            Event::Opened { id, name, text } => {
                self.both("opened", *id, 0);
                self.text(name);
                self.text(text);
            }
            Event::Saved { id, name } => {
                self.both("saved", *id, 0);
                self.text(name);
            }
            Event::Canceled { id } => self.both("canceled", *id, 0),
            Event::Printed { id } => self.both("printed", *id, 0),
            Event::Failed { id, message } => {
                self.both("failed", *id, 0);
                self.text(message);
            }
            Event::Restored { text } => {
                self.word("restored");
                self.text(text);
            }
            Event::Close { window } => self.both("close", *window, 0),
            Event::Undo => self.word("undo"),
            Event::Redo => self.word("redo"),
            Event::Time { now } => self.time(now),
            Event::Pictured { id, name } => {
                self.both("pictured", *id, 0);
                self.text(name);
            }
            Event::Move { id, item, to } => {
                self.both("move", *id, *item);
                self.number(*to as u64);
            }
            Event::MoveRow { id, item, row, to } => {
                self.both("move row", *id, *item);
                self.number(*row as u64);
                self.number(*to as u64);
            }
            Event::OpenRow { id, item, row } => {
                self.both("open row", *id, *item);
                self.number(*row as u64);
            }
            Event::SortBy { id, item, column } => {
                self.both("sort by", *id, *item);
                self.number(*column as u64);
            }
            Event::Mark { id, item, row, column, on } => {
                self.both("mark", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
                self.yes(*on);
            }
            Event::EditCell { id, item, row, column, text } => {
                self.both("edit cell", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
                self.text(text);
            }
            Event::Tick { ms } => {
                self.word("tick");
                self.number(*ms);
            }
        }
    }

    fn time(&mut self, now: &Time) {
        self.word("time");
        self.number(now.day as u64);
        self.number(now.hour as u64);
        self.number(now.minute as u64);
        self.number(now.second as u64);
        // The kit's own reckoning too.
        self.text(&iso(now.day));
        let date = date(now.day);
        self.number(date.weekday as u64);
        if let Some(day) = day_of(date.year, date.month, date.day) {
            self.number(day as u64);
        }
    }

    fn node(&mut self, node: &Node) {
        self.number(node.id as u64);
        self.number(node.item as u64);
        self.text(&node.called);
        self.text(&node.tip);
        self.items(&node.menu);
        match &node.show {
            Show::Column { count } => {
                self.word("column");
                self.number(*count as u64);
            }
            Show::Row { count } => {
                self.word("row");
                self.number(*count as u64);
            }
            Show::Scroll => self.word("scroll"),
            Show::Split { down, at } => {
                self.word("split");
                self.yes(*down);
                self.number(*at as u64);
            }
            Show::Space => self.word("space"),
            Show::Grip => self.word("grip"),
            Show::Text { text, font, color } => {
                self.word("text");
                self.text(text);
                self.look(*font, *color);
            }
            Show::Picture { name, words, width, height } => {
                self.word("picture");
                self.text(name);
                self.text(words);
                self.number(*width as u64);
                self.number(*height as u64);
            }
            Show::Symbol { name, words, font, color } => {
                self.word("symbol");
                self.text(name);
                self.text(words);
                self.look(*font, *color);
            }
            Show::Button { title, enabled, key } => {
                self.word("button");
                self.text(title);
                self.yes(*enabled);
                self.word(match key {
                    Shortcut::None => "no key",
                    Shortcut::Return => "return",
                    Shortcut::Escape => "escape",
                });
            }
            Show::PictureButton { name, words, width, height, enabled } => {
                self.word("picture-button");
                self.text(name);
                self.text(words);
                self.number(*width as u64);
                self.number(*height as u64);
                self.yes(*enabled);
            }
            Show::Toggle { title, on } => {
                self.word("toggle");
                self.text(title);
                self.yes(*on);
            }
            Show::DatePicker { day } => {
                self.word("date picker");
                self.number(*day as u64);
            }
            Show::Spinner => self.word("spinner"),
            Show::Progress { done, of } => {
                self.word("progress");
                self.number(*done as u64);
                self.number(*of as u64);
            }
            Show::Slider { value, least, most } => {
                self.word("slider");
                self.number(*value as u64);
                self.number(*least as u64);
                self.number(*most as u64);
            }
            Show::Popup { titles, chosen } => {
                self.word("popup");
                self.titles(titles, *chosen);
            }
            Show::Tabs { titles, chosen } => {
                self.word("tabs");
                self.titles(titles, *chosen);
            }
            Show::Drawing { words, width, height, shapes } => {
                self.word("drawing");
                self.text(words);
                self.number(*width as u64);
                self.number(*height as u64);
                for shape in shapes.iter() {
                    self.shape(shape);
                }
            }
            Show::Field { text, hint, search } => {
                self.word(if *search { "search" } else { "field" });
                self.text(text);
                self.text(hint);
            }
            Show::Editor { text } => {
                self.word("editor");
                self.text(text);
            }
            Show::Table { titles, rows, version, movable, sorted, several, follows, selected, widths, editable } => {
                self.word("table");
                for width in widths.iter() {
                    self.number(*width as u64);
                }
                for can in editable.iter() {
                    self.yes(*can);
                }
                for title in titles.iter() {
                    self.text(title);
                }
                self.number(*rows as u64);
                self.number(*version);
                self.yes(*movable);
                if let Some(sorted) = sorted {
                    self.number(sorted.column as u64);
                    self.yes(sorted.down);
                }
                self.yes(*several);
                self.yes(*follows);
                for row in selected.iter() {
                    self.number(*row as u64);
                }
            }
            Show::Outline { lines } => {
                self.word("outline");
                for line in lines.iter() {
                    self.number(line.line as u64);
                    self.number(line.level as u64);
                    self.text(&line.title);
                }
            }
        }
    }

    fn titles(&mut self, titles: &[String], chosen: usize) {
        for title in titles.iter() {
            self.text(title);
        }
        self.number(chosen as u64);
    }

    fn shape(&mut self, shape: &Shape) {
        self.word("+");
        match shape {
            Shape::Rectangle { x, y, width, height, round, color } => {
                self.word("rectangle");
                self.point(*x, *y);
                self.number(*width as u64);
                self.number(*height as u64);
                self.number(*round as u64);
                self.color(*color);
            }
            Shape::Oval { x, y, width, height, color } => {
                self.word("oval");
                self.point(*x, *y);
                self.number(*width as u64);
                self.number(*height as u64);
                self.color(*color);
            }
            Shape::Path { points, thick, color } => {
                self.word("path");
                self.points(points);
                self.number(*thick as u64);
                self.color(*color);
            }
            Shape::Area { points, color } => {
                self.word("area");
                self.points(points);
                self.color(*color);
            }
            Shape::Words { text, x, y, align, font, color } => {
                self.word("words");
                self.text(text);
                self.point(*x, *y);
                self.word(match align {
                    Align::Left => "left",
                    Align::Middle => "middle",
                    Align::Right => "right",
                });
                self.look(*font, *color);
            }
            Shape::Image { name, x, y, width, height } => {
                self.word("image");
                self.text(name);
                self.point(*x, *y);
                self.number(*width as u64);
                self.number(*height as u64);
            }
        }
    }

    fn look(&mut self, font: Font, color: Color) {
        self.word(match font {
            Font::Body => "body",
            Font::Large => "large",
            Font::Title => "title",
            Font::Heading => "heading",
            Font::Small => "small",
            Font::Code => "code",
        });
        self.color(color);
    }

    fn mark(&mut self, mark: &Mark) {
        match mark {
            Mark::None => self.word("no mark"),
            Mark::Check { on } => {
                self.word("check");
                self.yes(*on);
            }
            Mark::Symbol { name, words, color } => {
                self.word("symbol");
                self.text(name);
                self.text(words);
                self.color(*color);
            }
            Mark::Picture { name, words } => {
                self.word("picture");
                self.text(name);
                self.text(words);
            }
        }
    }

    fn color(&mut self, color: Color) {
        if let Color::Rgb { red, green, blue } = color {
            self.number(red as u64);
            self.number(green as u64);
            self.number(blue as u64);
        }
        self.word(match color {
            Color::Normal => "normal",
            Color::Quiet => "quiet",
            Color::Accent => "accent",
            Color::Red => "red",
            Color::Orange => "orange",
            Color::Yellow => "yellow",
            Color::Green => "green",
            Color::Teal => "teal",
            Color::Blue => "blue",
            Color::Purple => "purple",
            Color::Pink => "pink",
            Color::Brown => "brown",
            Color::Gray => "gray",
            Color::Faint => "faint",
            Color::Paper => "paper",
            Color::Rgb { .. } => "rgb",
        });
    }

    fn view(&mut self, view: &View) {
        self.word("view");
        for node in view.nodes().iter() {
            self.word("|");
            self.node(node);
        }
        self.end();
    }

    fn tools(&mut self, window: Option<u32>, tools: &[Tool]) {
        self.word("toolbar");
        if let Some(window) = window {
            self.number(window as u64);
        }
        for tool in tools.iter() {
            self.number(tool.id as u64);
            self.text(&tool.title);
            self.text(&tool.symbol);
            self.yes(tool.enabled);
        }
        self.end();
    }

    fn menus(&mut self, menus: &[Menu]) {
        self.word("menus");
        for menu in menus.iter() {
            self.word("|");
            self.text(&menu.title);
            self.items(&menu.items);
        }
        self.end();
    }

    fn items(&mut self, items: &[Item]) {
        for item in items.iter() {
            self.number(item.id as u64);
            self.text(&item.title);
            self.text(&item.key);
            self.yes(item.enabled);
        }
    }

    fn fetches(&mut self, fetches: &[Fetch]) {
        for fetch in fetches.iter() {
            self.word("fetch");
            self.number(fetch.id as u64);
            self.text(&fetch.url);
            if let Some(body) = &fetch.body {
                self.text(body);
            }
            for header in fetch.headers.iter() {
                self.text(&header.name);
                self.text(&header.value);
            }
            self.end();
        }
    }

    fn status(&mut self, status: &Option<Status>) {
        self.word("status");
        if let Some(status) = status {
            self.text(&status.symbol);
            self.text(&status.title);
            self.text(&status.words);
            self.items(&status.items);
            self.yes(status.dock);
        }
        self.end();
    }

    fn paper(&mut self, paper: &Paper) {
        self.number(paper.width as u64);
        self.number(paper.height as u64);
        for page in paper.pages.iter() {
            self.word("page");
            for shape in page.iter() {
                self.shape(shape);
            }
        }
    }

    fn dialog(&mut self, dialog: &Option<Dialog>) {
        match dialog {
            None => self.word("no dialog"),
            Some(Dialog::Ask { id, title, message, choices }) => {
                self.both("ask", *id, 0);
                self.text(title);
                self.text(message);
                for choice in choices.iter() {
                    self.text(choice);
                }
            }
            Some(Dialog::Picture { id }) => self.both("picture", *id, 0),
            Some(Dialog::Open { id }) => self.both("open", *id, 0),
            Some(Dialog::Save { id, name, text }) => {
                self.both("save", *id, 0);
                self.text(name);
                self.text(text);
            }
            Some(Dialog::Pdf { id, name, paper }) => {
                self.both("pdf", *id, 0);
                self.text(name);
                self.paper(paper);
            }
            Some(Dialog::Print { id, paper }) => {
                self.both("print", *id, 0);
                self.paper(paper);
            }
        }
        self.end();
    }

    fn drops(&mut self, drops: Drops) {
        match drops {
            Drops::Nothing => self.word("takes nothing"),
            Drops::Text { id } => self.both("takes text", id, 0),
            Drops::Picture { id } => self.both("takes pictures", id, 0),
        }
        self.end();
    }

    /// How the shell gets from the old view to the new one.
    fn difference(&mut self, old: &View, new: &View) {
        match difference(old, new) {
            Difference::Changes(changes) => {
                self.word("changes");
                for (at, node) in changes.iter() {
                    self.word("|");
                    self.number(*at as u64);
                    self.node(node);
                }
                let mut nodes = Vec::new();
                for node in old.nodes().iter() {
                    nodes.push(node.clone());
                }
                self.word("| gives the new view:");
                let after = apply(nodes, changes);
                self.yes(after.as_slice() == new.nodes());
            }
            Difference::Rearrange(plan) => {
                self.word("rearrange");
                for from in plan.iter() {
                    match from {
                        Some(at) => self.number(*at as u64),
                        None => self.word("new"),
                    }
                }
            }
        }
        self.end();
    }

    /// The controls' sizes are AppKit's to say, so here they are random.
    fn layout(&mut self, view: &View, random: &mut Random) {
        let mut sizes = Vec::new();
        for _ in 0..view.nodes().len() {
            sizes.push(Size { width: random.below(300) as u32, height: random.below(60) as u32 });
        }
        let window = Size { width: random.below(1200) as u32, height: random.below(900) as u32 };
        let layout = place(view, &sizes, window);
        self.word("places");
        self.number(layout.least.width as u64);
        self.number(layout.least.height as u64);
        for place in layout.places.iter() {
            self.word("|");
            self.number(place.x as u64);
            self.number(place.y as u64);
            self.number(place.width as u64);
            self.number(place.height as u64);
            if let Some(scroll) = place.inside {
                self.number(scroll as u64);
            }
        }
        self.end();
    }

    /// Each other window, and how it comes from the one with its id before.
    fn windows(&mut self, old: &[Extra], new: &[Extra], random: &mut Random) {
        for extra in new.iter() {
            self.word("also");
            self.number(extra.id as u64);
            self.text(&extra.window.title);
            self.number(extra.window.width as u64);
            self.number(extra.window.height as u64);
            self.end();
            self.view(&extra.view);
            for before in old.iter() {
                if before.id == extra.id {
                    self.difference(&before.view, &extra.view);
                }
            }
            self.layout(&extra.view, random);
        }
    }

    fn step(&mut self, step: &Step) {
        match step {
            Step::Click { id, item } => self.both("click", *id, *item),
            Step::Choose { title } => {
                self.word("choose");
                self.text(title);
            }
            Step::Focus { id, item } => self.both("focus", *id, *item),
            Step::Type { text } => {
                self.word("type");
                self.text(text);
            }
            Step::Clear { id, item } => self.both("clear", *id, *item),
            Step::Compose { texts } => {
                self.word("compose");
                for text in texts.iter() {
                    self.text(text);
                }
            }
            Step::Fetched { id, status, text } => {
                self.word("fetched");
                self.number(*id as u64);
                self.number(*status as u64);
                self.text(text);
            }
            Step::Unreachable { id } => {
                self.word("unreachable");
                self.number(*id as u64);
            }
            Step::Fetches { urls } => {
                self.word("fetches");
                for url in urls.iter() {
                    self.text(url);
                }
            }
            Step::Slide { id, item, value } => {
                self.both("slide", *id, *item);
                self.number(*value as u64);
            }
            Step::PickChoice { id, item, choice } => {
                self.both("pick choice", *id, *item);
                self.number(*choice as u64);
            }
            Step::Draw { id, item, points } => {
                self.both("draw", *id, *item);
                self.points(points);
            }
            Step::Press { id, item, key } => {
                self.both("press", *id, *item);
                self.key(key);
            }
            Step::Value { id, item, value } => {
                self.both("value", *id, *item);
                self.number(*value as u64);
            }
            Step::Chosen { id, item, title } => {
                self.both("chosen", *id, *item);
                self.text(title);
            }
            Step::Paints { id, item, x, y, color } => {
                self.both("paints", *id, *item);
                self.point(*x, *y);
                self.color(*color);
            }
            Step::Pages { pages } => {
                self.word("pages");
                self.number(*pages as u64);
            }
            Step::Prints { page, x, y, color } => {
                self.word("prints");
                self.number(*page as u64);
                self.point(*x, *y);
                self.color(*color);
            }
            Step::Status { title } => {
                self.word("status");
                self.text(title);
            }
            Step::Tick { ms } => {
                self.word("tick");
                self.number(*ms);
            }
            Step::Close { window } => self.both("close", *window, 0),
            Step::Asks { window } => {
                self.word("asks");
                self.text(window);
            }
            Step::Windows { titles } => {
                self.word("windows");
                for title in titles.iter() {
                    self.text(title);
                }
            }
            Step::Time { now } => self.time(now),
            Step::Picture { words } => {
                self.word("picture");
                self.text(words);
            }
            Step::Drop { id, item, name } => {
                self.both("drop", *id, *item);
                self.text(name);
            }
            Step::DropWeb { id, item, name } => {
                self.both("drop web", *id, *item);
                self.text(name);
            }
            Step::MoveRow { id, item, row, to } => {
                self.both("move row", *id, *item);
                self.number(*row as u64);
                self.number(*to as u64);
            }
            Step::Move { id, item, to } => {
                self.both("move", *id, *item);
                self.number(*to as u64);
            }
            Step::Above { id, item, other, other_item } => {
                self.both("above", *id, *item);
                self.both("", *other, *other_item);
            }
            Step::Reopen => self.word("reopen"),
            Step::Undo => self.word("undo"),
            Step::Redo => self.word("redo"),
            Step::Undoes { what } => {
                self.word("undoes");
                if let Some(what) = what {
                    self.text(what);
                }
            }
            Step::Redoes { what } => {
                self.word("redoes");
                if let Some(what) = what {
                    self.text(what);
                }
            }
            Step::OpenWith { saved } => {
                self.word("open with");
                self.text(saved);
            }
            Step::Looks { text, font, color } => {
                self.word("looks");
                self.text(text);
                self.look(*font, *color);
            }
            Step::Return => self.word("return"),
            Step::Escape => self.word("escape"),
            Step::SelectRow { id, item, row } => {
                self.both("row", *id, *item);
                self.number(*row as u64);
            }
            Step::SelectRows { id, item, rows } => {
                self.both("rows", *id, *item);
                for row in rows.iter() {
                    self.number(*row as u64);
                }
            }
            Step::Divide { id, item, at } => {
                self.both("divide", *id, *item);
                self.number(*at as u64);
            }
            Step::Spins { spins } => {
                self.word("spins");
                self.yes(*spins);
            }
            Step::Progress { done, of } => {
                self.word("progress");
                self.number(*done as u64);
                self.number(*of as u64);
            }
            Step::PickDay { id, item, day } => {
                self.both("pick day", *id, *item);
                self.number(*day as u64);
            }
            Step::Day { id, item, day } => {
                self.both("day", *id, *item);
                self.number(*day as u64);
            }
            Step::Divided { id, item, at } => {
                self.both("divided", *id, *item);
                self.number(*at as u64);
            }
            Step::OpenRow { id, item, row } => {
                self.both("open row", *id, *item);
                self.number(*row as u64);
            }
            Step::SortBy { id, item, column } => {
                self.both("sort by", *id, *item);
                self.number(*column as u64);
            }
            Step::RightClick { id, item, row } => {
                self.both("right click", *id, *item);
                if let Some(row) = row {
                    self.number(*row as u64);
                }
            }
            Step::Offers { titles } => {
                self.word("offers");
                for title in titles.iter() {
                    self.text(title);
                }
            }
            Step::Copied { text } => {
                self.word("copied");
                self.text(text);
            }
            Step::Visited { url } => {
                self.word("visited");
                self.text(url);
            }
            Step::Sounded { sound } => {
                self.word("sounded");
                self.sound(sound);
            }
            Step::Selected { id, item, row } => {
                self.both("selected", *id, *item);
                if let Some(row) = row {
                    self.number(*row as u64);
                }
            }
            Step::SelectedRows { id, item, rows } => {
                self.both("selected rows", *id, *item);
                for row in rows.iter() {
                    self.number(*row as u64);
                }
            }
            Step::SortedBy { id, item, column, down } => {
                self.both("sorted by", *id, *item);
                self.number(*column as u64);
                self.yes(*down);
            }
            Step::PickLine { id, item, line } => {
                self.both("line", *id, *item);
                self.number(*line as u64);
            }
            Step::Answer { title } => {
                self.word("answer");
                self.text(title);
            }
            Step::File { name } => {
                self.word("file");
                self.text(name);
            }
            Step::Print => self.word("print"),
            Step::Shows { text } => {
                self.word("shows");
                self.text(text);
            }
            Step::Hides { text } => {
                self.word("hides");
                self.text(text);
            }
            Step::Called { id, item, words } => {
                self.both("called", *id, *item);
                self.text(words);
            }
            Step::Tip { id, item, words } => {
                self.both("tip", *id, *item);
                self.text(words);
            }
            Step::Holds { id, item, text } => {
                self.both("holds", *id, *item);
                self.text(text);
            }
            Step::Gone { id, item } => self.both("gone", *id, *item),
            Step::On { id, item, on } => {
                self.both("on", *id, *item);
                self.yes(*on);
            }
            Step::Enabled { id, item, enabled } => {
                self.both("enabled", *id, *item);
                self.yes(*enabled);
            }
            Step::Caret { id, item, after } => {
                self.both("caret", *id, *item);
                self.number(*after as u64);
            }
            Step::Rows { id, item, rows } => {
                self.both("rows", *id, *item);
                self.number(*rows as u64);
            }
            Step::Cell { id, item, row, column, text } => {
                self.both("cell", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
                self.text(text);
            }
            Step::Wide { id, item, column, points } => {
                self.both("wide", *id, *item);
                self.number(*column as u64);
                self.number(*points as u64);
            }
            Step::Tool { id } => {
                self.word("tool");
                self.number(*id as u64);
            }
            Step::Tools { window, titles } => {
                self.word("tools");
                self.text(window);
                for title in titles.iter() {
                    self.text(title);
                }
            }
            Step::DragColumn { id, item, column, points } => {
                self.both("drag column", *id, *item);
                self.number(*column as u64);
                self.number(*points as u64);
            }
            Step::MoveColumn { id, item, column, to } => {
                self.both("move column", *id, *item);
                self.number(*column as u64);
                self.number(*to as u64);
            }
            Step::Columns { id, item, order } => {
                self.both("columns", *id, *item);
                for column in order.iter() {
                    self.number(*column as u64);
                }
            }
            Step::Mark { id, item, row, column } => {
                self.both("mark", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
            }
            Step::EditCell { id, item, row, column } => {
                self.both("edit cell", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
            }
            Step::Marked { id, item, row, column, mark } => {
                self.both("marked", *id, *item);
                self.number(*row as u64);
                self.number(*column as u64);
                self.mark(mark);
            }
            Step::Apart { id, item, other, other_item } => {
                self.both("apart", *id, *item);
                self.both("from", *other, *other_item);
            }
        }
        self.end();
    }

    fn print(&mut self) {
        print!("{}", self.0);
        self.0.clear();
    }
}

fn main() {
    let mut out = Out(String::new());
    let window = Main::window();
    out.word("window");
    out.text(&window.title);
    out.number(window.width as u64);
    out.number(window.height as u64);
    out.end();
    for step in Main::checks().iter() {
        out.step(step);
    }

    let mut random = Random(SEED);
    let mut app = Main::new();
    let mut view = app.view();
    let mut windows = app.windows();
    // Some users do the same thing many times over, which is how a counter gets to its limit.
    let mut last = random.any();
    let mut turns = 1;
    let mut kept = None;
    for at in 0..EVENTS {
        if at % LIFE == 0 {
            turns = [1, 1, 2, 60][random.below(4) as usize];
            app = Main::new();
            app.update(Event::Time { now: random.now() });
            // Every other life goes on with what the one before it saved.
            if let Some(text) = kept.take() {
                if random.one_in(2) {
                    app.update(Event::Restored { text });
                }
            }
            view = app.view();
            windows = app.windows();
            out.word("new");
            out.view(&view);
        }
        let event = if random.one_in(turns) { random.event(&app, &view, &windows) } else { last };
        last = event.clone();
        out.word("event");
        out.number(at + 1);
        out.event(&event);
        out.end();
        if let Event::Click { id, item } = &event {
            for (what, text) in [("copies", app.copies(*id, *item)), ("opens", app.opens(*id, *item))] {
                if let Some(text) = text {
                    out.word(what);
                    out.text(&text);
                    out.end();
                }
            }
        }
        app.update(event);
        let next = app.view();
        out.view(&next);
        out.difference(&view, &next);
        out.layout(&next, &mut random);
        let open = app.windows();
        out.windows(&windows, &open, &mut random);
        windows = open;
        out.menus(&app.menus());
        out.status(&app.status());
        out.tools(None, &app.toolbar(None));
        for extra in windows.iter() {
            out.tools(Some(extra.id), &app.toolbar(Some(extra.id)));
        }
        out.fetches(&app.fetches());
        out.dialog(&app.dialog());
        for (name, what) in [("undoes", app.undoes()), ("redoes", app.redoes())] {
            out.word(name);
            if let Some(what) = what {
                out.text(&what);
            }
            out.end();
        }
        out.word("sound");
        out.sound(&app.sound());
        out.end();
        out.drops(app.drops(None));
        for extra in windows.iter() {
            out.drops(app.drops(Some(extra.id)));
        }
        out.word("timer");
        if let Some(ms) = app.timer() {
            out.number(ms as u64);
        }
        out.end();
        out.word("saves");
        let saved = app.save();
        // Long, and mostly as it was.
        if saved == kept {
            out.word("the same");
        } else if let Some(saved) = &saved {
            out.text(saved);
        }
        out.end();
        // The kit's own count of how wide a text is, and where its lines break.
        let font = [Font::Body, Font::Large, Font::Title, Font::Heading, Font::Small, Font::Code][random.below(6) as usize];
        let (text, width) = (random.text(), random.number());
        out.word("lines");
        out.number(line_height(font) as u64);
        out.number(measure(&text, font) as u64);
        for line in wrap(&text, font, width).iter() {
            out.text(line);
        }
        out.end();
        // Of any table and cell at all, and of the first cells of each table that shows.
        out.word("cell");
        let (table, row, column) = (random.number(), random.place(), random.place());
        out.text(&app.cell(table, row, column));
        out.mark(&app.mark(table, row, column));
        for node in next.nodes().iter() {
            if let Show::Table { rows, titles, .. } = &node.show {
                for row in 0..(*rows).min(3) {
                    for column in 0..titles.len().min(6) {
                        out.text(&app.cell(node.id, row, column));
                        out.mark(&app.mark(node.id, row, column));
                    }
                }
            }
        }
        out.end();
        out.print();
        view = next;
        kept = saved;
    }
    out.word("done");
    out.number(EVENTS);
    out.end();
    out.print();
}
