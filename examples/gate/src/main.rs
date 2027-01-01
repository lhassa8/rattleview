//! The phase 0 speed gate: `CHECK=1 cargo run --release -p gate`. With `CHECK=net`, what `net.rs` checks instead.

#[rustfmt::skip]
#[allow(clippy::empty_line_after_doc_comments, clippy::vec_init_then_push, clippy::implicit_saturating_sub)] // blanked marks, and plain code that is easy to prove
mod erased {
    include!(concat!(env!("OUT_DIR"), "/rattle/lib.rs"));
}
use erased::*;

mod net;

use rattleview_mac::checks;
use std::time::{Duration, Instant};

fn main() {
    match std::env::var("CHECK").ok().as_deref() {
        None => return rattleview_mac::main::<Gate>("dev.rattleview.gate", ""),
        Some("net") => net::run(),
        Some(_) => {}
    }
    checks::run::<Gate>(|d| {
        let ms = Duration::from_millis;
        // A 120 Hz display draws a frame every 8.3 ms.
        let frame = Duration::from_micros(8_300);
        let made = d.made();
        d.check("a million rows", d.rows() == 1_000_000, d.rows());
        d.check("opens in 500 ms", d.opened_in < ms(500), format!("{:.0?}", d.opened_in));
        let scrolled = d.scroll(600, 700.0);
        d.check("scrolls a page in a frame", scrolled.percentile(99) < frame, &scrolled);
        let jumped = d.scroll(200, 99_000.0);
        d.check("jumps in a frame", jumped.percentile(99) < frame, &jumped);
        d.check("the last row", d.cell(999_999, 0).as_deref() == Some("999999"), format!("{:?}", d.cell(999_999, 0)));

        // Each label is a real NSTextField, so AppKit's own time is the floor.
        // What is ours to keep small is what the app and the toolkit add.
        // The two take turns, so that both get whatever else the Mac is doing just then. One after the other, the
        // difference came out anywhere from 0.6 to 1.5 ms on a busy evening.
        let (mut bare, mut ticked) = (checks::Times::default(), checks::Times::default());
        for _ in 0..6 {
            bare.add(d.time(50, |d, _| d.count_labels_in_appkit(100)));
            ticked.add(d.time(50, |d, _| assert!(d.act("Tick"))));
        }
        let added = ticked.percentile(50).saturating_sub(bare.percentile(50));
        d.check("the toolkit adds under 1 ms to changing 200 labels", added < ms(1), format!("{added:.2?}"));
        println!("        with it: {ticked}");
        println!("   AppKit alone: {bare}");
        println!("   note: {} 120 Hz frame (8.3 ms) for 200 labels at once", if ticked.percentile(99) < frame { "within a" } else { "MISSES a" });
        d.check("the labels follow", d.texts().contains(&"99".to_string()) && d.texts()[2] == "0", &d.texts()[2]);

        d.select(3);
        d.check("a selection reaches the app", d.shows("Order 3"), format!("{:?}", &d.texts()[..2]));
        // After a pause, the first few take longer, whether it's this Mac or AppKit that has to wake up. That's what a
        // single click gets, so it's told. The check is of how many can follow one another.
        std::thread::sleep(ms(1000));
        let first = d.time(1, |d, _| assert!(d.act("Reverse")));
        println!("   note: the first reload after a pause takes {:.0?}", first.percentile(99));
        d.time(19, |d, _| assert!(d.act("Reverse")));
        let reversed = d.time(100, |d, _| assert!(d.act("Reverse")));
        d.check("a million rows reload in a frame", reversed.percentile(99) < frame, &reversed);
        d.click("Reverse");
        d.check("the rows are reversed", d.cell(0, 0).as_deref() == Some("999999"), format!("{:?}", d.cell(0, 0)));
        d.check("the selected row stays", d.shows("Order 999996"), format!("{:?}", &d.texts()[..2]));
        d.type_text("naïve 漢字 🎉");
        d.check("typed text reaches the app", d.shows("Finding: naïve 漢字 🎉"), format!("{:?}", &d.texts()[..2]));
        let clock = |d: &rattleview_mac::checks::Driver| {
            let text = d.texts().into_iter().find(|t| t.ends_with(" ticks")).unwrap_or_default();
            let numbers: Vec<u64> = text.split(' ').filter_map(|word| word.parse().ok()).collect();
            (numbers[0], numbers[1])
        };
        let start = Instant::now();
        d.click("Clock");
        d.settle(1500);
        let (told, turns) = clock(d);
        let passed = start.elapsed().as_millis() as u64;
        d.check("a timer tells how much time passed", told <= passed && passed - told < 200, format!("{told} of {passed} ms"));
        d.check("a timer ticks as often as it's asked to", (12..=15).contains(&turns), turns);
        d.click("Clock");
        d.settle(400);
        d.check("a timer stops", clock(d) == (told, turns) || clock(d).1 == turns + 1, format!("{:?}", clock(d)));
        d.check("nothing was made twice", d.made() == made, d.made() - made);
        d.check("a picture that another app promises can be dropped", d.takes_promise(), "");
        let (given, then) = d.moves_and_reopens();
        d.check("the window opens where it was left", given == then, format!("{given:?} {then:?}"));
    });
}
