//! The glass look of container screens: what it replaces and what it must leave alone.

use super::*;
use crate::ui_runtime::presentation::ServerUiPack;
use mod_ui::mod_screens::ModScreensInput;
use render_model::UI_BLEND_BACKDROP;
use ui::container_glass::ContainerGlass;

/// The personal inventory in vanilla's texture names, large enough to look at.
fn screen() -> serde_json::Value {
    let at = |mut control: serde_json::Value, x: i32, y: i32| {
        control["offset"] = serde_json::json!([x, y]);
        control["anchor_from"] = "top_left".into();
        control["anchor_to"] = "top_left".into();
        control
    };
    let image = |texture: &str, size: [i32; 2], layer: i32| {
        serde_json::json!({"type": "image", "size": size, "layer": layer,
            "texture": format!("textures/ui/{texture}"), "keep_ratio": false})
    };
    let words = |text: &str| {
        serde_json::json!({"type": "label", "text": text, "localize": false, "layer": 3,
            "color": [0.3, 0.3, 0.3]})
    };
    let bound = |name: &str, collection: &str| {
        serde_json::json!([{"binding_type": "collection",
            "binding_collection_name": collection, "binding_name": name}])
    };
    let mut document = serde_json::json!({"namespace": "crafting"});
    let mut controls = vec![
        serde_json::json!({"bg": image("dialog_background_opaque", [176, 166], 0)}),
        serde_json::json!({"title": at(words("Crafting"), 97, 8)}),
        serde_json::json!({"name": at(words("Inventory"), 7, 73)}),
        serde_json::json!({"well": at(image("player_preview_border", [54, 72], 1), 25, 7)}),
        serde_json::json!({"player_bg": at(image("Black", [52, 70], 2), 26, 8)}),
        serde_json::json!({"arrow": at(image("arrow_large", [22, 15], 1), 130, 30)}),
    ];
    for (collection, [columns, rows], [x, y]) in [
        ("inventory_items", [9, 3], [7, 83]),
        ("hotbar_items", [9, 1], [7, 141]),
        ("armor_items", [1, 4], [7, 7]),
        ("crafting_input_items", [2, 2], [90, 20]),
        ("crafting_output_items", [1, 1], [152, 28]),
    ] {
        document[format!("{collection}_cell")] = serde_json::json!({
            "type": "button", "size": [18, 18], "hover_control": "hover", "controls": [
                {"cell": image("cell_image", [18, 18], 1)},
                {"icon": {"type": "custom", "renderer": "inventory_item_renderer", "layer": 2,
                    "size": [16, 16], "bindings": bound("#item_renderer_data", collection)}},
                {"count": {"type": "label", "text": "#inventory_stack_count", "layer": 6,
                    "localize": false, "anchor_from": "bottom_right",
                    "anchor_to": "bottom_right", "shadow": true,
                    "bindings": bound("#inventory_stack_count", collection)}},
                {"hover": {"type": "panel", "layer": 4, "controls": [
                    {"highlight": image("highlight_slot", [16, 16], 1)},
                    {"border": image("focus_border_white", [18, 18], 2)}]}},
            ],
            "button_mappings": []
        });
        controls.push(serde_json::json!({collection: at(serde_json::json!({
            "type": "grid", "size": [columns * 18, rows * 18], "layer": 2,
            "grid_dimensions": [columns, rows], "collection_name": collection,
            "grid_item_template": format!("crafting.{collection}_cell")}), x, y)}));
    }
    document["inventory_screen"] = serde_json::json!({"type": "screen", "controls": [
        {"window": {"type": "panel", "size": [176, 166], "controls": controls}}]});
    document
}

/// The screen with flat stand-ins for the textures it names, sliced as vanilla's are.
fn pack() -> ServerUiPack {
    let mut textures = Vec::new();
    for (name, color, side, slice) in [
        ("dialog_background_opaque", [198, 198, 198, 255], 16, 4),
        ("cell_image", [139, 139, 139, 255], 10, 1),
        ("player_preview_border", [139, 139, 139, 255], 16, 1),
        ("highlight_slot", [98, 181, 49, 255], 4, 1),
        ("focus_border_white", [255, 255, 255, 0], 5, 1),
        ("Black", [0, 0, 0, 255], 4, 0),
        ("arrow_large", [139, 139, 139, 255], 16, 0),
    ] {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(side, side, image::Rgba(color))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        textures.push((format!("textures/ui/{name}.png"), png));
        if slice > 0 {
            let sidecar = serde_json::json!({"nineslice_size": slice, "base_size": [side, side]});
            textures.push((
                format!("textures/ui/{name}.json"),
                sidecar.to_string().into_bytes(),
            ));
        }
    }
    ServerUiPack {
        ui_layers: vec![vec![(
            "ui/crafting.json".into(),
            screen().to_string().into_bytes(),
        )]],
        textures,
        ..Default::default()
    }
}

/// Glass draws a pane that shows the world and drops the grey art, without moving a slot, and
/// switching it off brings back exactly the old picture.
#[test]
fn a_glass_inventory_keeps_every_slot_where_it_was() {
    let mut player = player_state::PlayerState::new(1);
    let mut runtime = session(&mut player);
    runtime.toggle_inventory(&mut player, None);
    runtime.set_server_ui(Some(std::sync::Arc::new(pack())));
    let mut presentation = crate::test_support::undrawn_container();
    let files = std::sync::Arc::new(server_experience::screen::Files::default());
    let data = server_experience::screen::Modal::default();
    let mut frame = |runtime: &UiRuntime, glass: Option<ContainerGlass>, name: &str| {
        presentation.set_mod_screens(Some(ModScreensInput {
            id: "glass",
            files: &files,
            overlay: None,
            view: None,
            focus: None,
            glass,
            menu_glass: None,
            chat_glass: None,
            data: &data,
        }));
        let mut image = None;
        // Hover and artwork follow one frame later.
        for _ in 0..3 {
            image = Some(
                presentation
                    .build(
                        &player,
                        runtime,
                        0,
                        [1280, 800],
                        DpiScale::new(1.0).unwrap(),
                    )
                    .unwrap(),
            );
        }
        let image = image.unwrap();
        crate::test_support::write_snapshot(&image, name);
        let panes = image
            .batches
            .iter()
            .filter(|batch| batch.blend_mode == UI_BLEND_BACKDROP)
            .count();
        let hits = presentation
            .engine_container_frame()
            .map(|frame| frame.hits.clone())
            .unwrap();
        (panes, hits, crate::test_support::rasterize(&image))
    };
    let dark = ContainerGlass {
        blur: 10.0,
        tint: [18, 22, 32, 110],
        radius: 10.0,
    };
    let light = ContainerGlass {
        tint: [235, 241, 255, 70],
        ..dark
    };
    let (plain_panes, plain_hits, plain) = frame(&runtime, None, "glass-off");
    let (panes, hits, shown) = frame(&runtime, Some(dark), "glass-dark");
    assert_eq!((plain_panes, hits == plain_hits), (0, true));
    assert!(panes > 0 && !hits.is_empty());
    let grey = |image: &image::RgbaImage| {
        image
            .pixels()
            .filter(|pixel| pixel.0[..3] == [198, 198, 198])
            .count()
    };
    assert!(grey(&plain) > 1000);
    assert_eq!(grey(&shown), 0, "no panel art is left");
    let (_, _, pale) = frame(&runtime, Some(light), "glass-light");
    assert!(pale != shown, "a new look redraws the kept picture");
    runtime.set_inventory_pointer_gui(Some([150., 110.]));
    frame(&runtime, Some(dark), "glass-hover");
    runtime.set_inventory_pointer_gui(None);
    let (_, _, again) = frame(&runtime, None, "glass-off-again");
    assert!(again == plain, "switching it off restores the screen");
}

/// Every rounding and display scale the look allows keeps its light inside the panel and its
/// colour visible: nothing brightens the world around it, and dark glass stays dark.
#[test]
fn glass_keeps_its_shape_and_colour_at_every_rounding() {
    let mut player = player_state::PlayerState::new(1);
    let mut runtime = session(&mut player);
    runtime.toggle_inventory(&mut player, None);
    runtime.set_server_ui(Some(std::sync::Arc::new(pack())));
    let files = std::sync::Arc::new(server_experience::screen::Files::default());
    let data = server_experience::screen::Modal::default();
    for (tint, dark) in [([18, 22, 32, 77], true), ([235, 242, 255, 77], false)] {
        for (radius, dpi) in (0..=32)
            .map(|half| half as f32 * 0.5)
            .flat_map(|radius| [1.0, 1.25, 2.0].map(|dpi| (radius, dpi)))
        {
            let mut presentation = crate::test_support::undrawn_container();
            let mut image = None;
            for _ in 0..2 {
                presentation.set_mod_screens(Some(ModScreensInput {
                    id: "glass",
                    files: &files,
                    overlay: None,
                    view: None,
                    focus: None,
                    glass: Some(ContainerGlass {
                        blur: 10.0,
                        tint,
                        radius,
                    }),
                    menu_glass: None,
                    chat_glass: None,
                    data: &data,
                }));
                image = Some(
                    presentation
                        .build(
                            &player,
                            &runtime,
                            0,
                            [1280, 800],
                            DpiScale::new(dpi).unwrap(),
                        )
                        .unwrap(),
                );
            }
            let picture = crate::test_support::rasterize(&image.unwrap());
            let case = format!("radius {radius}, scale {dpi}, dark {dark}");
            let scene = picture.get_pixel(0, 0).0;
            // Light drawn anywhere stretches this box; the shadow only darkens.
            let mut lit = [u32::MAX, u32::MAX, 0, 0];
            for (x, y, pixel) in picture.enumerate_pixels() {
                if (0..3).any(|channel| pixel.0[channel] > scene[channel] + 2) {
                    lit = [lit[0].min(x), lit[1].min(y), lit[2].max(x), lit[3].max(y)];
                }
            }
            let [width, height] = [lit[2] - lit[0] + 1, lit[3] - lit[1] + 1];
            let margin = picture
                .get_pixel(lit[0] + width * 3 / 176, picture.height() * 2 / 3)
                .0;
            assert!(
                width.abs_diff(528) <= 2 && height.abs_diff(498) <= 2,
                "{case}: light covers {width}x{height}"
            );
            assert_eq!(margin[0] < scene[0], dark, "{case}: {margin:?}");
        }
    }
}
