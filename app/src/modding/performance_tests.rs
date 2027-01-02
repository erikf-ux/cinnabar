use super::*;

/// Options that hold every setting and lower every limit.
fn everything() -> Options {
    Options {
        omit: Omissions::all(),
        keep: Helpers::all(),
        render_distance: Some(6),
        resolution: Some(75),
        entity_distance: Some(50),
        players: Some(20),
        player_distance: Some(48),
        mobs: Some(0),
        dropped_items: Some(16),
        block_entity_distance: Some(24),
        name_tag_distance: Some(32),
        particle_share: Some(25),
        particles: Some(512),
        particle_distance: Some(16),
        background_frame_rate: Some(20),
    }
}

/// Each option reaches its own video setting in the menu and its own draw limit, and ends there.
#[test]
fn options_hold_their_settings_and_restore_the_players_own() {
    let mut menu = MenuRuntime::new(true, 2, "Performance".into());
    let mut applied = [None; OVERRIDES];
    let values = |menu: &MenuRuntime| {
        overrides(None).map(|(id, _)| (id.index(), menu.settings_snapshot().0.value(id)))
    };
    let before = values(&menu);
    let options = everything();
    hold(Some(&options), &mut applied, &mut &mut menu);
    let wanted = overrides(Some(&options)).map(|(id, value)| (id.index(), value.unwrap()));
    assert_eq!(values(&menu), wanted);
    hold(None, &mut applied, &mut &mut menu);
    assert_eq!(values(&menu), before);

    let limits = limits(Some(&options));
    assert_eq!(
        limits,
        DrawLimits {
            players: Some(20),
            player_blocks: Some(48),
            mobs: Some(0),
            dropped_items: Some(16),
            block_entity_blocks: Some(24),
            name_tag_blocks: Some(32),
            actor_shadows: false,
            particle_percent: 25,
            particles: Some(512),
            particle_blocks: Some(16),
            break_particles: false,
            precipitation: false,
        }
    );
    assert_eq!(super::limits(None), DrawLimits::NONE);
}

/// The mod asks once: what the player then chooses in the menu stays until the mod wants
/// something else.
#[test]
fn a_setting_the_player_changes_wins_over_the_mod() {
    let mut menu = MenuRuntime::new(true, 2, "Performance".into());
    let mut applied = [None; OVERRIDES];
    let mut options = everything();
    let id = SettingId::RenderDistance;
    let mut hold = |mut menu: &mut MenuRuntime, options: Option<&Options>| {
        super::hold(options, &mut applied, &mut menu);
        menu.settings_snapshot().0.value(id)
    };
    assert_eq!(hold(&mut menu, Some(&options)), 6);
    menu.set_named_option(id, 11);
    assert_eq!(hold(&mut menu, Some(&options)), 11);
    options.render_distance = Some(7);
    assert_eq!(hold(&mut menu, Some(&options)), 7);
    assert_eq!(hold(&mut menu, None), 11);
}

/// A player who already draws less than the mod asks for keeps that, and the resolution follows
/// the player's own when a smaller window raises it again.
#[test]
fn a_mod_never_raises_resolution_or_entity_distance() {
    let mut menu = MenuRuntime::new(true, 2, "Performance".into());
    let mut applied = [None; OVERRIDES];
    let options = Options {
        entity_distance: Some(75),
        ..everything()
    };
    let (resolution, distance) = (SettingId::RenderResolution, SettingId::EntityDistance);
    menu.set_named_option(resolution, 50);
    menu.set_named_option(distance, 50);
    let values = |menu: &MenuRuntime| {
        let settings = menu.settings_snapshot().0;
        [settings.value(resolution), settings.value(distance)]
    };
    hold(Some(&options), &mut applied, &mut &mut menu);
    assert_eq!(values(&menu), [50, 50]);
    hold(None, &mut applied, &mut &mut menu);
    menu.set_named_option(resolution, 100);
    menu.set_named_option(distance, 100);
    hold(Some(&options), &mut applied, &mut &mut menu);
    assert_eq!(values(&menu), [75, 75]);
    // The player's own choice wins until the mod asks for something else.
    menu.set_named_option(resolution, 90);
    hold(Some(&options), &mut applied, &mut &mut menu);
    assert_eq!(values(&menu), [90, 75]);
}

/// A component that asks for render distance 6, no clouds, fewer sounds and 20 frames in the
/// background when it starts, and fails in its first frame.
fn component() -> String {
    // An option of a record: its tag, two sets of flags and thirteen optional numbers.
    let mut options = vec![1_u8, 0, 0, 0];
    // Clouds are the fifth visual and the small sound cache the fourth helper.
    options.extend([1 << 4, 0, 1 << 3, 0]);
    for field in 0..13 {
        let value: Option<u32> = match field {
            0 => Some(6),
            12 => Some(20),
            _ => None,
        };
        options.extend(u32::from(value.is_some()).to_le_bytes());
        options.extend(value.unwrap_or_default().to_le_bytes());
    }
    let data: String = options.iter().map(|byte| format!("\\{byte:02x}")).collect();
    let numbers = [
        "render-distance",
        "resolution",
        "entity-distance",
        "players",
        "player-distance",
        "mobs",
        "dropped-items",
        "block-entity-distance",
        "name-tag-distance",
        "particle-share",
        "particles",
        "particle-distance",
        "background-frame-rate",
    ]
    .map(|name| format!("(field \"{name}\" (option u32))"))
    .concat();
    format!(
        r#"(component
  (import "cinnabar:extension/performance@0.1.0" (instance $performance
    (type $omissions' (flags "anti-aliasing" "motion-blur" "smooth-lighting"
      "transparent-leaves" "clouds" "dynamic-lights" "other-cosmetics" "actor-shadows"
      "break-particles" "precipitation"))
    (export "omissions" (type $omissions (eq $omissions')))
    (type $helpers' (flags "occlusion-culling" "dynamic-resolution" "far-terrain"
      "small-sound-cache"))
    (export "helpers" (type $helpers (eq $helpers')))
    (type $options' (record (field "omit" $omissions) (field "keep" $helpers) {numbers}))
    (export "options" (type $options (eq $options')))
    (export "set-options" (func (param "options" (option $options))
      (result (result (error string)))))))
  (alias export $performance "set-options" (func $set))
  (core module $memory-module
    (memory (export "memory") 1)
    (data (i32.const 1024) "{data}")
    (func (export "realloc") (param i32 i32 i32 i32) (result i32) i32.const 32768))
  (core instance $mem (instantiate $memory-module))
  (alias core export $mem "memory" (core memory $memory))
  (alias core export $mem "realloc" (core func $realloc))
  (core func $lower (canon lower (func $set) (memory $memory) (realloc $realloc)))
  (core module $code
    (import "host" "set" (func $set (param i32 i32)))
    (import "host" "memory" (memory 1))
    (func (export "init") i32.const 1024 i32.const 512 call $set
      i32.const 512 i32.load8_u if unreachable end)
    (func (export "frame") unreachable))
  (core instance $host (export "set" (func $lower)) (export "memory" (memory $memory)))
  (core instance $run (instantiate $code (with "host" (instance $host))))
  (func (export "init") (canon lift (core func $run "init")))
  (func (export "frame") (canon lift (core func $run "frame"))))"#
    )
}

/// What a real mod asks for reaches every owner through the running system, and all of it ends
/// with the mod.
#[test]
fn a_mods_options_reach_the_game_and_end_with_the_mod() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("guest.wat");
    std::fs::write(&path, component()).unwrap();
    let grants = mod_host::ModGrants {
        performance: true,
        ..Default::default()
    };
    let host = mod_host::ModHost::load_with_grants(&path, grants).unwrap();
    let metadata = crate::modding::registration::HostMetadata::environment(0);

    let mut app = App::new();
    app.init_resource::<CameraSettingsAuthority>()
        .init_resource::<AudioSettings>()
        .insert_resource(MenuRuntime::new(true, 2, "Performance".into()));
    configure(&mut app);
    let state = |app: &mut App| {
        app.update();
        let world = app.world();
        let menu = world.resource::<MenuRuntime>().settings_snapshot().0;
        (
            menu.value(SettingId::RenderDistance),
            menu.value(SettingId::RenderClouds),
            world.resource::<AudioSettings>().save_memory,
            world.resource::<BackgroundFrameRate>().0,
        )
    };
    let usual = state(&mut app);
    app.insert_resource(crate::modding::ModRuntime::new(host, metadata));
    assert_eq!(state(&mut app), (6, 0, true, Some(20)));
    let mut runtime = app.world_mut().resource_mut::<crate::modding::ModRuntime>();
    assert!(runtime.hosts.host_mut(0).frame(false).is_err());
    assert_eq!(state(&mut app), usual);
}
