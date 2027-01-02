//! The menus drawn as glass at a mod's wish.

use super::*;
use launcher::menu::{MenuScreen, MenuView};
use mod_ui::mod_screens::ModScreensInput;
use render_model::UI_BLEND_BACKDROP;
use ui::container_glass::ContainerGlass;

/// Every control of a menu stays where it was, and turning the look off restores the menu.
#[test]
fn glass_menus_keep_their_controls_and_return_to_normal() {
    let player = player_state::PlayerState::new(1);
    let runtime = UiRuntime::new(1);
    let files = Arc::new(server_experience::screen::Files::default());
    let data = server_experience::screen::Modal::default();
    let look = ContainerGlass {
        blur: 10.0,
        tint: [18, 22, 32, 110],
        radius: 10.0,
    };
    for (screen, name) in [
        (MenuScreen::Home, "home"),
        (MenuScreen::Servers, "servers"),
        (MenuScreen::AddServer, "add-server"),
        (MenuScreen::Settings, "settings"),
        (MenuScreen::Pause, "pause"),
        (MenuScreen::Death, "death"),
    ] {
        let mut presentation =
            UiPresentationRuntime::new(super::super::forms::pack_harness::font()).unwrap();
        let mut view = MenuView::new(true, "Oehl".into());
        view.screen = screen;
        presentation.set_menu_view(Some(view));
        let mut frame = |glass: Option<ContainerGlass>, state: &str| {
            presentation.set_mod_screens(Some(ModScreensInput {
                id: "glass",
                files: &files,
                overlay: None,
                view: None,
                focus: None,
                glass: None,
                menu_glass: glass,
                chat_glass: None,
                data: &data,
            }));
            let mut image = None;
            // Long enough for a screen to finish fading in.
            for now in [0, 2_000, 4_000] {
                image = Some(
                    presentation
                        .build(
                            &player,
                            &runtime,
                            now,
                            [1280, 800],
                            DpiScale::new(1.0).unwrap(),
                        )
                        .unwrap(),
                );
            }
            let image = image.unwrap();
            crate::test_support::write_snapshot(&image, &format!("menu-{name}-{state}"));
            let panes = image
                .batches
                .iter()
                .filter(|batch| batch.blend_mode == UI_BLEND_BACKDROP)
                .count();
            let hits = presentation.menu.menu_hit_targets.clone();
            (panes, hits, crate::test_support::rasterize(&image))
        };
        let (none, controls, flat) = frame(None, "flat");
        let (panes, on_glass, glass) = frame(Some(look), "glass");
        assert_eq!(none, 0, "{name}");
        assert!(panes > 0, "{name}");
        assert!(!controls.is_empty() && controls == on_glass, "{name}");
        assert!(glass != flat, "{name}");
        let (_, _, again) = frame(None, "flat-again");
        assert!(again == flat, "{name} returns to its own look");
    }
}
