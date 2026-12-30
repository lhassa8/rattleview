use std::collections::HashSet;

use rattleview::change::fits;
use rattleview::*;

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
        let id = self.below(2) as u32;
        let view = match self.below(if depth == 0 { 12 } else { 15 }) {
            0 => text(self.word()),
            1 => button(id, &self.word(), self.below(2) == 0),
            2 => toggle(id, &self.word(), self.below(2) == 0),
            3 => field(id, &self.word(), &self.word()),
            4 => table(id, vec![self.word()], self.below(3) as usize, self.below(2)),
            5 => editor(id, &self.word()),
            6 => outline(id, vec![line(id, 0, &self.word())]),
            7 => space(),
            8 => slider(id, self.below(3) as u32, 0, 2),
            9 => popup(id, vec![self.word()], self.below(2) as usize),
            10 => tabs(id, vec![self.word()], self.below(2) as usize),
            11 => drawing(id, &self.word(), 10, 10 + self.below(2) as u32, vec![oval(0, 0, self.below(3) as u32, 5, Color::Blue)]),
            12 => scroll(id, self.view(depth - 1)),
            kind => {
                let children = (0..self.below(4)).map(|_| self.view(depth - 1)).collect();
                if kind == 13 { column(children) } else { row(children) }
            }
        };
        view.of(self.below(3) as u32)
    }
}

/// What the shell does with a plan, with a node for each control. Checks
/// what it relies on.
fn rearranged(old: &View, new: &View, plan: &[Option<usize>]) {
    assert_eq!(plan.len(), new.nodes().len());
    let mut used = HashSet::new();
    for (node, from) in new.nodes().iter().zip(plan) {
        if let Some(at) = from {
            assert!(used.insert(*at), "used twice");
            assert!(fits(&old.nodes()[*at], node));
        }
    }
    // And nothing is made while an old one that fits is left over.
    for (node, _) in new.nodes().iter().zip(plan).filter(|(_, from)| from.is_none()) {
        assert!(!old.nodes().iter().enumerate().any(|(at, o)| !used.contains(&at) && fits(o, node)));
    }
}

#[test]
fn differences_give_the_new_view() {
    let mut random = Random(0x5eed);
    let (mut changed, mut moved) = (0, 0);
    for _ in 0..200_000 {
        let (old, new) = (random.view(2), random.view(2));
        match difference(&old, &new) {
            Difference::Changes(changes) => {
                changed += 1;
                assert!(apply(old.nodes().to_vec(), changes) == new.nodes());
            }
            Difference::Rearrange(plan) => {
                moved += 1;
                rearranged(&old, &new, &plan);
            }
        }
    }
    // Both ways are really taken.
    assert!(changed > 1_000 && moved > 1_000, "{changed} {moved}");
}

#[test]
fn nothing_changes_for_the_same_view() {
    let mut random = Random(7);
    for _ in 0..10_000 {
        let view = random.view(3);
        assert!(difference(&view, &view.clone()) == Difference::Changes(vec![]));
    }
}

fn list(items: &[u32]) -> View {
    column(items.iter().map(|i| row(vec![text(format!("{i}")), field(1, "", "")]).of(*i)).collect())
}

#[test]
fn a_view_is_kept_wherever_its_item_goes() {
    let (old, new) = (list(&[1, 2, 3]), list(&[9, 3, 1]));
    let Difference::Rearrange(plan) = difference(&old, &new) else { panic!("moved") };
    // column, then (row, text, field) of 1, 2 and 3.
    assert_eq!(plan, [Some(0), None, None, None, Some(7), Some(8), Some(9), Some(1), Some(2), Some(3)]);
}

#[test]
fn a_long_list_turned_round_is_quick() {
    let items: Vec<u32> = (1..=1000).collect();
    let (old, new) = (list(&items), list(&items.iter().rev().copied().collect::<Vec<_>>()));
    let start = std::time::Instant::now();
    let Difference::Rearrange(plan) = difference(&old, &new) else { panic!("moved") };
    println!("3001 views turned round in {:?}", start.elapsed());
    assert!(plan.iter().all(Option::is_some));
}
