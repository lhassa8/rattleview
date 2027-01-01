//! Does an app's own checks (`App::checks`) on its real controls.

use std::rc::Rc;
use std::path::{Path, PathBuf};

use objc2::MainThreadOnly;
use objc2_app_kit::{NSAccessibility, NSControl, NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSEventType, NSSearchField, NSSearchFieldCell, NSTableView, NSTextInputClient, NSTextView};
use objc2_foundation::{NSIndexSet, NSNotFound, NSPoint, NSRange, NSRect, NSString};
use rattleview::{Dialog, Event, Show, Step};

use crate::checks::Driver;
use crate::menus;
use crate::views::{Native, color_of, font_of, symbol_image};

impl Driver {
    /// Does each step, and reports it.
    pub(crate) fn steps(&mut self, steps: Vec<Step>, folder: &Path) {
        if steps.is_empty() {
            self.check("has checks", false, "the app has none: give it `fn checks`");
        }
        for step in steps {
            let start = std::time::Instant::now();
            let (pass, mut seen) = self.step(&step, folder);
            // So that an app that got slow says where, and not only takes long.
            let took = start.elapsed().as_secs_f32();
            if took >= 1.0 {
                seen = format!("{seen} SLOW: took {took:.1} s");
            }
            self.check(&format!("{step:?}"), pass, seen);
            self.settle(20);
        }
    }

    /// The text view that has the caret.
    pub(crate) fn caret(&self) -> Option<objc2::rc::Retained<NSTextView>> {
        let pane = self.typing_in.borrow().clone().filter(|pane| self.shell.panes().iter().any(|p| Rc::ptr_eq(p, pane)));
        pane.unwrap_or_else(|| self.shell.main.clone()).window.firstResponder().and_then(|r| r.downcast::<NSTextView>().ok())
    }

    /// A key goes down in the window that was used last, and takes the way that AppKit has for it from there.
    fn press(&self, key: &str, code: u16) -> bool {
        let panes = self.shell.panes();
        let window = panes.iter().find(|pane| pane.id == self.shell.used.get()).map_or_else(|| self.shell.main.window.clone(), |pane| pane.window.clone());
        let key = NSString::from_str(key);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, &key, &key, false, code,
        );
        event.is_some_and(|event| {
            window.sendEvent(&event);
            true
        })
    }

    /// The table that has the keys, if one does.
    fn table_in_use(&self) -> Option<objc2::rc::Retained<NSTableView>> {
        let pane = self.typing_in.borrow().clone().filter(|pane| self.shell.panes().iter().any(|p| Rc::ptr_eq(p, pane)))?;
        pane.window.firstResponder()?.downcast::<NSTableView>().ok()
    }

    /// A control's place in the window.
    fn frame(&self, id: u32, item: u32) -> Option<NSRect> {
        let view = self.shell.native(id, item)?.outer()?;
        Some(view.convertRect_toView(view.alignmentRectForFrame(view.bounds()), None))
    }

    /// A control's window, and the control's middle in its content. Scrolls to the control first, as
    /// somebody would who is about to drop a file on it: a point that is scrolled away belongs to another view.
    fn middle(&self, id: u32, item: u32) -> Option<(Rc<crate::pane::Pane>, NSPoint)> {
        let view = self.shell.native(id, item)?.outer()?;
        if view.visibleRect().size != view.bounds().size {
            view.scrollRectToVisible(view.bounds());
            crate::checks::draw(&self.shell);
        }
        let (pane, frame) = self.shell.pane_of(id, item).zip(self.frame(id, item))?;
        let middle = NSPoint::new(frame.origin.x + frame.size.width / 2.0, frame.origin.y + frame.size.height / 2.0);
        let at = pane.content.convertPoint_fromView(middle, None);
        Some((pane, at))
    }

    /// The view of a table's cell, once it's scrolled to.
    fn cell_view(&self, id: u32, item: u32, row: usize, column: usize) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
        let Some(Native::Table(table, ..)) = self.shell.native(id, item) else { return None };
        if row as isize >= table.numberOfRows() {
            return None;
        }
        table.scrollRowToVisible(row as isize);
        crate::checks::draw(&self.shell);
        crate::checks::cell_view(&table, row, column)
    }

    pub(crate) fn step(&self, step: &Step, folder: &Path) -> (bool, String) {
        let native = |id: &u32, item: &u32| self.shell.native(*id, *item);
        let done = |done: bool, why: &str| (done, if done { String::new() } else { why.to_string() });
        if let Step::Click { id, item } | Step::Focus { id, item } | Step::SelectRow { id, item, .. } | Step::SelectRows { id, item, .. } | Step::PickLine { id, item, .. }
            | Step::Slide { id, item, .. } | Step::PickChoice { id, item, .. } | Step::Draw { id, item, .. } | Step::Press { id, item, .. }
            | Step::OpenRow { id, item, .. } | Step::SortBy { id, item, .. } | Step::RightClick { id, item, .. } | Step::Divide { id, item, .. } | Step::PickDay { id, item, .. }
            | Step::Mark { id, item, .. } | Step::EditCell { id, item, .. } = step
            && let Some(pane) = self.shell.pane_of(*id, *item)
        {
            // As a click has it. The app may not be in front during checks, and then AppKit doesn't say.
            self.shell.used.set(pane.id);
        }
        // What the user does anywhere else closes an open menu. Time goes on meanwhile, and servers answer.
        if let Step::Click { .. } | Step::Focus { .. } | Step::Type { .. } | Step::Compose { .. } | Step::Return | Step::Escape | Step::SelectRow { .. } | Step::SelectRows { .. } | Step::OpenRow { .. }
            | Step::SortBy { .. } | Step::RightClick { .. } | Step::PickLine { .. } | Step::Slide { .. } | Step::PickChoice { .. } | Step::Draw { .. }
            | Step::Press { .. } | Step::Close { .. } | Step::Answer { .. } | Step::File { .. } | Step::Print | Step::Drop { .. } | Step::DropWeb { .. } | Step::Move { .. }
            | Step::MoveRow { .. } | Step::Reopen | Step::OpenWith { .. } | Step::Undo | Step::Redo | Step::Divide { .. } | Step::PickDay { .. } | Step::Mark { .. } | Step::EditCell { .. } | Step::DragColumn { .. } | Step::MoveColumn { .. } | Step::Tool { .. } = step
        {
            self.offered.take();
        }
        match step {
            Step::Click { id, item } => {
                let button = match native(id, item) {
                    Some(Native::Button(b) | Native::Toggle(b)) if b.isEnabled() => Some(b),
                    _ => None,
                };
                if let Some(button) = &button {
                    // SAFETY: no sender; or the button's own action and target.
                    unsafe {
                        if self.hurries.get() {
                            button.setNextState();
                            button.sendAction_to(button.action(), button.target().as_deref());
                        } else {
                            button.performClick(None);
                        }
                    }
                }
                done(button.is_some(), "no such button that can be clicked")
            }
            Step::RightClick { id, item, row } => {
                let view = match native(id, item) {
                    Some(Native::Table(table, ..)) => Some(objc2::rc::Retained::into_super(objc2::rc::Retained::into_super(table))),
                    Some(Native::Outline(outline, ..)) => Some(objc2::rc::Retained::into_super(objc2::rc::Retained::into_super(objc2::rc::Retained::into_super(outline)))),
                    other => other.and_then(|native| native.outer()),
                };
                let menu = view.and_then(|view| crate::tables::right_click(&view, *row));
                let there = menu.is_some();
                self.offered.replace(menu);
                done(there, "no menu there. A table or an outline needs a `row` that it has, and any other view none")
            }
            Step::Offers { titles } => {
                let now = self.offered.borrow().as_ref().map(|menu| menus::offered(menu));
                (now.as_ref() == Some(titles), format!("{now:?}"))
            }
            Step::Copied { text } => {
                let now = crate::tables::copied();
                (now.as_ref() == Some(text), format!("{now:?}"))
            }
            Step::Sounded { sound } => {
                let now = crate::sounds::played();
                (now == *sound, format!("{now:?}"))
            }
            Step::Visited { url } => {
                let now = crate::links::opened();
                (now.as_ref() == Some(url), format!("{now:?}"))
            }
            Step::Undo | Step::Redo => done(menus::choose_back(*step == Step::Redo, self.shell.main.window.mtm()), "it can't be chosen in the Edit menu now"),
            Step::Undoes { what } | Step::Redoes { what } => {
                let now = menus::offers_back(matches!(step, Step::Redoes { .. }), self.shell.main.window.mtm());
                (now == *what, format!("{now:?}"))
            }
            Step::Choose { title } if self.offered.borrow().is_some() => {
                let menu = self.offered.take();
                done(menu.is_some_and(|menu| menus::choose_in(&menu, title)), "the open menu has no such item that can be chosen")
            }
            Step::Choose { title } => done(menus::choose(title, self.shell.main.window.mtm()), "no such item that can be chosen"),
            Step::Focus { id, item } => {
                let Some(pane) = self.shell.pane_of(*id, *item) else { return done(false, "no such field or editor") };
                let took = match native(id, item) {
                    Some(Native::Field(field, _)) => pane.window.makeFirstResponder(Some(&field)),
                    Some(Native::Editor(editor, _)) => pane.window.makeFirstResponder(Some(&editor)),
                    _ => false,
                };
                self.typing_in.replace(Some(pane));
                if let Some(view) = self.caret() {
                    view.setSelectedRange(NSRange::new(view.string().length(), 0));
                }
                done(took, "no such field or editor")
            }
            Step::Type { text } => {
                let view = self.caret();
                for letter in text.chars() {
                    if let Some(view) = self.caret() {
                        // What a key does, once AppKit knows its letter.
                        // SAFETY: a string, and the range that means the selection.
                        unsafe { view.insertText_replacementRange(&NSString::from_str(&letter.to_string()), NSRange::new(NSNotFound as usize, 0)) };
                    }
                }
                done(view.is_some(), "no field or editor has the caret")
            }
            Step::Clear { id, item } => {
                let field = match native(id, item) {
                    Some(Native::Field(field, _)) => field.downcast::<NSSearchField>().ok(),
                    _ => None,
                };
                let button = field.as_ref().filter(|field| !field.stringValue().is_empty()).and_then(|field| field.cell()?.downcast::<NSSearchFieldCell>().ok()?.cancelButtonCell());
                if let Some(button) = &button {
                    // SAFETY: no sender.
                    unsafe { button.performClick(None) };
                }
                done(button.is_some(), if field.is_some() { "it has no text to clear" } else { "no such search field" })
            }
            Step::Compose { texts } => {
                let view = self.caret();
                let selection = NSRange::new(NSNotFound as usize, 0);
                for (at, text) in texts.iter().enumerate() {
                    let Some(view) = self.caret() else { break };
                    let new = NSString::from_str(text);
                    // SAFETY: a string, and the range that means what is marked now, or else the selection.
                    unsafe {
                        if at + 1 == texts.len() {
                            view.insertText_replacementRange(&new, selection);
                        } else {
                            view.setMarkedText_selectedRange_replacementRange(&new, NSRange::new(new.length(), 0), selection);
                        }
                    }
                }
                done(view.is_some(), "no field or editor has the caret")
            }
            Step::Return if self.table_in_use().is_some() => {
                done(self.table_in_use().is_some_and(|table| crate::tables::press_return(&table)), "the table doesn't take keys")
            }
            Step::OpenRow { id, item, row } => {
                let (Some(Native::Table(table, target, _)), Some(pane)) = (native(id, item), self.shell.pane_of(*id, *item)) else { return done(false, "no such table") };
                self.typing_in.replace(Some(pane));
                // A double click on text that the user can change is for the text, so this one is beside it.
                match (target.first_edited(&table, true), target.first_edited(&table, false)) {
                    (None, _) => done(crate::tables::open_row(&table, *row), "no such row"),
                    (Some(_), Some(place)) => done(crate::tables::open_cell(&table, *row, place), "no such row, or the column beside the text is too narrow to click in"),
                    (Some(_), None) => done(false, "every column of this table is `editable`, so a double click is for a cell's text"),
                }
            }
            Step::Mark { id, item, row, column } => {
                let Some(view) = self.cell_view(*id, *item, *row, *column) else { return done(false, "no such cell") };
                let check = view.downcast_ref::<crate::cells::Marked>().and_then(|cell| cell.check());
                if let Some(check) = check {
                    // SAFETY: no sender.
                    unsafe { check.performClick(None) };
                }
                done(check.is_some(), "the cell has no checkbox")
            }
            Step::SortBy { id, item, column } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                if table.tableColumns().iter().any(|column| column.sortDescriptorPrototype().is_none()) {
                    return done(false, "its titles can't be clicked: give the table `.sorted(column, down)`");
                }
                done(crate::tables::click_title(&table, *column), "no such column")
            }
            Step::EditCell { id, item, row, column } => {
                let Some((Native::Table(table, ..), pane)) = native(id, item).zip(self.shell.pane_of(*id, *item)) else { return done(false, "no such table") };
                // Where the user has the column now.
                let place = table.columnWithIdentifier(&NSString::from_str(&column.to_string()));
                self.typing_in.replace(Some(pane));
                if !crate::tables::open_cell(&table, *row, place) {
                    return done(false, "no such cell, or its column is too narrow to show any of its text");
                }
                done(self.caret().is_some(), "the text in this column's cells can't be changed: give the table `.editable(column)`")
            }
            Step::Return => {
                match self.caret() {
                    // As the key does it: whoever the text belongs to is asked first, and a search field answers there.
                    // SAFETY: a command that every text view has.
                    Some(view) => unsafe { NSTextInputClient::doCommandBySelector(&*view, objc2::sel!(insertNewline:)) },
                    // For the window's default button, if it has one.
                    None => return done(self.press("\r", 36), "the key can't be made"),
                }
                done(true, "")
            }
            Step::Escape => done(self.press("\u{1b}", 53), "the key can't be made"),
            Step::SelectRow { id, item, row } => {
                let there = matches!(native(id, item), Some(Native::Table(table, ..)) if {
                    table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(*row), false);
                    table.selectedRow() == *row as isize
                });
                done(there, "no such table or row")
            }
            Step::SelectRows { id, item, rows } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                if !table.allowsMultipleSelection() {
                    return done(false, "the table takes one row at a time: give it `.several()`");
                }
                if rows.iter().any(|row| *row as isize >= table.numberOfRows()) {
                    return done(false, "no such row");
                }
                let mut wanted = rows.clone();
                wanted.sort_unstable();
                wanted.dedup();
                match wanted.is_empty() {
                    // SAFETY: no sender.
                    true => unsafe { table.deselectAll(None) },
                    false => table.selectRowIndexes_byExtendingSelection(&crate::tables::indexes(wanted.iter().copied()), false),
                }
                let now = crate::tables::selection(&table);
                (now == wanted, if now == wanted { String::new() } else { format!("the app has {now:?} selected") })
            }
            Step::PickLine { id, item, line } => {
                let there = matches!(native(id, item), Some(Native::Outline(outline, target, _)) if target.row(&outline, *line).is_some_and(|row| {
                    outline.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false);
                    outline.selectedRow() == row as isize
                }));
                done(there, "no such line that shows")
            }
            Step::Fetched { id, status, text } => match self.shell.web.answer(Event::Fetched { id: *id, status: *status, text: text.clone() }) {
                Ok(()) => done(true, ""),
                Err(why) => done(false, &why),
            },
            Step::Unreachable { id } => match self.shell.web.answer(Event::Failed { id: *id, message: "The server can\u{2019}t be reached.".into() }) {
                Ok(()) => done(true, ""),
                Err(why) => done(false, &why),
            },
            Step::Slide { id, item, value } => {
                let Some(Native::Slider(slider)) = native(id, item) else { return done(false, "no such slider") };
                let value = f64::from(*value);
                let fits = slider.isEnabled() && slider.minValue() <= value && value <= slider.maxValue();
                if fits {
                    slider.setDoubleValue(value);
                    // SAFETY: the slider's own action and target.
                    unsafe { slider.sendAction_to(slider.action(), slider.target().as_deref()) };
                }
                done(fits, "the slider doesn't go there")
            }
            Step::PickChoice { id, item, choice } => {
                let at = isize::try_from(*choice).unwrap_or(isize::MAX);
                let (control, there): (objc2::rc::Retained<NSControl>, bool) = match native(id, item) {
                    Some(Native::Popup(popup)) => {
                        let there = at < popup.numberOfItems();
                        if there {
                            popup.selectItemAtIndex(at);
                        }
                        (objc2::rc::Retained::into_super(objc2::rc::Retained::into_super(popup)), there)
                    }
                    Some(Native::Tabs(tabs)) => {
                        let there = at < tabs.segmentCount();
                        if there {
                            tabs.setSelectedSegment(at);
                        }
                        (objc2::rc::Retained::into_super(tabs), there)
                    }
                    _ => return done(false, "no such tabs or popup"),
                };
                if there {
                    // SAFETY: the control's own action and target.
                    unsafe { control.sendAction_to(control.action(), control.target().as_deref()) };
                }
                done(there, "it has no such choice")
            }
            Step::Draw { id, item, points } => {
                let Some(Native::Drawing(canvas)) = native(id, item) else { return done(false, "no such drawing") };
                done(canvas.draw_along(points), "there is no point to begin at")
            }
            Step::Press { id, item, key } => {
                let Some(Native::Drawing(canvas)) = native(id, item) else { return done(false, "no such drawing") };
                done(canvas.type_key(key), "it takes no keys")
            }
            Step::Close { window } => {
                let pane = self.shell.panes().into_iter().find(|p| p.id == Some(*window));
                if let Some(pane) = &pane {
                    pane.window.performClose(None);
                }
                done(pane.is_some(), "no such window")
            }
            Step::Answer { title } => {
                let number = self.shell.dialogs.number();
                let answered = self.shell.dialogs.answer(title);
                // The sheet slides away before it answers.
                let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
                while answered && self.shell.dialogs.waits(number) && std::time::Instant::now() < end {
                    self.settle(10);
                }
                done(answered, "no question with this choice")
            }
            Step::File { name } => {
                done(self.shell.dialogs.choose_file(&self.file(name, folder)), "no question for a file")
            }
            Step::Print => done(self.shell.dialogs.print(), "no question to print"),

            Step::Time { now } => {
                crate::send(Event::Time { now: *now });
                (true, String::new())
            }
            Step::Drop { .. } | Step::DropWeb { .. } | Step::MoveRow { .. } if !crate::drags::can_drag() => {
                done(false, "macOS lets nothing be dragged in a sandbox: run this outside of it")
            }
            Step::Drop { id, item, name } => {
                let Some((pane, at)) = self.middle(*id, *item) else { return done(false, "no such view") };
                done(crate::drags::drop_file(&pane, at, &self.file(name, folder)), "the window doesn't take it")
            }
            Step::DropWeb { id, item, name } => {
                let Some((pane, at)) = self.middle(*id, *item) else { return done(false, "no such view") };
                done(crate::drags::drop_data(&pane, at, &self.file(name, folder)), "the window doesn't take it")
            }
            Step::PickDay { id, item, day } => {
                let Some(Native::DatePicker(picker)) = native(id, item) else { return done(false, "no such date picker") };
                picker.setDateValue(&crate::dates::noon(*day));
                // SAFETY: its own action and target, as a click on its arrows sends it.
                unsafe { picker.sendAction_to(picker.action(), picker.target().as_deref()) };
                done(true, "")
            }
            Step::Divide { id, item, at } => {
                let Some(Native::Divider(divider)) = native(id, item) else { return done(false, "no such split") };
                done(divider.drag_to(f64::from(*at)), "it's in no window")
            }
            Step::MoveRow { id, item, row, to } => {
                let Some(Native::Table(table, target, _)) = native(id, item) else { return done(false, "no such table") };
                done(crate::drags::drag_row(&table, &target, *row, *to), "the table doesn't let it")
            }
            Step::Move { id, item, to } => {
                let Some(((pane, from), end)) = self.shell.pane_of(*id, *item).zip(self.frame(*id, *item)).zip(self.frame(*id, *to)) else {
                    return done(false, "no such grip");
                };
                let Some(Native::Grip(grip)) = native(id, item) else { return done(false, "it isn't a grip") };
                let middle = |r: &NSRect| NSPoint::new(r.origin.x + r.size.width / 2.0, r.origin.y + r.size.height / 2.0);
                let (from, end) = (middle(&from), middle(&end));
                let event = |kind: NSEventType, part: f64| {
                    let at = NSPoint::new(from.x, from.y + (end.y - from.y) * part);
                    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                        kind, at, NSEventModifierFlags::empty(), 0.0, pane.window.windowNumber(), None, 0, 1, 1.0,
                    )
                };
                if let Some(down) = event(NSEventType::LeftMouseDown, 0.0) {
                    grip.mouseDown(&down);
                }
                // A little beyond the middle, since on it is not past it.
                for tenth in 1..=11 {
                    if let Some(drag) = event(NSEventType::LeftMouseDragged, f64::from(tenth) / 10.0) {
                        grip.mouseDragged(&drag);
                    }
                }
                if let Some(up) = event(NSEventType::LeftMouseUp, 1.1) {
                    grip.mouseUp(&up);
                }
                (true, String::new())
            }
            Step::Tick { ms } => {
                let is_on = self.shell.core.borrow().timer().is_some();
                if is_on {
                    crate::send(Event::Tick { ms: *ms });
                }
                done(is_on, "the app's timer isn't on")
            }
            Step::Reopen => {
                self.shell.reopen();
                (true, String::new())
            }
            Step::OpenWith { saved } => {
                self.shell.open_with(saved);
                (true, String::new())
            }

            Step::Asks { window } => {
                let on = self.shell.dialogs.window().map(|w| w.title().to_string());
                (on.as_ref() == Some(window), format!("{on:?}"))
            }
            Step::Windows { titles } => {
                let panes = self.shell.panes();
                let open: Vec<String> = panes.iter().filter(|p| p.window.isVisible()).map(|p| p.window.title().to_string()).collect();
                (open == *titles, format!("{open:?}"))
            }
            Step::Picture { words } => {
                let mut why = "no picture has these words";
                for pane in self.shell.panes() {
                    for node in pane.shown.borrow().nodes() {
                        let there = match &node.show {
                            Show::Picture { name, words: own, .. } | Show::PictureButton { name, words: own, .. } if own == words => self.shell.pictures.image(name).is_some(),
                            Show::Symbol { name, words: own, .. } if own == words => symbol_image(name, words).is_some(),
                            _ => continue,
                        };
                        if there {
                            return (true, String::new());
                        }
                        why = "there is no such file or symbol";
                    }
                }
                (false, why.into())
            }
            Step::Looks { text, font, color } => {
                let natives = self.natives();
                let looks: Vec<bool> = natives.iter().filter_map(|n| match n {
                    Native::Text(label) if label.stringValue().to_string() == *text => {
                        Some(label.font().as_deref() == Some(&*font_of(*font)) && label.textColor().as_deref() == Some(&*color_of(*color)))
                    }
                    _ => None,
                }).collect();
                (looks.contains(&true), if looks.is_empty() { "no label shows it".into() } else { "it looks otherwise".into() })
            }
            Step::Shows { text } => (self.labels().contains(text), format!("{:?}", self.labels())),
            Step::Hides { text } => (!self.labels().contains(text), format!("{:?}", self.labels())),
            Step::Called { id, item, words } => {
                let says = native(id, item).and_then(|n| n.element()?.accessibilityLabel()).map(|label| label.to_string());
                (says.as_ref() == Some(words), format!("{says:?}"))
            }
            Step::Tip { id, item, words } => {
                let shown = native(id, item).and_then(|n| n.element()).map(|view| view.toolTip().map(|tip| tip.to_string()).unwrap_or_default());
                (shown.as_ref() == Some(words), format!("{shown:?}"))
            }
            Step::Holds { id, item, text } => {
                let held = match native(id, item) {
                    Some(Native::Field(field, _)) => Some(field.stringValue().to_string()),
                    Some(Native::Editor(editor, _)) => Some(editor.string().to_string()),
                    _ => None,
                };
                (held.as_ref() == Some(text), format!("{held:?}"))
            }
            Step::Gone { id, item } => done(native(id, item).is_none(), "it's there"),
            Step::On { id, item, on } => {
                let now = match native(id, item) {
                    Some(Native::Toggle(b)) => Some(b.state() == NSControlStateValueOn),
                    _ => None,
                };
                (now == Some(*on), format!("{now:?}"))
            }
            Step::Fetches { urls } => {
                let now: Vec<String> = self.shell.web.open().into_iter().map(|fetch| fetch.url).collect();
                (now == *urls, format!("{now:?}"))
            }
            Step::Spins { spins } => {
                let now = self.natives().iter().any(|n| matches!(n, Native::Progress(it) if it.isIndeterminate()));
                (now == *spins, format!("{now}"))
            }
            Step::Progress { done, of } => {
                let bars: Vec<(f64, f64)> = self.natives().iter().filter_map(|n| match n {
                    Native::Progress(bar) if !bar.isIndeterminate() => Some((bar.doubleValue(), bar.maxValue())),
                    _ => None,
                }).collect();
                (bars.contains(&(f64::from((*done).min(*of)), f64::from((*of).max(1)))), format!("{bars:?}"))
            }
            Step::Value { id, item, value } => {
                let now = match native(id, item) {
                    Some(Native::Slider(slider)) => Some(slider.doubleValue()),
                    _ => None,
                };
                (now == Some(f64::from(*value)), format!("{now:?}"))
            }
            Step::Chosen { id, item, title } => {
                let now = match native(id, item) {
                    Some(Native::Popup(popup)) => popup.selectedItem().map(|chosen| chosen.title().to_string()),
                    Some(Native::Tabs(tabs)) => tabs.labelForSegment(tabs.selectedSegment()).map(|label| label.to_string()),
                    _ => None,
                };
                (now.as_ref() == Some(title), format!("{now:?}"))
            }
            Step::Paints { id, item, x, y, color } => match native(id, item) {
                Some(Native::Drawing(canvas)) => canvas.paints(*x, *y, *color),
                _ => done(false, "no such drawing"),
            },
            Step::Pages { pages } => match self.shell.dialogs.now() {
                // As a PDF, which is how AppKit prints them too.
                Some(Dialog::Pdf { paper, .. } | Dialog::Print { paper, .. }) => match crate::paper::pdf(&paper, self.shell.main.window.mtm()).map(|data| crate::paper::pages_of(&data)) {
                    Ok(Some((count, size))) => {
                        let fits = (size.width - f64::from(paper.width)).abs() < 1.5 && (size.height - f64::from(paper.height)).abs() < 1.5;
                        (count == *pages && fits, format!("{count} pages of {} by {}", size.width, size.height))
                    }
                    Ok(None) => done(false, "what was made is no PDF"),
                    Err(why) => (false, why),
                },
                _ => done(false, "no question with pages"),
            },
            Step::Prints { page, x, y, color } => match self.shell.dialogs.now() {
                Some(Dialog::Pdf { paper, .. } | Dialog::Print { paper, .. }) if *page > 0 => crate::paper::paints(&paper, *page - 1, *x, *y, *color, self.shell.main.window.mtm()),
                Some(Dialog::Pdf { .. } | Dialog::Print { .. }) => done(false, "pages count from 1"),
                _ => done(false, "no question with pages"),
            },
            Step::Tools { window, titles } => {
                let pane = self.shell.panes().into_iter().find(|pane| pane.window.title().to_string() == *window);
                let Some(pane) = pane else { return (false, "no such window".into()) };
                let now: Vec<String> = pane.bar.real().into_iter().filter(|(_, _, enabled)| *enabled).map(|(_, title, _)| title).collect();
                (now == *titles, format!("{now:?}"))
            }
            Step::Status { title } => {
                let now = self.shell.bar.title(self.shell.main.window.mtm());
                (now.as_ref() == Some(title), format!("{now:?}"))
            }
            Step::Enabled { id, item, enabled } => {
                let now = match native(id, item) {
                    Some(Native::Button(b)) => Some(b.isEnabled()),
                    _ => None,
                };
                (now == Some(*enabled), format!("{now:?}"))
            }
            Step::Caret { id, item, after } => {
                let own = native(id, item).and_then(|n| n.text_view());
                let at = self.caret().filter(|view| own.as_ref() == Some(view)).map(|view| {
                    // AppKit counts UTF-16; a check counts characters.
                    let text = view.string().to_string().encode_utf16().take(view.selectedRange().location).collect::<Vec<_>>();
                    String::from_utf16_lossy(&text).chars().count()
                });
                (at == Some(*after), format!("{at:?}"))
            }
            Step::Rows { id, item, rows } => {
                let now = match native(id, item) {
                    Some(Native::Table(table, ..)) => Some(table.numberOfRows()),
                    Some(Native::Outline(outline, ..)) => Some(outline.numberOfRows()),
                    _ => None,
                };
                (now == Some(*rows as isize), format!("{now:?}"))
            }
            Step::Selected { id, item, row } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let now = crate::tables::selection(&table);
                // One row or none is said as before, and more of them as they are.
                (now == row.iter().copied().collect::<Vec<_>>(), if now.len() > 1 { format!("{now:?}") } else { format!("{:?}", now.first()) })
            }
            Step::SelectedRows { id, item, rows } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let now = crate::tables::selection(&table);
                (now == *rows, format!("{now:?}"))
            }
            Step::Day { id, item, day } => {
                let Some(Native::DatePicker(picker)) = native(id, item) else { return done(false, "no such date picker") };
                let now = crate::dates::day_of(&picker.dateValue());
                (now == *day, format!("{now}"))
            }
            Step::Divided { id, item, at } => {
                let Some(Native::Divider(divider)) = native(id, item) else { return done(false, "no such split") };
                let now = divider.first();
                (now == f64::from(*at), format!("{now}"))
            }
            Step::SortedBy { id, item, column, down } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let now = crate::views::arrow(&table);
                (now == Some((*column, *down)), format!("{now:?}"))
            }
            Step::Tool { id } => {
                let mtm = self.shell.main.window.mtm();
                let pane = self.shell.panes().into_iter().find(|pane| pane.bar.real().iter().any(|(other, _, enabled)| other == id && *enabled));
                if let Some(pane) = &pane {
                    // As a click has it.
                    self.shell.used.set(pane.id);
                }
                done(pane.is_some_and(|pane| pane.bar.click(*id, mtm)), "no such button in a toolbar that can be clicked")
            }
            Step::DragColumn { id, item, column, points } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let native = table.tableColumns().iter().find(|native| native.identifier().to_string() == column.to_string());
                if let Some(native) = &native {
                    let width = f64::from(*points).clamp(1.0, 10_000.0);
                    native.setMinWidth(native.minWidth().min(width));
                    // AppKit says that a column is as wide as this in the same way, whoever made it so.
                    native.setWidth(width);
                }
                done(native.is_some(), "no such column")
            }
            Step::MoveColumn { id, item, column, to } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let from = table.columnWithIdentifier(&NSString::from_str(&column.to_string()));
                let there = from >= 0 && (*to as isize) < table.numberOfColumns();
                if there && from != *to as isize {
                    table.moveColumn_toColumn(from, *to as isize);
                }
                done(there, "no such column, or no such place")
            }
            Step::Columns { id, item, order } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return (false, "no such table".into()) };
                let now: Vec<usize> = table.tableColumns().iter().filter_map(|native| native.identifier().to_string().parse().ok()).collect();
                (now == *order, format!("{now:?}"))
            }
            Step::Wide { id, item, column, points } => {
                let Some(Native::Table(table, ..)) = native(id, item) else { return done(false, "no such table") };
                let Some(column) = table.tableColumnWithIdentifier(&NSString::from_str(&column.to_string())) else { return done(false, "no such column") };
                ((column.width() - f64::from(*points)).abs() <= 1.0, format!("{} points", column.width()))
            }
            Step::Cell { id, item, row, column, text } => {
                let shown = match native(id, item) {
                    Some(Native::Table(table, ..)) if (*row as isize) < table.numberOfRows() && (*column as isize) < table.numberOfColumns() => {
                        crate::checks::cell(&table, &self.shell, *row, *column)
                    }
                    _ => None,
                };
                (shown.as_ref() == Some(text), format!("{shown:?}"))
            }
            Step::Marked { id, item, row, column, mark } => match self.cell_view(*id, *item, *row, *column) {
                Some(view) => (crate::cells::agrees(&view, mark), crate::cells::seen(&view)),
                None => (false, "no such cell".into()),
            },
            Step::Above { id, item, other, other_item } => {
                let (one, two) = (self.shell.pane_of(*id, *item), self.shell.pane_of(*other, *other_item));
                if !one.zip(two).is_some_and(|(one, two)| Rc::ptr_eq(&one, &two)) {
                    return (false, "not both in one window".into());
                }
                // A window's origin is its lower left corner.
                let frames = self.frame(*id, *item).zip(self.frame(*other, *other_item));
                (frames.is_some_and(|(a, b)| a.origin.y >= b.origin.y + b.size.height), format!("{frames:?}"))
            }
            Step::Apart { id, item, other, other_item } => {
                let Some((a, b)) = self.frame(*id, *item).zip(self.frame(*other, *other_item)) else { return (false, "no such view".into()) };
                let ends = |r: &NSRect| (r.origin.x + r.size.width, r.origin.y + r.size.height);
                let (one, two) = (self.shell.pane_of(*id, *item), self.shell.pane_of(*other, *other_item));
                let Some(pane) = one.zip(two).filter(|(one, two)| Rc::ptr_eq(one, two)).map(|(one, _)| one) else {
                    return (false, "in different windows".into());
                };
                let all = pane.content.frame().size;
                let inside = |r: &NSRect| r.origin.x >= 0.0 && r.origin.y >= 0.0 && ends(r).0 <= all.width && ends(r).1 <= all.height;
                let apart = ends(&a).0 <= b.origin.x || ends(&b).0 <= a.origin.x || ends(&a).1 <= b.origin.y || ends(&b).1 <= a.origin.y;
                (inside(&a) && inside(&b) && apart, format!("{a:?} {b:?} in {all:?}"))
            }
        }
    }

    /// A file for the app to have, which may be one of its own pictures.
    fn file(&self, name: &str, folder: &Path) -> PathBuf {
        let path = folder.join(name);
        let own = self.shell.pictures.own(name);
        if !path.exists() && own.exists() {
            let _ = std::fs::copy(own, &path);
        }
        path
    }

    /// The text of every label and button.
    fn labels(&self) -> Vec<String> {
        let text = |n: &Native| match n {
            Native::Text(label) => Some(label.stringValue().to_string()),
            Native::Button(b) | Native::Toggle(b) => Some(b.title().to_string()),
            _ => None,
        };
        self.natives().iter().filter_map(text).collect()
    }

    /// The controls of every window.
    fn natives(&self) -> Vec<Native> {
        self.shell.panes().iter().flat_map(|p| p.natives.borrow().to_vec()).collect()
    }
}
