//! The open chat on glass, with the history a mod keeps, over a stand-in for vanilla's chat.

use super::{chat_screen_tests::gameplay_runtime, *};
use assets::UiTexturePlacement;
use mod_ui::mod_screens::ModScreensInput;
use render_model::UI_BLEND_BACKDROP;
use ui::chat_log::{ChatClock, ChatCombine, ChatLogStyle};
use ui::container_glass::ContainerGlass;

/// The templates the built-in chat inherits.
const BASE: &str = r##"{
    "namespace": "chat",
    "messages_scrolling_panel": {"type": "panel", "controls": [
        {"view": {"type": "scroll_view", "size": ["100%", "100%"],
            "scroll_content": "rows", "scroll_view_port": "viewport",
            "jump_to_bottom_on_update": true, "controls": [
                {"viewport": {"type": "panel", "clips_children": true, "controls": [
                    {"rows@chat.messages_stack_panel": {}}]}}]}}]},
    "messages_stack_panel": {"type": "stack_panel",
        "$scrolling_content_anchor_from": "bottom_left",
        "$scrolling_content_anchor_to": "bottom_left",
        "anchor_from": "$scrolling_content_anchor_from",
        "anchor_to": "$scrolling_content_anchor_to",
        "factory": {"name": "messages_factory", "max_children_size": 100,
            "control_ids": {"chat_screen_messages": "chat.messages_text"}}},
    "messages_text": {"type": "panel", "size": ["100%", "100%c"], "controls": [
        {"text": {"type": "label", "text": "#text", "localize": false,
            "bindings": [{"binding_name": "#text"}]}}]},
    "auto_complete_panel_contents_with_item": {"type": "panel", "size": ["100%", 10],
        "controls": [{"text": {"type": "label", "text": "#auto_complete_text",
            "localize": false}}]}
}"##;
const COMMON: &str = r##"{
    "namespace": "common",
    "base_screen_empty_panel": {"type": "panel"},
    "base_screen": {"type": "screen", "controls": [{"content@$screen_content": {}}]}
}"##;

fn placement(name: &str) -> UiTexturePlacement {
    UiTexturePlacement {
        path: format!("textures/ui/{name}").into(),
        page: 0,
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    }
}

#[test]
fn the_glass_chat_keeps_its_history_times_and_counts() {
    let carrier = crate::test_support::carrier(
        &[("ui/chat_screen.json", BASE), ("ui/ui_common.json", COMMON)],
        &["Black", "White", "dialog_background_opaque"].map(placement),
    );
    let mut presentation =
        UiPresentationRuntime::new(super::super::forms::pack_harness::font()).unwrap();
    presentation.enable_json_ui_inline(carrier).unwrap();
    let mut player = player_state::PlayerState::new(1);
    let mut runtime = gameplay_runtime(&mut player);
    let log = runtime.chat_log_mut();
    log.set_clock(|| 52_325);
    log.set_server("Hub");
    log.set_style(Some(ChatLogStyle {
        rows: 1_000,
        keep: true,
        clock: ChatClock::Seconds,
        combine: ChatCombine::Consecutive,
    }));
    for line in ["Mia: Wer kommt mit in die Mine?", "§aWillkommen!"] {
        runtime.push_local_chat_line(line.into(), 0);
    }
    runtime.begin_session(7);
    for line in [
        "§aWillkommen!",
        "§aWillkommen!",
        "Tom: Ich bin bei 120 64 -380 und warte dort auf dich, bring bitte noch Holz mit",
        "§e<Mia> gleich da",
        "§bNeustart in 9 s",
    ] {
        runtime.push_local_chat_line(line.into(), 0);
    }
    runtime.open_chat(&mut player);
    runtime.insert_chat_text("Nachricht").unwrap();
    let files = Arc::new(server_experience::screen::Files::default());
    let data = server_experience::screen::Modal::default();
    let glass = ContainerGlass {
        blur: 10.0,
        tint: [18, 22, 32, 110],
        radius: 10.0,
    };
    let mut frame = |glass: Option<ContainerGlass>, name: &str| {
        presentation.set_mod_screens(Some(ModScreensInput {
            id: "glass",
            files: &files,
            overlay: None,
            view: None,
            focus: None,
            glass: None,
            menu_glass: None,
            chat_glass: glass,
            data: &data,
        }));
        let mut image = None;
        for _ in 0..3 {
            image = Some(
                presentation
                    .build(
                        &player,
                        &runtime,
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
        let texts: Vec<String> = presentation
            .chat_draw_nodes()
            .iter()
            .filter_map(|node| match &node.draw {
                json_ui::Draw::Text { text, .. } if node.key.contains("messages_panel") => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        (panes, texts, crate::test_support::rasterize(&image))
    };
    let (none, texts, plain) = frame(None, "chat-plain");
    assert_eq!(none, 0);
    assert_eq!(
        texts[..4],
        [
            "§7[14:32:05]§r Mia: Wer kommt mit in die Mine?",
            "§7[14:32:05]§r §aWillkommen!",
            "§8---- §7Hub §8----",
            "§7[14:32:05]§r §aWillkommen!§r §e[x2]",
        ]
    );
    let (panes, on_glass, _) = frame(Some(glass), "chat-glass");
    assert!(panes > 0);
    assert_eq!(on_glass, texts);
    let (_, _, again) = frame(None, "chat-plain-again");
    assert!(again == plain, "switching it off restores the chat");
}
