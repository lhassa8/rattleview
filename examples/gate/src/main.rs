//! The phase 0 speed gate: `CHECK=1 cargo run --release -p gate`.

#[rustfmt::skip]
#[allow(clippy::empty_line_after_doc_comments, clippy::vec_init_then_push, clippy::implicit_saturating_sub)] // blanked marks, and plain code that is easy to prove
mod erased {
    include!(concat!(env!("OUT_DIR"), "/rattle/lib.rs"));
}
use erased::*;

use rattlekit_mac::{Window, checks};
use std::time::Duration;

fn main() {
    let window = Window { title: "Gate", width: 900.0, height: 800.0 };
    if std::env::var_os("CHECK").is_none() {
        return rattlekit_mac::run::<Gate>(window);
    }
    checks::run::<Gate>(window, |d| {
        let ms = Duration::from_millis;
        // A 120 Hz display draws a frame every 8.3 ms.
        let frame = Duration::from_micros(8_300);
        d.check("a million rows", d.rows() == 1_000_000, d.rows());
        d.check("opens in 500 ms", d.opened_in < ms(500), format!("{:.0?}", d.opened_in));
        let scrolled = d.scroll(600, 700.0);
        d.check("scrolls a page in a frame", scrolled.percentile(99) < frame, &scrolled);
        let jumped = d.scroll(200, 99_000.0);
        d.check("jumps in a frame", jumped.percentile(99) < frame, &jumped);
        d.check("the last row", d.cell(999_999, 0).as_deref() == Some("999999"), format!("{:?}", d.cell(999_999, 0)));

        // Each label is a real NSTextField, so AppKit's own time is the floor.
        // What is ours to keep small is what the app and the toolkit add.
        let bare = d.time(300, |d, _| d.count_labels_in_appkit(100));
        let ticked = d.time(300, |d, _| assert!(d.act("Tick")));
        let added = ticked.percentile(50).saturating_sub(bare.percentile(50));
        d.check("the toolkit adds under 1 ms to changing 200 labels", added < ms(1), format!("{added:.2?}"));
        println!("        with it: {ticked}");
        println!("   AppKit alone: {bare}");
        println!("   note: {} 120 Hz frame (8.3 ms) for 200 labels at once", if ticked.percentile(99) < frame { "within a" } else { "MISSES a" });
        d.check("the labels follow", d.texts().contains(&"99".to_string()) && d.texts()[2] == "0", &d.texts()[2]);

        d.select(3);
        d.check("a selection reaches the app", d.shows("Order 3"), format!("{:?}", &d.texts()[..2]));
        let reversed = d.time(100, |d, _| assert!(d.act("Reverse")));
        d.check("a million rows reload in a frame", reversed.percentile(99) < frame, &reversed);
        d.click("Reverse");
        d.check("the rows are reversed", d.cell(0, 0).as_deref() == Some("999999"), format!("{:?}", d.cell(0, 0)));
        d.check("the selected row stays", d.shows("Order 999996"), format!("{:?}", &d.texts()[..2]));
        d.type_text("naïve 漢字 🎉");
        d.check("typed text reaches the app", d.shows("Finding: naïve 漢字 🎉"), format!("{:?}", &d.texts()[..2]));
        d.check("nothing was made twice", d.rebuilds() == 1, d.rebuilds());
    });
}
