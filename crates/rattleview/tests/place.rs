use rattleview::*;

const OWN: Size = Size { width: 50, height: 20 };

fn places(view: &View, width: u32, height: u32) -> Vec<(u32, u32, u32, u32)> {
    let layout = place(view, &vec![OWN; view.nodes().len()], Size { width, height });
    layout.places.iter().map(|p| (p.x, p.y, p.width, p.height)).collect()
}

fn label() -> View {
    text("x".into())
}

#[test]
fn a_row_shares_what_is_left_over() {
    let view = row(vec![label(), field(1, "", ""), field(2, "", "")]);
    // 501 less two gaps and the label is 435: 217 and 218.
    assert_eq!(places(&view, 501, 20), [(0, 0, 501, 20), (0, 0, 50, 20), (58, 0, 217, 20), (283, 0, 218, 20)]);
}

#[test]
fn space_pushes_apart_only_along_its_row() {
    let view = column(vec![row(vec![label(), space(), label()]), editor(1, "")]);
    let places = places(&view, 400, 300);
    assert_eq!(places[1], (0, 0, 400, 20), "the row isn't taller for it");
    assert_eq!(places[4], (350, 0, 50, 20));
    assert_eq!(places[5], (0, 28, 400, 272));
}

#[test]
fn views_shrink_to_their_least() {
    let view = row(vec![label(), field(1, "", "")]);
    let layout = place(&view, &[OWN; 3], Size { width: 128, height: 20 });
    assert_eq!(layout.least, Size { width: 128, height: 20 });
    assert_eq!((layout.places[1].width, layout.places[2].width), (40, 80));
}

#[test]
fn what_scrolls_is_placed_from_its_own_corner() {
    let view = column(vec![label(), scroll(1, column((0..50).map(|_| label()).collect()))]);
    let layout = place(&view, &vec![OWN; view.nodes().len()], Size { width: 300, height: 200 });
    let (outer, inner, last) = (layout.places[2], layout.places[3], layout.places[53]);
    assert_eq!((outer.y, outer.height, outer.inside), (28, 172, None));
    assert_eq!((inner.x, inner.y, inner.width, inner.height, inner.inside), (0, 0, 284, 50 * 28 - 8, Some(2)));
    assert_eq!((last.y, last.inside), (49 * 28, Some(2)));
}

#[test]
fn a_split_gives_the_first_what_it_asks_for_if_both_have_room() {
    let sides = |at: u32, width: u32| {
        let places = places(&split(1, at, editor(2, ""), table(3, vec![], 1, 0)), width, 300);
        (places[1], places[2])
    };
    // 500 less the divider's 8 is 492. An editor needs 120, and a table 160.
    assert_eq!(sides(200, 500), ((0, 0, 200, 300), (208, 0, 292, 300)));
    assert_eq!(sides(0, 500), ((0, 0, 120, 300), (128, 0, 372, 300)));
    assert_eq!(sides(u32::MAX, 500), ((0, 0, 332, 300), (340, 0, 160, 300)));
    // The second gets what a wider window adds, and gives it back.
    assert_eq!(sides(200, 900), ((0, 0, 200, 300), (208, 0, 692, 300)));
    assert_eq!(sides(200, 300), ((0, 0, 132, 300), (140, 0, 160, 300)));
    // With no room even for the first, it has what there is. A window never gets that small.
    assert_eq!(sides(200, 100), ((0, 0, 92, 300), (100, 0, 0, 300)));

    let view = split_down(1, 100, editor(2, ""), column(vec![label(), editor(3, "")]));
    let layout = place(&view, &vec![OWN; view.nodes().len()], Size { width: 400, height: 300 });
    assert_eq!(layout.least, Size { width: 120, height: 60 + 8 + 20 + 8 + 60 });
    let at = |place: usize| (layout.places[place].x, layout.places[place].y, layout.places[place].width, layout.places[place].height);
    assert_eq!((at(1), at(2)), ((0, 0, 400, 100), (0, 108, 400, 192)));
    assert_eq!(at(4), (0, 136, 400, 164));
}

/// In any window with room for the least sizes, views that one row or column
/// holds are inside it, in order and apart. And none panics in any window.
#[test]
fn views_are_inside_and_apart() {
    let mut seed = 0x5eed_u64;
    let mut below = |limit: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % limit
    };
    fn any(below: &mut impl FnMut(u64) -> u64, depth: u32) -> View {
        match below(if depth == 0 { 6 } else { 12 }) {
            0 => text("x".into()),
            1 => button(1, "x", true),
            2 => field(1, "", ""),
            3 => editor(1, ""),
            4 => table(1, vec![], 1, 0),
            5 => space(),
            6 => scroll(1, any(below, depth - 1)),
            kind @ (10 | 11) => {
                // Anywhere, also where there's no room for it.
                let at = if below(8) == 0 { u32::MAX } else { below(600) as u32 };
                let (first, second) = (any(below, depth - 1), any(below, depth - 1));
                if kind == 10 { split(1, at, first, second) } else { split_down(1, at, first, second) }
            }
            kind => {
                let children = (0..below(5)).map(|_| any(below, depth - 1)).collect();
                if kind < 8 { row(children) } else { column(children) }
            }
        }
    }
    for _ in 0..50_000 {
        let view = any(&mut below, 3);
        let huge = below(10) == 0;
        let sizes: Vec<Size> = view.nodes().iter().map(|_| if huge { Size { width: u32::MAX - below(3) as u32, height: u32::MAX } } else { Size { width: below(300) as u32, height: 1 + below(40) as u32 } }).collect();
        let least = place(&view, &sizes, Size { width: 0, height: 0 }).least;
        if huge {
            place(&view, &sizes, Size { width: u32::MAX, height: u32::MAX });
            continue;
        }
        let window = Size { width: least.width + below(500) as u32, height: least.height + below(500) as u32 };
        let places = place(&view, &sizes, window).places;
        check(&view, &places, 0);
    }
}

/// Checks the view at `at`, and gives the place after all it holds.
fn check(view: &View, places: &[Place], at: usize) -> usize {
    let (count, is_row) = match view.nodes()[at].show {
        Show::Row { count } => (count, true),
        Show::Column { count } => (count, false),
        Show::Split { down, .. } => (2, !down),
        Show::Scroll => return check(view, places, at + 1),
        _ => return at + 1,
    };
    let outer = places[at];
    let (mut child, mut free) = (at + 1, if is_row { outer.x } else { outer.y });
    for _ in 0..count {
        let p = places[child];
        assert!(p.x >= outer.x && p.y >= outer.y && p.x + p.width <= outer.x + outer.width && p.y + p.height <= outer.y + outer.height, "{p:?} outside {outer:?} in {view:?}");
        let (start, end) = if is_row { (p.x, p.x + p.width) } else { (p.y, p.y + p.height) };
        assert!(start >= free, "{p:?} covers the one before");
        free = end + 8;
        child = check(view, places, child);
    }
    child
}
