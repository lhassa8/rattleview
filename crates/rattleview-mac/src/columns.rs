//! How wide the user left a table's columns, and in which order, for the next time that the table shows.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

/// How many tables it remembers, and how many columns of one.
const MOST: usize = 200;
const WIDEST: usize = 200;

/// A column as the user left it: the app's own number for it, how many points wide it is, and how wide the app said
/// that it is at the time, or 0 for the usual width.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Column {
    pub(crate) own: usize,
    pub(crate) width: f64,
    pub(crate) said: u32,
}

/// A table's id and item, and its columns from the left.
type Known = Vec<((u32, u32), Vec<Column>)>;

pub(crate) struct Columns {
    file: Option<PathBuf>,
    /// The one that changed last is last.
    known: RefCell<Known>,
    held: RefCell<Known>,
}

impl Columns {
    pub(crate) fn at(file: Option<PathBuf>) -> Columns {
        let columns = Columns { file, known: RefCell::default(), held: RefCell::default() };
        columns.load();
        columns
    }

    /// Reads them again, and forgets what wasn't saved. No file, or one with something else in it, only means that
    /// tables show as the app says.
    pub(crate) fn load(&self) {
        let known = self.file.as_ref().and_then(|file| fs::read_to_string(file).ok()).map_or_else(Vec::new, |text| read(&text));
        self.held.replace(known.clone());
        self.known.replace(known);
    }

    pub(crate) fn save(&self) {
        let Some(file) = &self.file else { return };
        if *self.held.borrow() == *self.known.borrow() {
            return;
        }
        let known = self.known.borrow().clone();
        // Nothing of the user's is lost if this fails, so they aren't told.
        let new = file.with_file_name("columns.new");
        if file.parent().is_some_and(|folder| fs::create_dir_all(folder).is_ok()) && fs::write(&new, write(&known)).is_ok() && fs::rename(&new, file).is_ok() {
            self.held.replace(known);
        }
    }

    /// For checks: as in the very first run.
    pub(crate) fn forget(&self) {
        self.known.take();
        self.held.take();
        if let Some(file) = &self.file {
            let _ = fs::remove_file(file);
        }
    }

    /// Takes note of a table's columns as they are now.
    pub(crate) fn note(&self, table: (u32, u32), columns: Vec<Column>) {
        if !is_whole(&columns) {
            return;
        }
        let mut known = self.known.borrow_mut();
        // Said again and again while a window is resized: only the last one is new.
        if known.last().is_some_and(|(other, same)| *other == table && *same == columns) {
            return;
        }
        known.retain(|(other, _)| *other != table);
        known.push((table, columns));
        if known.len() > MOST {
            known.remove(0);
        }
    }

    /// A table's columns as the user left them, if it had as many then as it has now.
    pub(crate) fn of(&self, table: (u32, u32), count: usize) -> Option<Vec<Column>> {
        self.known.borrow().iter().find(|(other, columns)| *other == table && columns.len() == count).map(|(_, columns)| columns.clone())
    }
}

/// Whether these are all of a table's columns, each once, with widths that a column can have.
fn is_whole(columns: &[Column]) -> bool {
    let mut seen = vec![false; columns.len()];
    !columns.is_empty()
        && columns.len() <= WIDEST
        && columns.iter().all(|column| {
            let is_new = seen.get(column.own).is_some_and(|seen| !*seen);
            if is_new {
                seen[column.own] = true;
            }
            is_new && (1.0..=10_000.0).contains(&column.width)
        })
}

/// A line for each table: its id and item, and then each column from the left as `own:width:said`.
fn write(known: &Known) -> String {
    let line = |((id, item), columns): &((u32, u32), Vec<Column>)| {
        let columns: Vec<String> = columns.iter().map(|c| format!("{}:{}:{}", c.own, c.width, c.said)).collect();
        format!("{id} {item} {}\n", columns.join(" "))
    };
    known.iter().map(line).collect()
}

/// Leaves out each line that it can't use: the file may hold anything.
fn read(text: &str) -> Known {
    let mut known = Known::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        let (Some(Ok(id)), Some(Ok(item))) = (words.next().map(str::parse::<u32>), words.next().map(str::parse::<u32>)) else { continue };
        let column = |word: &str| {
            let mut parts = word.split(':');
            let column = Column { own: parts.next()?.parse().ok()?, width: parts.next()?.parse().ok()?, said: parts.next()?.parse().ok()? };
            parts.next().is_none().then_some(column)
        };
        let Some(columns) = words.map(column).collect::<Option<Vec<Column>>>() else { continue };
        if is_whole(&columns) && !known.iter().any(|(other, _)| *other == (id, item)) && known.len() < MOST {
            known.push(((id, item), columns));
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(own: usize, width: f64, said: u32) -> Column {
        Column { own, width, said }
    }

    #[test]
    fn reads_what_it_wrote_and_nothing_else() {
        let known = vec![((1, 0), vec![column(2, 70.5, 70), column(0, 311.0, 0), column(1, 160.0, 0)]), ((u32::MAX, 7), vec![column(0, 1.0, u32::MAX)])];
        assert_eq!(read(&write(&known)), known);
        let bad = [
            "", "1", "1 0", "1 0 ", "x 0 0:10:0", "1 y 0:10:0", "1 0 0:10", "1 0 0:10:0:0", "1 0 1:10:0", "1 0 0:10:0 0:20:0", "1 0 0:10:0 2:20:0", "1 0 0:0:0", "1 0 0:NaN:0", "1 0 0:inf:0", "1 0 0:1e9:0", "1 0 0:-5:0",
            "1 0 a:10:0", "1 0 0:10:-1", "1 0  0:10:0", "-1 0 0:10:0",
        ];
        for line in bad {
            assert_eq!(read(line), vec![], "{line:?}");
        }
        // The first of two lines for a table counts.
        assert_eq!(read("1 0 0:10:0\n1 0 0:20:0\n"), vec![((1, 0), vec![column(0, 10.0, 0)])]);
    }

    #[test]
    fn has_a_table_as_it_was_left_last() {
        let columns = Columns::at(None);
        assert_eq!(columns.of((1, 0), 2), None);
        columns.note((1, 0), vec![column(0, 200.0, 0), column(1, 70.0, 70)]);
        columns.note((2, 0), vec![column(0, 50.0, 0)]);
        columns.note((1, 0), vec![column(1, 90.0, 70), column(0, 200.0, 0)]);
        assert_eq!(columns.of((1, 0), 2), Some(vec![column(1, 90.0, 70), column(0, 200.0, 0)]));
        // A table that has other columns now isn't the one that was left.
        assert_eq!(columns.of((1, 0), 3), None);
        assert_eq!(columns.of((1, 1), 2), None);
        // What isn't all of a table's columns is no news.
        columns.note((1, 0), vec![column(1, 90.0, 70), column(1, 200.0, 0)]);
        columns.note((1, 0), vec![column(0, 0.0, 0), column(1, 200.0, 0)]);
        assert_eq!(columns.of((1, 0), 2), Some(vec![column(1, 90.0, 70), column(0, 200.0, 0)]));
        columns.forget();
        assert_eq!(columns.of((1, 0), 2), None);
        for table in 0..=MOST as u32 {
            columns.note((table, 0), vec![column(0, 50.0, 0)]);
        }
        assert_eq!(columns.of((0, 0), 1), None);
        assert!(columns.of((1, 0), 1).is_some() && columns.of((MOST as u32, 0), 1).is_some());
    }
}
