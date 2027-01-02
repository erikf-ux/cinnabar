use super::*;
use crate::testing::{empty, stack};

#[test]
fn settings_survive_the_file_and_full_ones_fit_into_it() {
    let mut view = empty(0);
    for slot in 0..PLAYER_SLOTS {
        // As long as vanilla names get.
        let mut item = stack("waxed_weathered_cut_copper_stairs", 1, 64, 64);
        item.key.aux = u16::from(slot);
        view.slots.insert(Slot::Player(slot), Some(item));
    }
    let settings = Settings {
        sort_by: SortBy::Count,
        presets: (0..MAX_PRESETS)
            .map(|index| Preset::of(format!("Preset {index}"), &view))
            .collect(),
        ..Settings::default()
    };
    let json = settings.json();
    assert!(json.len() < mod_api::MAX_SETTINGS_BYTES, "{}", json.len());
    assert_eq!(Settings::parse(&json), settings);
    assert_eq!(
        settings.presets[0].item(3).unwrap().identifier,
        "minecraft:waxed_weathered_cut_copper_stairs"
    );
    assert_eq!(Settings::parse("{broken"), Settings::default());
    assert_eq!(Settings::parse(""), Settings::default());
}

#[test]
fn items_of_other_namespaces_and_empty_slots_keep_their_place() {
    let mut view = empty(0);
    let mut custom = stack("x", 1, 1, 1);
    custom.key.identifier = "server:ruby".into();
    view.slots.insert(Slot::Player(4), Some(custom.clone()));
    let preset = Preset::of("a".into(), &view);
    let settings = Settings {
        presets: vec![preset],
        ..Settings::default()
    };
    let read = Settings::parse(&settings.json());
    assert_eq!(read.presets[0].item(4), Some(&custom.key));
    assert_eq!(read.presets[0].item(3), None);
    assert!(!read.presets[0].is_empty());
}

#[test]
fn names_are_short_single_lines_and_new_ones_are_free() {
    assert_eq!(clean_name("  PvP\n "), Some("PvP".into()));
    assert_eq!(clean_name("§cRot"), Some("cRot".into()));
    assert_eq!(clean_name("   "), None);
    assert_eq!(clean_name(&"x".repeat(99)).unwrap().len(), MAX_NAME_CHARS);
    let view = empty(0);
    let settings = Settings {
        presets: vec![Preset::of("Preset 1".into(), &view)],
        ..Settings::default()
    };
    assert_eq!(settings.free_name(), "Preset 2");
}

/// Presets saved before the menu existed come back, with everything new at its default.
#[test]
fn a_file_of_the_first_version_keeps_its_presets() {
    let mut view = empty(0);
    view.slots
        .insert(Slot::Player(0), Some(stack("stone", 1, 1, 64)));
    let preset = serde_json::to_string(&Preset::of("PvP".into(), &view)).unwrap();
    let old = format!(r#"{{"sort_by":"Name","presets":[{preset}]}}"#);
    let settings = Settings::parse(&old);
    assert_eq!(settings.presets[0].name, "PvP");
    assert_eq!(settings.sort_by, SortBy::Name);
    assert!(settings.zoom && settings.buttons && settings.wheel && !settings.light);
    let wild = Settings::parse(r#"{"gamma":99999,"zoom_level":0}"#);
    assert_eq!((wild.gamma, wild.zoom_level), (MAX_GAMMA, MIN_ZOOM));
}
