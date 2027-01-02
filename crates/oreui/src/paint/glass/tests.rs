use super::*;
use crate::theme::{Appearance, BORDER, HEADER_STRIP, NEUTRAL, NEUTRAL100, OUTLINE, PRIMARY_ROLE};

fn read(size: [f32; 2], color: Rgba, inside: bool) -> Meaning {
    meaning(size, Appearance::Dark.surface(color), inside)
}

/// A dialog's outline becomes its pane; what it draws inside lies on that pane.
#[test]
fn boxes_turn_into_what_they_stand_for() {
    let large = [40.0, 30.0];
    assert!(matches!(read(large, BORDER, false), Meaning::Pane(_)));
    assert_eq!(read(large, BORDER, true), Meaning::Recess);
    let Meaning::Veil(idle) = read(large, NEUTRAL.fill, true) else {
        panic!("a neutral face lies over its pane");
    };
    let Meaning::Veil(hovered) = read(large, NEUTRAL.hovered, true) else {
        panic!("a hovered face lies over its pane");
    };
    assert!(
        hovered[3] > idle[3] + 15,
        "hovering shows: {idle:?} {hovered:?}"
    );
    // The one green button of a screen stays green.
    let Meaning::Veil(green) = read([20.0, 4.0], PRIMARY_ROLE.fill, true) else {
        panic!("a coloured face keeps its colour");
    };
    assert!(green[1] > green[0] && green[1] > green[2] && green[3] > 150);
    assert!(matches!(read(large, NEUTRAL100, true), Meaning::Recess));
}

/// Shadows and dark outlines go; focus marks, carets and progress stay.
#[test]
fn lines_keep_only_what_carries_meaning() {
    let line = [30.0, 0.2];
    assert_eq!(read(line, BORDER, true), Meaning::Nothing);
    assert_eq!(read(line, PRIMARY_ROLE.shadow, true), Meaning::Nothing);
    assert_eq!(read(line, OUTLINE, true), Meaning::Plain(OUTLINE));
    assert_eq!(
        read(line, PRIMARY_ROLE.fill, true),
        Meaning::Plain(PRIMARY_ROLE.fill)
    );
    assert_eq!(read(line, HEADER_STRIP, true), Meaning::Nothing);
}

/// A route that paints twice, as when a focused control scrolls into view, gets the same panes
/// again, and a dialog hides the words under it.
#[test]
fn panes_follow_what_is_painted() {
    use super::super::{Originals, TextLayoutCache, TextMetrics};
    let none: Option<&Originals> = None;
    let font = ui_engine::test_support::fixture_font();
    let (mut nodes, mut next) = (Vec::new(), 1);
    let mut layouts = TextLayoutCache::new(8, 4096);
    let metrics = TextMetrics::for_viewport([800, 600], ui::DpiScale::new(1.0).unwrap(), Some(2));
    let mut canvas = Canvas::new(&mut nodes, &mut next, &mut layouts, &font, metrics, 0, none);
    let look = ContainerGlass {
        blur: 8.0,
        tint: [20, 24, 34, 90],
        radius: 10.0,
    };
    canvas.set_glass(Some(look), [800.0, 600.0]);
    let pane = [100.0, 100.0, 500.0, 400.0];
    canvas.fill(pane, BORDER).unwrap();
    let painted = canvas.nodes.len();
    canvas.nodes.clear();
    canvas.fill(pane, BORDER).unwrap();
    assert_eq!(canvas.nodes.len(), painted);
    assert!(painted > 1 && canvas.glass.over.is_none());
    // A row cut off by its list still lies on the list's pane.
    let clip = canvas.begin_clip(pane).unwrap();
    let before = canvas.nodes.len();
    canvas
        .fill([100.0, 380.0, 500.0, 430.0], NEUTRAL.fill)
        .unwrap();
    assert_eq!(canvas.nodes.len(), before + 1);
    canvas.end_clip(clip);
    canvas.cover_panes();
    canvas.fill([200.0, 150.0, 450.0, 300.0], BORDER).unwrap();
    assert_eq!(canvas.glass.panes.len(), 1);
    assert!(canvas.glass.over.is_some());
}
