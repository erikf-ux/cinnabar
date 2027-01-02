use super::*;

fn of(name: &str) -> Option<Part> {
    part(&format!("textures/ui/{name}"), "control")
}

/// Panels, slots and buttons are glass; icons, arrows and everything unknown stay art.
#[test]
fn only_known_container_art_turns_into_glass() {
    assert_eq!(of("dialog_background_opaque"), Some(Part::Panel));
    assert_eq!(of("cell_image"), Some(Part::Slot(SlotTone::Plain)));
    assert_eq!(of("cell_image_red"), Some(Part::Slot(SlotTone::Missing)));
    assert_eq!(
        of("TabTopFrontLeftMost"),
        Some(Part::Tab {
            front: true,
            top: true
        })
    );
    assert_eq!(
        of("TabRightBackHover"),
        Some(Part::Tab {
            front: false,
            top: false
        })
    );
    for art in ["arrow_large", "close_button_default", "TabNew", "White"] {
        assert_eq!(of(art), None, "{art}");
    }
    assert_eq!(part("textures/custom/dialog_background_opaque", "x"), None);
    // The line over a recipe list goes; other plain white stays.
    for (control, line) in [("top_overlay", Some(Part::Nothing)), ("fill", None)] {
        assert_eq!(part("textures/ui/White", control), line);
    }
    let tab = "a/top/search_tab/icon";
    assert!(is_tab_icon("textures/ui/icon_recipe_construction", tab));
    assert!(!is_tab_icon(
        "textures/ui/icon_recipe_construction",
        "a/list/icon"
    ));
    assert!(!is_tab_icon("textures/ui/TabTopBack", tab));
    // Plain black is art of its own except behind the player's picture.
    assert_eq!(of("Black"), None);
    assert_eq!(part("textures/ui/Black", "player_bg"), Some(Part::Nothing));
}

#[test]
fn small_shapes_never_turn_inside_out() {
    assert_eq!(inset([0.0, 0.0, 18.0, 18.0], 0.5), [0.5, 0.5, 17.5, 17.5]);
    assert_eq!(inset([0.0, 0.0, 2.0, 18.0], 4.0), [0.5, 0.5, 1.5, 17.5]);
}

#[test]
fn the_top_of_a_pane_is_lighter_than_its_tint() {
    let [r, g, b, a] = lit([20, 24, 34, 120], 0.14);
    assert!(r > 20 && g > 24 && b > 34 && a > 120);
}
