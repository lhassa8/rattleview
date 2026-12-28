use rattlekit::*;

/// A small generator, so the cases are the same on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn word(&mut self) -> String {
        ["", "a", "b"][self.below(3) as usize].to_string()
    }

    fn view(&mut self, depth: u32) -> View {
        let kinds = if depth == 0 { 5 } else { 7 };
        let id = self.below(2) as u32;
        match self.below(kinds) {
            0 => text(self.word()),
            1 => button(id, self.word(), self.below(2) == 0),
            2 => toggle(id, self.word(), self.below(2) == 0),
            3 => field(id, self.word(), self.word()),
            4 => table(id, vec![self.word()], self.below(3) as usize, self.below(2)),
            kind => {
                let children = (0..self.below(4)).map(|_| self.view(depth - 1)).collect();
                if kind == 5 { column(children) } else { row(children) }
            }
        }
    }
}

#[test]
fn changes_give_the_new_view() {
    let mut random = Random(0x5eed);
    let (mut changed, mut rebuilt) = (0, 0);
    for _ in 0..200_000 {
        let (old, new) = (random.view(2), random.view(2));
        match difference(&old, &new) {
            Difference::Changes(changes) => {
                changed += 1;
                assert!(changes.len() <= new.nodes().len());
                assert!(apply(old, changes) == new);
            }
            Difference::Rebuild => rebuilt += 1,
        }
    }
    // Both ways are really taken.
    assert!(changed > 1_000 && rebuilt > 1_000, "{changed} {rebuilt}");
}

#[test]
fn nothing_changes_for_the_same_view() {
    let mut random = Random(7);
    for _ in 0..10_000 {
        let view = random.view(3);
        assert!(difference(&view, &view.clone()) == Difference::Changes(vec![]));
    }
}

#[test]
fn a_container_counts_its_children() {
    let view = column(vec![row(vec![text("a".into()), text("b".into())]), text("c".into())]);
    let kinds: Vec<_> = view.nodes().iter().map(|n| match n { Node::Column { count } => format!("column {count}"), Node::Row { count } => format!("row {count}"), Node::Text { text } => text.clone(), _ => "?".into() }).collect();
    assert_eq!(kinds, ["column 2", "row 2", "a", "b", "c"]);
}
