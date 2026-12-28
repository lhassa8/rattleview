//! `cargo run -p counter`, or with `CHECK=1` to have it check itself.

#[rustfmt::skip]
#[allow(clippy::empty_line_after_doc_comments, clippy::vec_init_then_push, clippy::implicit_saturating_sub)] // blanked marks, and plain code that is easy to prove
mod erased {
    include!(concat!(env!("OUT_DIR"), "/rattle/lib.rs"));
}
use erased::*;

use rattlekit_mac::{Window, checks};

fn main() {
    let window = Window { title: "Counter", width: 320.0, height: 120.0 };
    if std::env::var_os("CHECK").is_none() {
        return rattlekit_mac::run::<Counter>(window);
    }
    checks::run::<Counter>(window, |d| {
        d.check("starts at 0", d.shows("Count: 0"), format!("{:?}", d.texts()));
        d.check("can't go below 0", !d.click("Less"), "the button is off");
        d.click("More");
        d.check("a click counts", d.shows("Count: 1"), format!("{:?}", d.texts()));
        d.click("By ten");
        d.click("More");
        d.check("the checkbox sets the step", d.shows("Count: 11"), format!("{:?}", d.texts()));
        for _ in 0..200 {
            d.click("More");
        }
        d.check("stops at the limit", d.shows("Count: 1000") && !d.click("More"), format!("{:?}", d.texts()));
        d.check("nothing was made twice", d.rebuilds() == 1, d.rebuilds());
    });
}
