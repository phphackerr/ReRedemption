use super::*;
#[cfg(target_os = "windows")]
use crate::app::cursor::CursorLook;
use std::fs;
#[test]
fn slot_numbers_and_scroll() {
    let temp = tempfile::tempdir().unwrap();
    let campaign =
        re_save::nsg::NsgFile::create("test.nsc", &[Default::default()], "", "player").unwrap();
    let header = campaign.main_bytes();
    for n in [0, 12, 29] {
        let dir = directory(temp.path(), n);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("!main.nsg"), &header).unwrap();
    }
    let mut menu = SaveMenu::default();
    let layout = UiLayout::default();
    menu.refresh(temp.path(), Page::Load, &layout, &Default::default());
    assert_eq!(
        menu.rows.iter().map(|s| s.number).collect::<Vec<_>>(),
        [0, 12, 29]
    );
    menu.step(1);
    assert_eq!(menu.rows[menu.selected].number, 12);
    menu.refresh(temp.path(), Page::Save, &layout, &Default::default());
    assert_eq!(menu.rows.len(), 29);
    assert_eq!(menu.rows[0].number, 1);
    for _ in 0..40 {
        menu.step(1);
    }
    assert_eq!(menu.rows[menu.selected].number, 29);
    assert_eq!(menu.first, menu.limit());
}
#[test]
#[ignore = "GAME_DATA with the game's own SP saves"]
fn a_new_leader_takes_guids_as_the_game_gave_them() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut shell = WindowShell::default();
    re_assets::mount_default_game_data(Arc::get_mut(&mut shell.provider).unwrap(), &root)?;
    let player = shell
        .render_build_cache
        .player_template_runtime_plan(&shell.provider, "christof", PLAYER_VISUAL_THING_GUID)?
        .context("Unknown player")?;
    // The game's first save has the letter at 1, the sword at 2, the sword's trail at 3, the
    // fist at 4 and the leader at 5.
    let names: Vec<_> = player
        .made_first
        .iter()
        .map(|made| match made {
            re_scene::templates::MadeFirst::Item(Some(i)) => {
                Some(player.starting_items[*i].template_name.to_ascii_lowercase())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        [
            Some("cuthbertletter".to_owned()),
            Some("broadsword".to_owned()),
            None,
            None
        ]
    );
    let saved = read_slot(&directory(&root, 0))?;
    let leader = &saved.campaign.party[saved.campaign.active];
    assert_eq!(leader.guid as usize, player.made_first.len() + 1);
    Ok(())
}

#[test]
#[ignore = "GAME_DATA with the game's own SP saves"]
fn save_slot_roundtrip() -> Result<()> {
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let temp = tempfile::tempdir()?;
    let mut shell = WindowShell::default();
    re_assets::mount_default_game_data(Arc::get_mut(&mut shell.provider).unwrap(), &root)?;
    let mut count = 0;
    let mut shapes = 0;
    for n in 0..30 {
        let dir = directory(&root, n);
        if !dir.join("!main.nsg").exists() {
            continue;
        }
        let mut saved = read_slot(&dir).with_context(|| format!("SP{n}"))?;
        let loc = &saved.campaign.locations[saved.campaign.current];
        let name = loc.name.clone();
        let info = re_scene::load_chronicle(&shell.provider, &saved.campaign.chronicle)?;
        let location = info
            .locations
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(&name))
            .context("Unknown location")?;
        let scene =
            scene_path_for_window_chronicle_location(&shell.provider, location, Some(&loc.scene));
        let request = WindowLoadRequest::Chronicle {
            chronicle: saved.campaign.chronicle.clone(),
            location: Some(name.clone()),
            entrance: None,
        };
        let context = build_window_script_sequence_context(&shell.provider, &request)?;
        let progress = shell.slot_progress(&saved)?;
        let player = shell
            .render_build_cache
            .player_template_runtime_plan(
                &shell.provider,
                progress.saved_template.as_deref().unwrap(),
                PLAYER_VISUAL_THING_GUID,
            )?
            .context("Unknown player")?;
        let items = shell
            .render_build_cache
            .thing_template_metadata_catalog(&shell.provider)?;
        let exits = saved.exits()?;
        let plan = re_scene::build_render_scene_plan(&shell.provider, &scene)?;
        let types = plan
            .instances
            .iter()
            .filter_map(|i| Some((i.thing_guid as i32, i.thing_type?)))
            .collect();
        let mut game = load_script_runtime(
            &shell.provider,
            &plan.instances,
            &[ScriptSceneLayer {
                scene_path: scene,
                thing_index_offset: 0,
                alternate_starts: vec![],
            }],
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &types,
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &[PLAYER_VISUAL_THING_GUID as i32].into(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            Default::default(),
            &plan.starting_items,
            &[],
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &items,
            &mut shell.codex_runtime_template,
            context.as_ref(),
            Some(&player),
            Some(([0.; 3], [0.; 3])),
            &exits,
            &progress,
            Default::default(),
        )?
        .context("Missing runtime")?;
        saved.restore(&mut game)?;
        let matched = saved.matched_objects(&game)?;
        println!("SP{n}: {matched} matched world objects");
        assert!(matched > 0);
        let guid = game.current_player_guid();
        assert_eq!(
            game.world_state.party_player_guids.len(),
            saved.campaign.party.len()
        );
        let actor = &saved.campaign.party[saved.campaign.active];
        assert_eq!(game.thing_position(guid), Some(actor.position));
        assert_eq!(
            game.world_state.actors[&guid].inventory.len(),
            actor.items.len()
        );
        let xp = actor.xp;
        let item_count = actor.items.len();
        let pos = [15., -37., 200.];
        let fresh = SaveGame::new_game(&info, &actor.name)?;
        for snapshot in [&mut saved, &mut { fresh }] {
            snapshot.update(
                &game,
                &name,
                "test",
                pos,
                25.,
                Some(0),
                &exits,
                &shell.provider,
                &plan,
            )?;
            write_slot(temp.path(), 1, snapshot, true)?;
            assert!(write_slot(temp.path(), 1, snapshot, false).is_err());
            assert!(write_slot(temp.path(), 30, snapshot, true).is_err());
            let result = read_slot(&directory(temp.path(), 1))?;
            assert_eq!(result.campaign.party.len(), snapshot.campaign.party.len());
            for (other, expected) in result.campaign.party.iter().zip(&snapshot.campaign.party) {
                assert_eq!(other.position, expected.position);
                assert_eq!(other.items.len(), expected.items.len());
            }
            let hero = &result.campaign.party[result.campaign.active];
            assert_eq!(hero.position, pos);
            assert_eq!(hero.xp, xp);
            assert_eq!(hero.items.len(), item_count);
        }
        // What the records say of an actor is what the game wrote of it.
        let mut fresh = SaveGame::new_game(&info, &saved.campaign.party[0].name)?;
        fresh.update(
            &game,
            &name,
            "test",
            pos,
            25.,
            Some(0),
            &exits,
            &shell.provider,
            &plan,
        )?;
        let theirs = read_slot(&dir)?;
        let of = |actor: &re_save::thing::Actor| {
            let mut actor = actor.clone();
            // This scene was loaded without what the actors hold.
            actor.inventory.clear();
            actor.unarmed = None;
            actor.equipped = [0; 6];
            // Effects go by the clock and the numbers of their own campaign.
            actor.effects.clear();
            // So do the scripts of disciplines, and each load turns their order round.
            for discipline in &mut actor.disciplines {
                discipline.values[4] = 0;
            }
            actor
                .disciplines
                .sort_by_key(|discipline| format!("{:?}", discipline.name));
            actor
        };
        let leader = |save: &SaveGame| match &save.campaign.campaign().party[0].data {
            re_save::thing::ThingData::Player(actor, player) => (of(actor), player.clone()),
            _ => panic!("The leader is not a player"),
        };
        assert_eq!(leader(&fresh), leader(&theirs));
        let current = theirs.campaign.current;
        let ours = re_save::World::parse(&fresh.worlds[&current])?;
        for thing in &re_save::World::parse(&theirs.worlds[&current])?.things {
            let Some(actor) = thing.actor() else { continue };
            let made = ours
                .things
                .iter()
                .find(|t| t.layer == thing.layer && t.scene_index == thing.scene_index)
                .and_then(|t| t.actor())
                .with_context(|| format!("No {:?}", thing.template))?;
            assert_eq!(of(made), of(actor), "{:?}", thing.template);
        }
        // Disciplines, their quick slots and the name come back as they were saved.
        let run = |game: &mut GameRuntime, cmd: &str, arg: &str| {
            game.console_gameplay(cmd, &[arg.to_owned()])
        };
        run(&mut game, "addalldisciplines", "2")?;
        run(&mut game, "rename", "Tester")?;
        run(&mut game, "aura", "Calm")?;
        assert!(game.assign_actor_discipline_hot_slot(guid, "celerity", 3));
        // Something a script took the shape from has none after a load either.
        let hidden = plan
            .instances
            .iter()
            .filter(|i| matches!(i.thing_type, Some(0 | 2)))
            .map(|i| i.thing_guid as i32)
            .find(|id| {
                game.world_state
                    .things
                    .get(id)
                    .is_some_and(|t| t.in_world && t.collide_type != 0)
            });
        let shape = |game: &GameRuntime| hidden.map(|id| game.world_state.things[&id].collide_type);
        let set_shape = |game: &mut GameRuntime, kind| {
            if let Some(thing) = hidden.and_then(|id| game.world_state.things.get_mut(&id)) {
                thing.collide_type = kind;
            }
        };
        let stood = shape(&game);
        set_shape(&mut game, 0);
        let save = |game: &GameRuntime, fresh: &mut SaveGame| {
            fresh.update(
                game,
                &name,
                "test",
                pos,
                25.,
                Some(0),
                &exits,
                &shell.provider,
                &plan,
            )?;
            anyhow::Ok(fresh.campaign.party[0].clone())
        };
        let before = save(&game, &mut fresh)?;
        let disciplines = &before.traits.as_ref().unwrap().disciplines;
        assert!(
            disciplines
                .iter()
                .any(|d| (d.name.as_str(), d.level, d.slot) == ("celerity", 2, 3))
        );
        assert_eq!(before.player.display_name, "Tester");
        run(&mut game, "addalldisciplines", "4")?;
        run(&mut game, "rename", "Other")?;
        run(&mut game, "aura", "Angry")?;
        assert!(game.assign_actor_discipline_hot_slot(guid, "celerity", 1));
        if let Some(kind) = stood {
            set_shape(&mut game, kind);
            shapes += 1;
        }
        fresh.restore(&mut game)?;
        assert_eq!(shape(&game), stood.map(|_| 0));
        let mut after = save(&game, &mut fresh)?;
        // Each read turns the order of the disciplines round.
        let traits = after.traits.as_mut().unwrap();
        traits.disciplines = traits.disciplines.drain(..).rev().collect();
        assert_eq!(after.traits, before.traits);
        assert_eq!(after.player, before.player);
        count += 1;
    }
    assert!(count > 0 && shapes > 0);
    Ok(())
}
#[cfg(all(test, target_os = "windows"))]
#[test]
#[ignore = "Requires GAME_DATA with the game's own saves and a Windows GPU"]
fn save_window_roundtrip() -> Result<()> {
    use winit::platform::windows::EventLoopBuilderExtWindows;
    let events = winit::event_loop::EventLoop::builder()
        .with_any_thread(true)
        .build()?;
    #[allow(deprecated)]
    let window = Arc::new(events.create_window(Window::default_attributes().with_visible(false))?);
    let config = re_render::RenderSurfaceConfig::from_window_size(window.inner_size());
    let root = PathBuf::from(std::env::var("GAME_DATA")?);
    let mut shell = WindowShell::default();
    shell.renderer = Some(pollster::block_on(re_render::SurfaceRenderer::new(
        window, config,
    ))?);
    re_assets::mount_default_game_data(Arc::get_mut(&mut shell.provider).unwrap(), &root)?;
    let temp = tempfile::tempdir()?;
    let mut tested = 0;
    for n in 0..30 {
        if !directory(&root, n).join("!main.nsg").is_file() {
            continue;
        }
        let mut saved = read_slot(&directory(&root, n))?;
        use re_save::nsw::{Capture, Timer, WorldWriter, parse_nsw};
        let current = saved.campaign.current;
        let bytes = &saved.worlds[&current];
        let mut world = parse_nsw(bytes, current)?;
        let mut probe = None;
        if let Some(obj) = world.objects.iter_mut().find(|o| {
            o.script
                .as_ref()
                .is_some_and(|s| s.class_name == "ClickExit" && !s.data.is_empty())
        }) {
            let script = obj.script.as_mut().unwrap();
            let mut data = 1u32.to_le_bytes().to_vec();
            for value in ["TEST_EXIT_DESCRIPTION", "TestDestination"] {
                data.extend((value.len() as u32).to_le_bytes());
                data.extend(value.as_bytes());
            }
            script.data = data.clone();
            // The exit asks for the name of its location anew each time its scene begins.
            data.truncate(data.len() - 4 - "TestDestination".len());
            probe = Some(data);
            world.timers.push(Timer {
                script: script.guid,
                id: 721,
                delay_ms: 12345,
                params: [4, 3, 2, 1],
            });
            world.captures.push(Capture {
                target: obj.guid,
                script: script.guid,
                id: 731,
            });
            let (timers, captures) = (world.timers.clone(), world.captures.clone());
            let writer =
                WorldWriter::resume(world, &Default::default(), &re_save::thing::Thing::new)?;
            saved
                .worlds
                .insert(current, writer.finish(&timers, &captures));
        }
        shell.game_data = temp.path().to_owned();
        write_slot(temp.path(), 29, &saved, true)?;
        free_replaced_gpu_resources(&shell)?;
        shell.load_slot(29)?;
        let save = shell.saves.loaded.as_ref().unwrap();
        let actor = &save.campaign.party[save.campaign.active];
        let pos = actor.position;
        let player = shell.player.as_ref().context("Missing controller")?;
        assert_eq!(player.controller.position, pos);
        assert_eq!(player.health, actor.health);
        let runtime = shell.script_runtime.as_ref().unwrap();
        assert_eq!(
            runtime.world_state.party_player_guids.len(),
            save.campaign.party.len()
        );
        println!(
            "SP{n} {} matched objects, {} party members",
            save.matched_objects(runtime)?,
            save.campaign.party.len()
        );
        let layout = |save: &SaveGame| {
            save.campaign
                .party
                .iter()
                .map(|actor| {
                    actor
                        .items
                        .iter()
                        .map(|item| (item.template.clone(), item.slot, item.grid))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let first_layout = layout(save);
        shell.game_data = temp.path().to_owned();
        shell.save_slot((n % 29) + 1, None)?;

        // Check reconstruction independently of in-place world updates.
        let loaded = shell.saves.loaded.as_mut().unwrap();
        let current = loaded.campaign.current;
        let first = loaded.worlds.remove(&current).unwrap();
        let rebuilt = shell.snapshot_slot(None)?;
        for bytes in [&first, &rebuilt.worlds[&current]] {
            if let Some(data) = &probe {
                let world = parse_nsw(bytes, current)?;
                assert!(
                    world
                        .objects
                        .iter()
                        .any(|o| o.script.as_ref().is_some_and(|s| s.data.starts_with(data))),
                    "SP{n} script data"
                );
                assert!(
                    world
                        .timers
                        .iter()
                        .any(|t| t.id == 721 && t.delay_ms == 12345 && t.params == [4, 3, 2, 1]),
                    "SP{n} timer"
                );
                assert!(world.captures.iter().any(|c| c.id == 731), "SP{n} capture");
            }
        }
        // Nothing is both carried and lying about.
        let world = parse_nsw(&rebuilt.worlds[&current], current)?;
        for item in rebuilt.campaign.party.iter().flat_map(|m| &m.items) {
            assert!(
                world.objects.iter().all(|o| o.guid != item.guid),
                "SP{n} {} is in two places",
                item.template
            );
        }
        let templates = |bytes: &[u8]| -> Result<Vec<_>> {
            let mut names: Vec<_> = re_save::nsw::parse_nsw(bytes, current)?
                .objects
                .into_iter()
                .map(|o| {
                    (
                        o.layer == re_save::nsw::SceneLayer::Base,
                        o.name.to_ascii_lowercase(),
                    )
                })
                .collect();
            names.sort();
            Ok(names)
        };
        assert_eq!(templates(&first)?, templates(&rebuilt.worlds[&current])?);
        shell.saves.loaded = None;
        free_replaced_gpu_resources(&shell)?;
        shell.load_slot((n % 29) + 1)?;
        assert_eq!(shell.player.as_ref().unwrap().controller.position, pos);
        let reloaded = shell.saves.loaded.as_ref().unwrap();
        assert_eq!(layout(reloaded), first_layout, "SP{n} inventory layout");
        tested += 1;
    }
    assert!(tested > 0);
    // Exercise the writer without a previous NSG as a template.
    let fresh = tempfile::tempdir()?;
    shell.game_data = fresh.path().to_owned();
    shell.saves = Default::default();
    shell.current_request = None;
    shell.persistent_rpg_state = Default::default();
    shell.sequence_exit_state = Default::default();
    shell.script_runtime = None;
    free_replaced_gpu_resources(&shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("OldTownDay".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    shell.check_console_roundtrip()?;
    // Use a distinct position and health to detect resets to scene defaults.
    let runtime = shell
        .script_runtime
        .as_mut()
        .context("No OldTown runtime")?;
    let barrel = runtime
        .world_state
        .things
        .keys()
        .copied()
        .find(|&id| {
            runtime
                .thing_template_name(id)
                .is_some_and(|s| s.eq_ignore_ascii_case("container_barrel1"))
        })
        .context("No barrel")?;
    let mut moved = runtime.thing_position(barrel).context("Missing position")?;
    moved[0] += 1.25;
    runtime
        .world_state
        .seed_container_profile(barrel, 2, 0.625f32.to_bits());
    runtime.seed_thing_position(barrel, moved);
    runtime.render_positions.insert((0, barrel as u32), moved);
    assert_eq!(runtime.thing_position(barrel), Some(moved));
    let spawned = runtime
        .spawn_unowned_nex_thing(
            runtime.current_player_guid(),
            "rat_small_wander",
            moved,
            [0.; 3],
        )
        .projectile_guid
        .context("No dynamic rat")?;
    runtime
        .world_state
        .seed_actor_health_profile_bits(spawned, 7f32.to_bits(), 18f32.to_bits());
    runtime
        .world_state
        .seed_actor_base_stat_bits(spawned, 3, 12.5f32.to_bits());
    let item = runtime
        .spawn_unowned_nex_thing(runtime.current_player_guid(), "vitaered", moved, [0.; 3])
        .projectile_guid
        .context("No dynamic item")?;
    runtime
        .world_state
        .seed_thing_kind(item, re_game::RuntimeThingKind::Item);
    runtime
        .world_state
        .things
        .get_mut(&item)
        .unwrap()
        .item_charges = 17;
    shell.save_slot(28, None)?;
    let dynamic = |save: &SaveGame| -> Result<Vec<_>> {
        Ok(re_save::nsw::parse_nsw(&save.worlds[&2], 2)?
            .objects
            .into_iter()
            .filter(|o| o.layer == re_save::nsw::SceneLayer::Dynamic)
            .map(|o| (o.guid, o.name, o.charges))
            .collect())
    };
    let first = dynamic(shell.saves.loaded.as_ref().unwrap())?;
    assert!(
        first
            .iter()
            .any(|(_, name, charges)| name == "vitaered" && *charges == Some(17))
    );
    assert_eq!(dynamic(&shell.snapshot_slot(None)?)?, first);
    assert!(directory(fresh.path(), 28).join("location_2.nsw").is_file());
    shell.saves = Default::default();
    free_replaced_gpu_resources(&shell)?;
    shell.load_slot(28)?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let rats: Vec<_> = runtime
        .world_state
        .things
        .keys()
        .copied()
        .filter(|&id| {
            runtime
                .thing_template_name(id)
                .is_some_and(|s| s.eq_ignore_ascii_case("rat_small_wander"))
                && runtime.thing_position(id) == Some(moved)
        })
        .collect();
    assert_eq!(rats.len(), 1);
    assert_eq!(
        runtime.world_state.actors[&rats[0]].health_bits,
        7f32.to_bits()
    );
    assert_eq!(
        runtime.world_state.actors[&rats[0]].base_stat_bits[&3],
        12.5f32.to_bits()
    );
    assert!(
        runtime
            .world_state
            .things
            .iter()
            .any(|(&id, t)| t.item_charges == 17
                && runtime.thing_template_name(id).as_deref() == Some("vitaered"))
    );
    assert_eq!(dynamic(&shell.snapshot_slot(None)?)?, first);
    shell
        .script_runtime
        .as_mut()
        .unwrap()
        .mark_thing_removed(rats[0]);
    let removed = shell.snapshot_slot(None)?;
    assert!(
        !re_save::nsw::parse_nsw(&removed.worlds[&2], 2)?
            .objects
            .iter()
            .any(|o| o.position == moved && o.name.eq_ignore_ascii_case("rat_small_wander"))
    );
    assert_eq!(
        shell
            .script_runtime
            .as_ref()
            .unwrap()
            .thing_position(barrel),
        Some(moved)
    );
    assert_eq!(
        shell.script_runtime.as_ref().unwrap().world_state.things[&barrel].container_health_bits,
        0.625f32.to_bits()
    );
    assert!(shell.player.is_some());
    free_replaced_gpu_resources(&shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("ConventDay".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    shell.save_slot(27, None)?;
    assert_eq!(read_slot(&directory(fresh.path(), 27))?.worlds.len(), 2);
    a_walk_shows_after_a_blow(&mut shell)?;
    a_click_on_the_cross_opens_the_save_screen(&mut shell)?;
    scripts_remember_what_has_happened(&mut shell)?;
    the_first_quest_is_there_in_the_morning(&mut shell)?;
    the_barkeep_puts_a_potion_on_the_bar(&mut shell)?;
    a_balm_found_on_the_way_heals(&mut shell)?;
    the_smith_buys_and_sells(&mut shell)?;
    a_discipline_lasts_as_long_as_its_level_says(&mut shell)?;
    hands_open_while_the_player_talks(&mut shell)?;
    keys_open_panes_that_leave_the_world_its_clicks(&mut shell)?;
    boxes_ask_before_anything_is_lost(&mut shell)?;
    containers_give_up_what_they_hold(&mut shell)?;
    blood_is_drunk_from_the_neck(&mut shell)?;
    death_ends_the_game_unless_someone_is_left(&mut shell)?;
    quitting_a_game_leads_to_the_main_menu(&mut shell)?;
    an_autosave_opens_its_scene_again(&mut shell)
}

/// Control passes to the next of the party when its leader dies; once no one is left the game
/// says so, and the menu to load another still opens.
#[cfg(all(test, target_os = "windows"))]
fn death_ends_the_game_unless_someone_is_left(shell: &mut WindowShell) -> Result<()> {
    shell.game_over_font = load_window_bitmap_font(&shell.provider, r"ui\defaultFont15.nfd");
    assert!(shell.game_over_font.is_some());
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let leader = runtime.current_player_guid();
    let lives = |shell: &WindowShell, guid: i32| shell.actor_lives(guid);
    let friend = runtime
        .world_state
        .actors
        .values()
        .find(|actor| actor.guid != leader && actor.flags & THING_AF_DEAD == 0)
        .context("No one to follow")?
        .guid;
    let party = runtime.world_state.party_player_guids.clone();
    runtime.world_state.party_player_guids = vec![leader, friend];
    shell.execute_window_console_line("killme");
    shell.advance_game_over();
    assert!(!lives(shell, leader) && shell.game_over.is_none());
    assert_eq!(shell.current_player_guid(), friend);
    shell.execute_window_console_line("killme");
    shell.advance_game_over();
    let over = shell.game_over_overlay_frame().context("Not over")?;
    let string = |shell: &WindowShell, key: &str| shell.localized_rollover_string(key);
    assert_eq!(over.lines[0], string(shell, "RPG_ENDGAME_PARTYDEAD"));
    let advice = string(shell, "RPG_ENDGAME_PRESSESC");
    assert_eq!(over.lines[1..].join(" "), advice);
    assert!(over.lines.len() <= over.room);
    // One without humanity takes the rest along.
    shell.forget_game_over();
    let runtime = shell.script_runtime.as_mut().unwrap();
    runtime.world_state.party_player_guids = party;
    shell.switch_status_bar_player(leader);
    for command in ["revive", "humanity 50"] {
        shell.execute_window_console_line(command);
    }
    shell.advance_game_over();
    assert!(lives(shell, leader) && shell.game_over.is_none());
    shell.execute_window_console_line("humanity 0");
    shell.advance_game_over();
    let over = shell.game_over_overlay_frame().context("Not over")?;
    let lost = string(shell, "RPG_ENDGAME_HUMANITYLOST").replace("%P", "");
    assert!(over.lines[0].ends_with(lost.trim()) && !lives(shell, leader));
    shell.toggle_escape_menu();
    assert!(shell.escape_menu.is_some() && shell.game_over.is_some());
    shell.escape_menu = None;
    Ok(())
}

/// The player's fists make way for open hands while a conversation holds them, and come back
/// with its end.
#[cfg(all(test, target_os = "windows"))]
fn hands_open_while_the_player_talks(shell: &mut WindowShell) -> Result<()> {
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let player = runtime.current_player_guid();
    steps_are_heard_once(shell, player)?;
    let open = |shell: &mut WindowShell, open: bool| {
        let runtime = shell.script_runtime.as_mut().unwrap();
        let actor = runtime.world_state.actors.get_mut(&player).unwrap();
        if open {
            actor.flags2 |= ACTOR_OPEN_HANDS_FLAG2;
        } else {
            actor.flags2 &= !ACTOR_OPEN_HANDS_FLAG2;
        }
        shell.sync_runtime_model_surface_visibility();
    };
    let render_guid = shell.render_actor_thing_guid(player).unwrap();
    open(shell, true);
    assert_eq!(shell.open_hands_shown.get(&player), Some(&true));
    let hands = |shell: &WindowShell| {
        re_scene::actor_open_hands_drawable_index(shell.scene_plan.as_ref().unwrap(), render_guid)
            .unwrap()
    };
    let made = hands(shell);
    let upload = shell.scene_upload.as_ref().unwrap();
    assert!(!upload.drawables[made].vertices.is_empty());
    assert!(upload.drawables[made].parent_pose_drawable_index.is_some());
    let hidden = |shell: &WindowShell| {
        let renderer = shell.scene_renderer.as_ref().unwrap();
        renderer.hidden_model_drawable_indices().contains(&made)
    };
    assert!(!hidden(shell));
    open(shell, false);
    assert!(hidden(shell) && shell.open_hands_shown.is_empty());
    open(shell, true);
    assert!(!hidden(shell) && hands(shell) == made);
    open(shell, false);
    Ok(())
}

/// A game is saved under the name typed for it, over another only when that is wanted, and by
/// itself where scenes begin; money is thrown away in a bag.
#[cfg(all(test, target_os = "windows"))]
fn boxes_ask_before_anything_is_lost(shell: &mut WindowShell) -> Result<()> {
    use WindowFrontendMenu::Save;
    let key = |shell: &mut WindowShell, code| shell.press_dialog_key(Some(code), None);
    let purpose = |shell: &WindowShell| shell.dialog.as_ref().map(WindowDialog::purpose);
    let name = |shell: &WindowShell, n| storage::title(&shell.game_data, n);
    let erase = |shell: &mut WindowShell| {
        while !shell.dialog.as_ref().unwrap().line().is_empty() {
            key(shell, KeyCode::Backspace);
        }
    };

    shell.escape_menu = Some(WindowEscapeMenu::default());
    shell.frontend_menu = Some(Save);
    shell.ask_save_name(7);
    assert!(shell.dialog.as_ref().unwrap().line().ends_with(')'));
    erase(shell);
    key(shell, KeyCode::Enter);
    assert_eq!(purpose(shell), Some(DialogPurpose::Notice));
    key(shell, KeyCode::Enter);
    assert!(shell.dialog.is_none() && !shell.slot_in_use(7));

    shell.ask_save_name(7);
    erase(shell);
    shell.press_dialog_key(None, Some("First"));
    key(shell, KeyCode::Enter);
    assert_eq!(name(shell, 7).as_deref(), Some("First"));
    assert!(shell.frontend_menu.is_none() && shell.escape_menu.is_none());
    let said = shell.localized_rollover_string("SPLOADSAVE_GAMESAVED");
    assert_eq!(shell.status_message_lines().last().unwrap().text, said);

    // The used slot asks first; saying no leaves it as it was.
    shell.frontend_menu = Some(Save);
    shell.saves.rows = vec![Slot {
        number: 7,
        label: String::new(),
        occupied: true,
    }];
    shell.saves.selected = 0;
    shell.activate_slot(Save);
    assert_eq!(purpose(shell), Some(DialogPurpose::OverwriteSave(7)));
    key(shell, KeyCode::Escape);
    assert!(shell.dialog.is_none() && shell.frontend_menu == Some(Save));
    shell.activate_slot(Save);
    key(shell, KeyCode::Enter);
    assert_eq!(purpose(shell), Some(DialogPurpose::NameSave(7)));
    shell.press_dialog_key(None, Some("!"));
    key(shell, KeyCode::Enter);
    assert!(name(shell, 7).unwrap().ends_with(")!"));

    // A new game would replace the autosave.
    shell.autosave();
    assert!(!shell.slot_in_use(0));
    shell.autosaves = true;
    let start = Instant::now();
    shell.autosave();
    println!("autosave took {:?}", start.elapsed());
    shell.saves.writing.finish();
    shell.autosaves = false;
    assert!(name(shell, 0).unwrap().ends_with(')'));
    shell.ask_for_new_game();
    assert_eq!(purpose(shell), Some(DialogPurpose::NewGame));
    key(shell, KeyCode::Escape);
    assert!(shell.dialog.is_none() && shell.script_runtime.is_some());
    shell.frontend_menu = None;

    let gold = |shell: &WindowShell| shell.script_runtime.as_ref().unwrap().current_player_gold();
    let bags = |shell: &WindowShell| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let things = runtime.world_state.things.keys();
        things
            .filter(|&&guid| {
                runtime
                    .thing_template_name(guid)
                    .is_some_and(|name| name.eq_ignore_ascii_case("GoldBag"))
            })
            .count()
    };
    shell.run_game_command("cash", &["100".into()])?;
    for (typed, left, dropped) in [("500", 100, 0), ("30", 70, 1)] {
        shell.ask_gold_to_drop();
        shell.press_dialog_key(None, Some(typed));
        key(shell, KeyCode::Enter);
        assert_eq!((gold(shell), bags(shell)), (left, dropped));
    }
    Ok(())
}

/// The panes have their keys, one to a side, and a click beside a pane reaches the world.
#[cfg(all(test, target_os = "windows"))]
fn keys_open_panes_that_leave_the_world_its_clicks(shell: &mut WindowShell) -> Result<()> {
    let press = |shell: &mut WindowShell, code| assert!(shell.press_play_hotkey(code));
    press(shell, KeyCode::KeyI);
    press(shell, KeyCode::KeyC);
    assert!(shell.inventory_open && shell.character_open);
    press(shell, KeyCode::KeyD);
    press(shell, KeyCode::KeyQ);
    assert!(shell.discipline_open && !shell.inventory_open);
    assert!(shell.quest_open && !shell.character_open);
    press(shell, KeyCode::Backspace);
    assert!(!shell.left_pane_open() && !shell.discipline_open);
    press(shell, KeyCode::Pause);
    assert!(shell.pause_requested);
    let said = shell.localized_rollover_string("UI_STSBPAUSE");
    assert_eq!(shell.status_message_lines().last().unwrap().text, said);
    press(shell, KeyCode::Pause);
    press(shell, KeyCode::F11);
    assert!(!shell.status_bar_shown());
    press(shell, KeyCode::F11);

    let (width, height) = shell.surface_size().context("No size")?;
    // The portrait tells whose it is, but not while a scripted scene has put the bar away.
    let party = shell.status_bar_party_guids().len();
    let [x, y, w, h] = shell
        .status_bar_layout()
        .party_hotspot_rect(width, height, party, 0)
        .context("No portrait")?;
    let over = winit::dpi::PhysicalPosition::new((x + w * 0.5) as f64, (y + h * 0.5) as f64);
    shell.on_cursor_moved(over);
    let hinted = |shell: &mut WindowShell| {
        shell.console_overlay_frame(width, height);
        std::thread::sleep(Duration::from_millis(20));
        let frame = shell.console_overlay_frame(width, height);
        frame.rollover.is_some()
    };
    assert!(hinted(shell));
    shell.script_camera_owned = true;
    assert!(!hinted(shell) && !shell.click_status_bar());
    shell.script_camera_owned = false;
    assert!(hinted(shell));
    // Old messages are looked up with the bar beside them.
    for line in 0..20 {
        shell.push_status_message(&format!("line {line}"), STATUS_MESSAGE_COLOR);
    }
    let cursor_to = |shell: &mut WindowShell, x: f32, y: f32| {
        let [x, y, ..] = re_ui::ui_screen_rect(width as f32, height as f32, [x, y, 0.0, 0.0]);
        shell.on_cursor_moved(winit::dpi::PhysicalPosition::new(x as f64, y as f64));
    };
    let [x, y, _, tall] = shell.status_bar_layout().message_scroll_bar;
    assert_eq!(shell.message_log_slider(), [x, y, 8.0, 8.0]);
    cursor_to(shell, x + 4.0, y + 4.0);
    assert!(shell.click_status_bar());
    cursor_to(shell, x + 4.0, y + tall + 50.0);
    shell.message_log_grip = None;
    assert_eq!(shell.message_log.scroll(), 0);
    assert_eq!(shell.message_log_slider()[1], y + tall - 8.0);
    cursor_to(shell, x + 4.0, y + 4.0);
    assert!(shell.click_status_bar());
    assert_eq!(shell.message_log.scroll(), 41);
    cursor_to(shell, 300.0, 110.0);
    shell.on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    assert_eq!(shell.message_log.scroll(), 31);
    // Walks asked for by clicks over the half of the screen starting at canvas `x`.
    let walks = |shell: &mut WindowShell, x: f32| {
        let mut walks = 0;
        for step in 0..60 {
            let canvas = [
                x + 30.0 + 50.0 * (step % 6) as f32,
                140.0 + 30.0 * (step / 6) as f32,
            ];
            let [x, y, _, _] = re_ui::ui_screen_rect(
                width as f32,
                height as f32,
                [canvas[0], canvas[1], 0.0, 0.0],
            );
            let cursor = winit::dpi::PhysicalPosition::new(f64::from(x), f64::from(y));
            shell.desktop_input.pointer.last_cursor = Some(cursor);
            shell.game_control = WindowControlState::default();
            shell.on_left_mouse_pressed();
            walks += usize::from(shell.game_control.move_target.is_some());
        }
        walks
    };
    for (pane, free) in [
        (KeyCode::KeyC, 320.0),
        (KeyCode::KeyQ, 320.0),
        (KeyCode::KeyI, 0.0),
        (KeyCode::KeyD, 0.0),
    ] {
        press(shell, pane);
        shell.sync_camera_view_area();
        // The inventory hands over what is clicked in it.
        if pane != KeyCode::KeyI {
            assert_eq!(walks(shell, 320.0 - free), 0, "{pane:?}");
        }
        assert_ne!(walks(shell, free), 0, "{pane:?}");
        press(shell, KeyCode::Backspace);
    }
    shell.game_control = WindowControlState::default();
    Ok(())
}

/// Quit in the menu Escape opens ends the game and leaves nothing of it behind.
#[cfg(all(test, target_os = "windows"))]
fn quitting_a_game_leads_to_the_main_menu(shell: &mut WindowShell) -> Result<()> {
    shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
        pages: [(Page::Main, UiLayout::default())].into_iter().collect(),
        materials: Default::default(),
    });
    shell.escape_menu = Some(WindowEscapeMenu::default());
    shell.sync_game_pause();
    assert!(re_core::clock::is_paused());
    shell.leave_game();
    assert_eq!(shell.frontend_menu, Some(Page::Main));
    assert!(shell.escape_menu.is_none() && !re_core::clock::is_paused());
    assert!(shell.script_runtime.is_none() && shell.scene_renderer.is_none());
    assert!(shell.player.is_none() && shell.current_request.is_none());
    assert!(shell.game_over.is_none());
    // The next game starts over, and loads while something else is on screen.
    shell.forget_game();
    shell.load_ahead(crate::app::video::new_game_request());
    assert!(shell.loading_ahead.is_some() && shell.script_runtime.is_none());
    shell.try_scene_request(crate::app::video::new_game_request(), None, None)?;
    assert!(shell.loading_ahead.is_none() && shell.scene_renderer.is_some());
    assert!(shell.codex_runtime_template.is_some() && !shell.thing_guid_tables.is_empty());
    let runtime = shell.script_runtime.as_ref().context("No runtime")?;
    assert!(runtime.quest_journal_rows().is_empty());
    assert_eq!(runtime.current_player_guid(), 5);
    Ok(())
}

/// The player walks up to someone, drinks and lets go, or drinks them dry.
#[cfg(all(test, target_os = "windows"))]
fn blood_is_drunk_from_the_neck(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("Inn4StagsDay".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    let mut time = Instant::now();
    let mut pass = |shell: &mut WindowShell, seconds: f32| {
        for _ in 0..(seconds * 20.0) as usize {
            time += Duration::from_millis(50);
            re_core::clock::tick(time);
            shell.advance_feeding(0.05);
            shell.advance_pending_motion_restores();
        }
    };
    let runtime = shell.script_runtime.as_ref().context("No runtime")?;
    let player = runtime.current_player_guid();
    let candidates = runtime.world_state.actors.keys().copied();
    let candidates = candidates
        .filter(|&guid| guid != player)
        .collect::<Vec<_>>();
    let mut victims = candidates.into_iter().filter(|&guid| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let clip = shell.resolve_actor_motion_mode(guid, 120).animation_name;
        clip != "none" && runtime.feed_refusal(player, guid, true) != Some(FeedRefusal::Barred)
    });
    let (first, second) = (victims.next(), victims.next());
    drop(victims);
    let (first, second) = first.zip(second).context("No one to drink from")?;
    let blood = |shell: &WindowShell, guid: i32| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        runtime.actor_current_stat_value(guid, 6)
    };
    let shown = |shell: &WindowShell, guid: i32| {
        let thing = shell.render_motion_thing_guid_for_actor(guid)?;
        let snapshots = shell.scene_renderer.as_ref()?.model_animation_snapshots();
        let mut snapshots = snapshots.into_iter();
        let body = snapshots.find(|snapshot| snapshot.thing_guid == thing)?;
        Some(body.animation.name)
    };
    let runtime = shell.script_runtime.as_mut().unwrap();
    runtime.apply_actor_base_stat_delta(player, 6, -1000.0);
    for (victim, left) in [(first, 60.0), (second, 5.0)] {
        let at = shell
            .player
            .as_ref()
            .context("No player")?
            .controller
            .position;
        let runtime = shell.script_runtime.as_mut().unwrap();
        let change = left - runtime.actor_current_stat_value(victim, 6);
        runtime.apply_actor_base_stat_delta(victim, 6, change);
        let beside = [at[0] + 50.0, at[1], at[2]];
        let updates = runtime.stand_actor_at(victim, beside, glam::Vec2::X);
        // The scene built anew before they are told of puts everyone in place by itself.
        assert!(shell.rebuild_scene_renderer_from_retained_plan());
        shell.apply_script_render_updates(&updates);
        let runtime = shell.script_runtime.as_ref().unwrap();
        for (guid, thing, at) in runtime.actor_model_anchors() {
            let drawn = shell.scene_renderer.as_ref().unwrap();
            if let Some(drawn) = drawn.model_thing_origin(thing) {
                let away = glam::Vec3::from(drawn).distance(at.into());
                assert!(away < 1.0, "{guid} drawn at {drawn:?}, not {at:?}");
            }
        }
        shell.order_feed(player, victim);
        assert_eq!(shell.game_control.pending_feed_target, Some(victim));
    }
    // The second order took the place of the first.
    pass(shell, 0.1);
    assert!(shell.player_feeds());
    shell.panel_skin = load_window_panel_skin(&shell.provider);
    let bar = shell.feed_bar_frame().context("No bar")?;
    assert_eq!(bar.art.len(), 3);
    for (picture, _) in &bar.art {
        assert!(shell.panel_skin.pictures.contains_key(picture), "{picture}");
    }
    for left in [0.1, 0.4, 0.9] {
        let sound = feed_bar_sound(left);
        assert!(
            shell
                .provider
                .open(sound, re_assets::AssetClass::Sound)
                .is_ok()
        );
    }
    let bitten = shown(shell, second).context("No clip")?;
    pass(shell, 0.5);
    // Nothing is drunk yet, and the player cannot let go yet either.
    assert_eq!(blood(shell, second), 5.0);
    assert!(shell.order_ends_player_feeding() && shell.player_feeds());
    pass(shell, 0.7);
    assert_eq!(blood(shell, second), 2.0);
    pass(shell, 1.0);
    let dead = |shell: &WindowShell, guid: i32| {
        let runtime = shell.script_runtime.as_ref().unwrap();
        runtime.world_state.actors[&guid].flags & THING_AF_DEAD != 0
    };
    assert!(!shell.player_feeds() && dead(shell, second));
    assert!(shell.feed_bar_frame().is_none());
    assert_ne!(shown(shell, second).context("No clip")?, bitten);

    pass(shell, 10.0);
    let before = blood(shell, player);
    shell.order_feed(player, first);
    pass(shell, 5.2);
    assert!(shell.player_feeds());
    assert_eq!(blood(shell, first), 45.0);
    assert!(blood(shell, player) > before);
    let drained = shown(shell, first).context("No clip")?;
    assert!(shell.order_ends_player_feeding() && !shell.player_feeds());
    assert!(!dead(shell, first));
    assert_ne!(shown(shell, first).context("No clip")?, drained);
    pass(shell, 10.0);
    assert!(!shell.player_attack_busy());
    Ok(())
}

/// The cross in the convent by day leads to the save screen.
#[cfg(all(test, target_os = "windows"))]
fn a_click_on_the_cross_opens_the_save_screen(shell: &mut WindowShell) -> Result<()> {
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let cross = runtime
        .interactables()
        .find(|interactable| {
            runtime
                .thing_template_name(interactable.thing_handle as i32)
                .is_some_and(|name| name.eq_ignore_ascii_case("savecross"))
        })
        .cloned()
        .context("No cross to click on")?;
    let report = runtime.activate_interactable(&cross);
    assert_eq!(report.callback_name, "clicked");
    shell.frontend_menu_skin = Some(re_ui::FrontendMenuSkinAssets {
        pages: [(Page::Save, UiLayout::default())].into_iter().collect(),
        materials: Default::default(),
    });
    let hit = InteractionHit {
        interactable: cross,
        distance: 0.0,
    };
    shell.apply_interaction_report(hit, report);
    assert_eq!(shell.frontend_menu, Some(Page::Save));
    shell.back_option(Page::Save);
    assert_eq!(shell.frontend_menu, None);
    Ok(())
}

/// A walk on from a blow shows as a walk, and the player stands once the blow is over.
#[cfg(all(test, target_os = "windows"))]
fn a_walk_shows_after_a_blow(shell: &mut WindowShell) -> Result<()> {
    // Everyone minds the player where they have walked to.
    let player = shell.player.as_mut().context("No player")?;
    player.controller.position[0] += 5.0;
    let at = player.controller.position;
    shell.tell_where_the_player_stands();
    let runtime = shell.script_runtime.as_ref().unwrap();
    assert_eq!(
        runtime.thing_position(runtime.current_player_guid()),
        Some(at)
    );
    let player = shell.player.as_ref().context("No player")?;
    let render_guid = player.visual.context("No model")?.thing_guid;
    let runtime = shell.script_runtime.as_ref().context("No runtime")?;
    let player_guid = runtime.current_player_guid();
    let shown = |shell: &WindowShell| {
        let snapshots = shell.scene_renderer.as_ref()?.model_animation_snapshots();
        let mut snapshots = snapshots.into_iter();
        let body = snapshots.find(|snapshot| snapshot.thing_guid == render_guid)?;
        Some(body.animation.name)
    };
    shell.combat.shown_actions.clear();
    shell.update_player_visual_locomotion(false, false, 1.0);
    let stand = shown(shell).context("No stand")?;
    shell.update_player_visual_locomotion(true, false, 1.0);
    let walk = shown(shell).context("No walk")?;
    assert_ne!(walk, stand);
    let blow = shell.resolve_actor_attack_motion_mode(player_guid, MOTION_SWORDSLASH);
    assert!(shell.apply_actor_motion_animation(player_guid, &blow, 1.0));
    assert_ne!(shown(shell).as_ref(), Some(&walk));
    shell.update_player_visual_locomotion(true, false, 1.0);
    assert_eq!(shown(shell).as_ref(), Some(&walk));
    assert!(shell.apply_actor_motion_animation(player_guid, &blow, 1.0));
    assert!(shell.restore_actor_default_animation(player_guid, 1.0));
    assert_eq!(shown(shell).as_ref(), Some(&stand));
    shell.update_player_visual_locomotion(true, false, 1.0);
    assert_eq!(shown(shell).as_ref(), Some(&walk));
    Ok(())
}

/// No frames are drawn here, and it is a frame that frees what the GPU no longer needs.
#[cfg(all(test, target_os = "windows"))]
fn free_replaced_gpu_resources(shell: &WindowShell) -> Result<()> {
    let renderer = shell.renderer.as_ref().context("No renderer")?;
    renderer.queue().submit([]);
    renderer
        .device()
        .poll(wgpu::PollType::wait_indefinitely())?;
    Ok(())
}

/// Opens and breaks the containers of a scene that has every kind, then saves and loads it.
#[cfg(all(test, target_os = "windows"))]
fn containers_give_up_what_they_hold(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("JosefTunnels".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    let mut left = BTreeMap::<String, i32>::new();
    let mut loot = Vec::new();
    let mut opened = BTreeMap::new();
    for (template, count) in [
        ("container_barrel1", 3),
        ("container_barrel2", 1),
        ("barrel1_explode", 1),
        ("container_chest1", 1),
        ("container_chest2", 1),
        ("container_smallchest", 3),
        ("coffincontainer", 2),
    ] {
        let runtime = shell.script_runtime.as_ref().context("No runtime")?;
        let containers: Vec<i32> = runtime
            .world_state
            .things
            .keys()
            .copied()
            .filter(|&guid| {
                runtime
                    .thing_template_name(guid)
                    .is_some_and(|name| name.eq_ignore_ascii_case(template))
            })
            .take(count)
            .collect();
        assert_eq!(containers.len(), count, "{template}");
        for guid in containers {
            free_replaced_gpu_resources(shell)?;
            let runtime = shell.script_runtime.as_mut().unwrap();
            let before: BTreeSet<i32> = runtime.world_state.things.keys().copied().collect();
            let at = runtime.thing_position(guid).context("No place")?;
            match runtime.click_target_for_thing(guid, at) {
                Some(ClickTarget::Attack(target)) => {
                    let (_, effects) = runtime.damage_container(guid, target.health + 1.0);
                    shell.apply_window_script_effects("test", effects);
                }
                Some(ClickTarget::Interactable(hit)) => {
                    let report = runtime.activate_interactable(&hit.interactable);
                    shell.apply_interaction_report(hit, report);
                    assert!(shell.render_thing_shows_action(guid as u32), "{template}");
                }
                other => panic!("{template} {other:?}"),
            }
            let runtime = shell.script_runtime.as_ref().unwrap();
            let thing = runtime.world_state.thing(guid).unwrap();
            assert!(thing.is_opened_container());
            opened.insert(guid, thing.removed);
            for (&made, thing) in &runtime.world_state.things {
                if before.contains(&made) || !thing.in_world {
                    continue;
                }
                let name = runtime.thing_template_name(made).unwrap_or_default();
                let place = runtime.thing_position(made).context("No place for loot")?;
                let away = (place[0] - at[0]).hypot(place[1] - at[1]);
                println!("{template} {guid} left {name} {made} {away:.1} away {place:?}");
                // Long weapons are put down further off than the rest.
                assert!(away < 160.0 && (place[2] - at[2]).abs() < 61.0);
                let falls_apart = name.eq_ignore_ascii_case("_container_barrel1_destroyed");
                *left.entry(name.to_ascii_lowercase()).or_default() += 1;
                if matches!(
                    thing.kind,
                    re_game::RuntimeThingKind::Item
                        | re_game::RuntimeThingKind::Weapon
                        | re_game::RuntimeThingKind::Armor
                ) {
                    loot.push((name, place, thing.item_charges));
                }
                let drawn = shell.scene_plan.as_ref().is_some_and(|plan| {
                    plan.instances
                        .iter()
                        .any(|instance| instance.thing_guid == made as u32)
                });
                assert!(
                    drawn || runtime.thing_game_types.get(&made) == Some(&THING_TYPE_EXPLOSION),
                    "{made} is not drawn"
                );
                if falls_apart {
                    // It falls apart once, from now on.
                    let scene = shell.scene_renderer.as_ref().context("No scene")?;
                    let mut clips = scene.model_animation_snapshots().into_iter();
                    let clip = clips
                        .find(|clip| clip.thing_guid == made as u32)
                        .context("It does not fall apart")?;
                    assert!(!clip.looping);
                    assert_eq!(clip.animation_start_time_ms, scene.animation_time_ms());
                }
            }
        }
    }
    assert_eq!(left["_container_barrel1_destroyed"], 4);
    assert_eq!(left["rat_small_wander"], 1);
    assert_eq!(left["exp_fireball"], 1);
    assert_eq!(shell.combat.active_explosions.len(), 1);
    assert!(!loot.is_empty());

    shell.save_slot(26, None)?;
    shell.saves = Default::default();
    free_replaced_gpu_resources(shell)?;
    shell.load_slot(26)?;
    let runtime = shell.script_runtime.as_ref().unwrap();
    for (guid, removed) in opened {
        let thing = runtime.world_state.thing(guid);
        if removed {
            assert!(thing.is_none_or(|thing| thing.removed), "{guid} is back");
        } else {
            assert!(thing.is_some_and(|thing| thing.is_opened_container()));
            assert!(runtime.click_target_for_thing(guid, [0.0; 3]).is_none());
        }
    }
    for (name, place, charges) in loot {
        assert!(
            runtime.world_state.things.iter().any(|(&guid, thing)| {
                thing.item_charges == charges
                    && runtime.thing_position(guid) == Some(place)
                    && runtime.thing_template_name(guid).as_deref() == Some(&name)
            }),
            "{name} is gone"
        );
    }
    items_keep_what_play_made_of_them(shell)
}

/// A run is heard one foot at a time, and not at all once the runner stops to listen.
#[cfg(all(test, target_os = "windows"))]
fn steps_are_heard_once(shell: &mut WindowShell, player: i32) -> Result<()> {
    let thing = shell.render_actor_thing_guid(player).context("No model")?;
    let steps = |shell: &mut WindowShell| -> Result<Vec<u32>> {
        let from = shell.current_scene_animation_time_ms();
        let renderer = shell.renderer.as_ref().context("No renderer")?;
        let scene = shell.scene_renderer.as_mut().context("No scene")?;
        let passed = (1..40)
            .flat_map(|n| scene.set_animation_time_ms(renderer.queue(), from + n * 50, None));
        Ok(passed
            .filter(|&(guid, tag)| guid == thing && tag <= 3)
            .map(|(_, tag)| tag)
            .collect())
    };
    shell.set_player_visual_motion_mode(MOTION_RUN, 1.0);
    let heard = steps(shell)?;
    assert!(heard.len() > 2 && heard.windows(2).all(|two| two[0] != two[1]));
    let listen = ActorMotionUpdate {
        actor_guid: player,
        motion_mode: 118,
        speed: 1.0,
    };
    shell.apply_actor_motion_updates(&[listen]);
    assert_eq!(steps(shell)?, []);
    shell.set_player_visual_motion_mode(MOTION_STAND, 1.0);
    Ok(())
}

/// Takes a thing the scene came with after the location was saved, then puts it down again.
#[cfg(all(test, target_os = "windows"))]
fn what_is_taken_leaves_the_scene(shell: &mut WindowShell) -> Result<()> {
    let player = shell.player.as_ref().context("No player")?;
    let at = player.controller.position;
    let collision = player.collision.clone();
    let saved = shell.saves.loaded.as_ref().context("No save")?;
    let current = saved.campaign.current;
    let world = re_save::nsw::parse_nsw(&saved.worlds[&current], current)?;
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let item = world
        .objects
        .iter()
        .filter(|o| o.layer != re_save::nsw::SceneLayer::Dynamic && o.item_flags.is_some())
        .map(|o| o.guid as i32)
        .find(|guid| runtime.world_state.thing(*guid).is_some_and(|t| t.in_world))
        .context("The scene has no items")?;
    let leader = runtime.current_player_guid();
    let effects = runtime.pickup_world_item_into_hand(item, leader);
    shell.apply_window_script_effects("test", effects);
    let save = shell.snapshot_slot(None)?;
    let world = re_save::nsw::parse_nsw(&save.worlds[&current], current)?;
    assert!(world.objects.iter().all(|o| o.guid as i32 != item));
    shell.saves.loaded = Some(save);
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let effects = runtime.drop_current_player_held_inventory_item(at, at, &collision);
    shell.apply_window_script_effects("test", effects);
    Ok(())
}

/// Puts down one thing the player carries and fires another, then saves and loads.
#[cfg(all(test, target_os = "windows"))]
fn items_keep_what_play_made_of_them(shell: &mut WindowShell) -> Result<()> {
    what_is_taken_leaves_the_scene(shell)?;
    let carried = |shell: &WindowShell, template: &str| {
        let runtime = shell.script_runtime.as_ref()?;
        let items = runtime.carried_items(runtime.current_player_guid());
        let item = items
            .into_iter()
            .find(|item| item.template_name.eq_ignore_ascii_case(template))?;
        Some(item.guid as i32)
    };
    let sword = carried(shell, "broadsword").context("No sword")?;
    let letter = carried(shell, "cuthbertletter").context("No letter")?;
    let player = shell.player.as_ref().context("No player")?;
    let at = player.controller.position;
    let collision = player.collision.clone();
    let runtime = shell.script_runtime.as_mut().unwrap();
    runtime.weapon_attack_ammo_current.insert((sword, 0), 3);
    let spark = runtime
        .spawn_unowned_nex_thing(runtime.current_player_guid(), "smokepuff", at, [0.0; 3])
        .projectile_guid
        .context("No smoke")?;
    assert!(runtime.begin_current_player_inventory_drag(letter).0);
    let effects = runtime.drop_current_player_held_inventory_item(at, at, &collision);
    shell.apply_window_script_effects("test", effects);
    let runtime = shell.script_runtime.as_mut().unwrap();
    assert!(runtime.world_state.thing(letter).unwrap().in_world);
    runtime.world_state.things.get_mut(&spark).unwrap().flags |= 1;
    let place = runtime.thing_position(letter).context("No place")?;

    shell.save_slot(26, None)?;
    // Saving again finds the letter where it was saved.
    let again = shell.snapshot_slot(None)?;
    shell.saves = Default::default();
    free_replaced_gpu_resources(shell)?;
    shell.load_slot(26)?;
    let save = shell.saves.loaded.as_ref().unwrap();
    for save in [&again, save] {
        let current = save.campaign.current;
        let world = re_save::nsw::parse_nsw(&save.worlds[&current], current)?;
        let lying: Vec<_> = world.objects.iter().map(|o| o.guid as i32).collect();
        assert_eq!(lying.iter().filter(|&&guid| guid == letter).count(), 1);
        assert!(!lying.contains(&spark));
    }
    assert_eq!(carried(shell, "broadsword"), Some(sword));
    assert_eq!(carried(shell, "cuthbertletter"), None);
    let runtime = shell.script_runtime.as_ref().unwrap();
    assert_eq!(
        runtime.weapon_attack_ammo_current.get(&(sword, 0)),
        Some(&3)
    );
    assert!(runtime.world_state.thing(letter).unwrap().in_world);
    assert_eq!(runtime.thing_position(letter), Some(place));
    what_is_in_hand_stays_there(shell, letter)
}

/// Saves and loads with a thing on the cursor, which is there again afterwards.
#[cfg(all(test, target_os = "windows"))]
fn what_is_in_hand_stays_there(shell: &mut WindowShell, letter: i32) -> Result<()> {
    let held = |shell: &WindowShell| {
        let world = &shell.script_runtime.as_ref()?.world_state;
        world
            .actor(shell.script_runtime.as_ref()?.current_player_guid())?
            .held_item_guid
    };
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let player = runtime.current_player_guid();
    let effects = runtime.pickup_world_item_into_hand(letter, player);
    shell.apply_window_script_effects("test", effects);
    assert_eq!(held(shell), Some(letter));
    shell.save_slot(26, None)?;
    assert_eq!(held(shell), Some(letter));
    let save = read_slot(&directory(&shell.game_data, 26))?;
    let leader = &save.campaign.party[save.campaign.active];
    let item = leader.items.iter().find(|item| item.held);
    let item = item.context("The letter is not in hand")?;
    assert_eq!(item.guid as i32, letter);
    assert!(item.state.first_place.is_some());
    shell.saves = Default::default();
    free_replaced_gpu_resources(shell)?;
    shell.load_slot(26)?;
    assert_eq!(held(shell), Some(letter));
    let again = shell.snapshot_slot(None)?;
    let leader = &again.campaign.party[again.campaign.active];
    let again_held = leader.items.iter().find(|item| item.held);
    assert_eq!(again_held.map(|item| item.guid as i32), Some(letter));
    shell.saves.loaded = Some(again);
    who_joins_remembers_their_scene(shell)
}

/// Takes along one who waits in the University by night, away from where they stood.
#[cfg(all(test, target_os = "windows"))]
fn who_joins_remembers_their_scene(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.try_scene_request(
        WindowLoadRequest::ChronicleScene {
            chronicle: "prague.nsc".into(),
            location: "University".into(),
            scene: "UNIV_7_7.nsd".into(),
            entrance: None,
        },
        None,
        None,
    )?;
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let leader = runtime.current_player_guid();
    let is_wilhem = |runtime: &GameRuntime, guid| {
        let name = runtime.thing_template_name(guid);
        name.is_some_and(|name| name.eq_ignore_ascii_case("wilhem"))
    };
    // They are not who the player came as, nor with them yet.
    assert!(!is_wilhem(runtime, leader));
    let mut things = runtime.world_state.things.keys().copied();
    let waiting = things.find(|&guid| is_wilhem(runtime, guid));
    let waiting = waiting.context("Nobody waits")?;
    assert!(!runtime.world_state.party_player_guids.contains(&waiting));
    let join = re_game::RuntimeWorldCommand::PlayerAddToParty {
        player_guid: waiting,
    };
    runtime.world_state.apply_command(&join);
    let mut place = runtime.thing_position(waiting).context("No place")?;
    place[0] += 30.0;
    let mut stands = runtime.render_positions.iter_mut();
    let stands = stands.find(|((_, guid), _)| *guid as i32 == waiting);
    *stands.context("No place")?.1 = place;
    let save = shell.snapshot_slot(None)?;
    let mut party = save.campaign.campaign().party.iter();
    let joined = party.find(|member| member.template.text().eq_ignore_ascii_case("wilhem"));
    let joined = joined.context("They did not join")?;
    assert_eq!(joined.guid as i32, waiting);
    assert_eq!(joined.position(), place);
    assert_eq!(joined.frames.len(), 5);
    let mut place = joined.previous_transform;
    // The game writes the nothings of an unturned axis with either sign.
    place.iter_mut().for_each(|v| *v += 0.0);
    let (c, s) = (0.707107, 0.706836);
    let turned = [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0];
    let off = std::iter::zip(&place, &turned).map(|(a, b)| (a - b).abs());
    assert!(off.fold(0.0, f32::max) < 1e-6, "{place:?}");
    assert_eq!(place[9..], [568.0, 128.0, 96.0]);
    Ok(())
}

/// The game saved as a scene was entered opens that scene as it was opened then: the first
/// morning in the convent begins with the talk by the bed, also when it is loaded.
#[cfg(all(test, target_os = "windows"))]
fn an_autosave_opens_its_scene_again(shell: &mut WindowShell) -> Result<()> {
    let opening = |shell: &WindowShell| -> Result<_> {
        let runtime = shell.script_runtime.as_ref().context("No game")?;
        let events = runtime.initial_events.iter();
        let kinds = events.map(|event| format!("{event:?}"));
        let kinds = kinds.map(|event| event.split([' ', '(']).next().unwrap_or("").to_owned());
        let leader = runtime.current_player_guid();
        Ok((
            kinds.collect::<Vec<_>>(),
            runtime.thing_position(leader),
            shell.script_camera_owned,
        ))
    };
    free_replaced_gpu_resources(shell)?;
    shell.sequence_exit_state = SequenceExitState::default();
    shell.saves.loaded = None;
    shell.autosaves = true;
    let entered = shell.try_scene_request(crate::video::new_game_request(), None, None);
    shell.autosaves = false;
    entered?;
    let first = opening(shell)?;
    assert!(first.2, "no scene by the bed");

    free_replaced_gpu_resources(shell)?;
    shell.load_slot(0)?;
    assert_eq!(opening(shell)?, first);
    Ok(())
}

/// The city shows itself to whoever first walks out into it, and not again: scripts remember
/// across scenes and in saves what has happened. What they start when the city is come back to
/// runs on to its end.
#[cfg(all(test, target_os = "windows"))]
fn scripts_remember_what_has_happened(shell: &mut WindowShell) -> Result<()> {
    const CITY_SHOWN: i32 = 43;
    let enter = |shell: &mut WindowShell, location: &str| {
        free_replaced_gpu_resources(shell)?;
        shell.try_scene_request(
            WindowLoadRequest::Chronicle {
                chronicle: "prague.nsc".into(),
                location: Some(location.into()),
                entrance: None,
            },
            None,
            None,
        )
    };
    shell.sequence_exit_state.chronicle_flags = Default::default();
    enter(shell, "OldTownDay")?;
    assert!(shell.camera_path.is_some());
    enter(shell, "ConventDay")?;
    enter(shell, "OldTownDay")?;
    assert!(shell.camera_path.is_none());
    let saved = shell.snapshot_slot(None)?;
    let remembered = saved.exits()?.chronicle_flags;
    assert!(remembered.get(CITY_SHOWN));

    // The city as it is once all its timers have run out.
    let city = saved.campaign.current;
    enter(shell, "ConventDay")?;
    let kept = shell.saves.loaded.as_mut().context("Nothing kept")?;
    let world = re_save::nsw::parse_nsw(&kept.worlds[&city], city)?;
    let captures = world.captures.clone();
    let writer =
        re_save::nsw::WorldWriter::resume(world, &Default::default(), &re_save::thing::Thing::new)?;
    kept.worlds.insert(city, writer.finish(&[], &captures));
    let flags = &shell.sequence_exit_state.chronicle_flags;
    flags.set(CITY_SHOWN, false);
    enter(shell, "OldTownDay")?;
    assert!(shell.camera_path.is_some());
    let again = shell.snapshot_slot(None)?;
    let world = re_save::nsw::parse_nsw(&again.worlds[&city], city)?;
    let script = world
        .objects
        .iter()
        .filter_map(|object| object.script.as_ref())
        .find(|script| script.class_name == "OTDY_4_1")
        .context("No script of the city")?;
    assert!(world.timers.iter().any(|timer| timer.script == script.guid));

    // A knight by the gate talks, though the script that answers belongs to the scene.
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let talker = runtime.thing_game_types.keys().find_map(|&guid| {
        let name = runtime.thing_template_name(guid)?;
        match runtime.click_target_for_thing(guid, [0.0; 3])? {
            ClickTarget::Interactable(hit) if name.eq_ignore_ascii_case("convknight") => {
                Some(hit.interactable)
            }
            _ => None,
        }
    });
    let report = runtime.activate_interactable(&talker.context("No knight to talk to")?);
    assert!(report.sequence_events.iter().any(|event| matches!(
        event,
        ScriptSequenceEvent::ConversationExecute { conversation_name: Some(name), .. }
            if name == "4_1_Knights"
    )));
    Ok(())
}

/// The talk at the end of the first night gives the first quest. The player is told of it, and
/// it is there to read the morning after and in saves, until it is done.
#[cfg(all(test, target_os = "windows"))]
fn the_map_shows_where_the_party_is(shell: &mut WindowShell, place: &str) -> Result<()> {
    assert!(shell.open_chronicle_map());
    let map = shell.map.take().context("No map")?;
    let current = re_scene::ChronicleMapIndicatorStyle::Current;
    let here = map.plan.markers.iter().filter(|m| m.style == current);
    let here: Vec<_> = here.map(|marker| marker.name.as_str()).collect();
    assert_eq!(here, [place]);
    let saved = shell.snapshot_slot(None)?;
    let place = &saved.campaign.locations[saved.campaign.current];
    let visible = re_scene::CHRONICLE_LOCATION_FLAG_MAP_VISIBLE;
    assert_ne!(place.flags & visible, 0);
    assert_eq!(
        saved.exits()?.location_flags.get(&place.name),
        Some(place.flags)
    );
    Ok(())
}

#[cfg(target_os = "windows")]
fn the_first_quest_is_there_in_the_morning(shell: &mut WindowShell) -> Result<()> {
    let enter = |shell: &mut WindowShell, location: &str| {
        free_replaced_gpu_resources(shell)?;
        shell.try_scene_request(
            WindowLoadRequest::Chronicle {
                chronicle: "prague.nsc".into(),
                location: Some(location.into()),
                entrance: None,
            },
            None,
            None,
        )
    };
    let scenes = &mut shell.sequence_exit_state.changed_scenes;
    scenes.insert("convent".into(), "CNVT_3_3.nsd".into());
    enter(shell, "Convent")?;
    let mut spoken = false;
    let began = Instant::now();
    while !spoken && began.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        re_core::clock::tick(Instant::now());
        let runtime = shell.script_runtime.as_mut().context("No runtime")?;
        let mut events = runtime.advance_timers(None).sequence_events;
        events.extend(runtime.advance_conversations().sequence_events);
        shell.apply_script_sequence_events(&events);
        let runtime = shell.script_runtime.as_mut().context("No runtime")?;
        if let Some(effects) = runtime.abort_live_conversation(true) {
            shell.apply_window_script_effects("conversation_abort", effects);
            spoken = true;
        }
    }
    assert!(spoken);
    the_map_shows_where_the_party_is(shell, "mapConvent")?;
    assert!(shell.quest_flash_started_at.is_some());
    assert!(
        shell
            .console
            .runtime
            .output_since(0)
            .iter()
            .any(|line| line.text == "UI_QUESTCHANGED")
    );

    enter(shell, "ConventDay")?;
    the_map_shows_where_the_party_is(shell, "mapConvent")?;
    let quests = |shell: &WindowShell| -> Vec<(String, bool)> {
        let runtime = shell.script_runtime.as_ref().unwrap();
        let rows = runtime.quest_journal_rows().into_iter();
        rows.map(|row| (row.text_key, row.icon.is_some())).collect()
    };
    let mines = |done| vec![("q_silvermines_s".to_owned(), done)];
    assert_eq!(quests(shell), mines(false));
    let saved = shell.snapshot_slot(None)?;
    let kept = &saved.campaign.campaign().quests;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].name.text(), "p1_silvermines");
    assert_eq!(kept[0].text_key.text(), "q_silvermines_s");
    assert_eq!(kept[0].value, 1200);
    Ok(())
}

/// The smith's goods are shown beside the inventory, and are bought and sold there.
#[cfg(all(test, target_os = "windows"))]
fn the_smith_buys_and_sells(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.status_bar_font = load_window_bitmap_font(&shell.provider, r"ui\defaultFont10.nfd");
    shell.buy_sell_skin = load_window_buy_sell_skin(&shell.provider);
    shell.localized_strings = load_window_nls_catalog(&shell.provider);
    assert!(shell.status_bar_font.is_some() && shell.buy_sell_skin.is_some());
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("SmithyDay".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let smith = runtime
        .world_state
        .things
        .keys()
        .copied()
        .find(|&guid| {
            runtime
                .thing_template_name(guid)
                .is_some_and(|name| name.eq_ignore_ascii_case("praguesmithy"))
        })
        .context("No smith")?;
    let Some(ClickTarget::Interactable(hit)) = runtime.click_target_for_thing(smith, [0.0; 3])
    else {
        panic!("the smith does not talk");
    };
    let report = runtime.activate_interactable(&hit.interactable);
    // The cursor tells that there is someone to talk to, and that something went wrong.
    shell.model_rollover_target = Some(smith);
    assert_eq!(shell.cursor_look(false), CursorLook::Talk);
    assert_eq!(shell.cursor_look(true), CursorLook::Blank);
    shell.model_rollover_target = None;
    assert_eq!(shell.cursor_look(false), CursorLook::Plain);
    shell.refuse_order();
    assert_eq!(shell.cursor_look(true), CursorLook::Refused);
    shell.apply_interaction_report(hit, report);
    let runtime = shell.script_runtime.as_mut().unwrap();
    let effects = runtime
        .abort_live_conversation(true)
        .context("No conversation")?;
    shell.apply_window_script_effects("conversation_abort", effects);

    let shop = shell.buy_sell.as_ref().context("No shop")?;
    assert!(shell.inventory_open && shop.rows.len() > 5);
    assert_eq!(shop.shown, Some(WindowShopItem::Goods(0)));
    let (width, height) = shell.surface_size().context("No size")?;
    let point_at = |shell: &mut WindowShell, canvas: [f32; 2]| {
        let [x, y, _, _] = re_ui::ui_screen_rect(
            width as f32,
            height as f32,
            [canvas[0], canvas[1], 0.0, 0.0],
        );
        shell.desktop_input.pointer.last_cursor = Some(winit::dpi::PhysicalPosition::new(
            f64::from(x),
            f64::from(y),
        ));
    };
    let click = |shell: &mut WindowShell, canvas: [f32; 2]| {
        point_at(shell, canvas);
        assert!(shell.click_buy_sell());
        shell.release_buy_sell(shell.cursor_on_canvas())
    };
    let (first_row, buy, sell, done) = (
        [50.0, 425.0],
        [250.0, 265.0],
        [250.0, 225.0],
        [260.0, 162.0],
    );
    let gold = |shell: &WindowShell| {
        let session = shell.buy_sell.as_ref()?.source_session_index;
        let runtime = shell.script_runtime.as_ref()?;
        Some(runtime.active_buy_sell_view(session)?.gold)
    };
    let carried = |shell: &WindowShell| {
        let items = shell.shown_inventory_items();
        items.iter().map(|item| item.item_guid).collect::<Vec<_>>()
    };

    // The first of the goods the player can pay for.
    let rows = &shell.buy_sell.as_ref().unwrap().rows;
    let row = rows
        .iter()
        .position(|row| row.affordable)
        .context("Broke")?;
    let price = rows[row].price;
    let (had, held) = (gold(shell).unwrap(), carried(shell));
    let lines = shell.buy_sell_overlay_frame().context("No pane")?.lines;
    assert!(lines[0].color == [1.0, 0.0, 0.0, 1.0]);
    let font_height = shell.status_bar_font.as_ref().unwrap().nominal_height as f32;
    let list = shell.buy_sell_skin.as_ref().unwrap().layout.list;
    let label = shell.buy_sell.as_ref().unwrap().rows[row].label.clone();
    let line = lines
        .iter()
        .find(|line| label.starts_with(&line.text))
        .context("Out of sight")?;
    click(shell, [50.0, list[1] + line.baseline + font_height * 0.25]);
    assert_eq!(shell.buy_sell.as_ref().unwrap().selected, Some(row));
    // Buying leaves the list where it was.
    shell.scroll_buy_sell(7);
    let before = shell.buy_sell_overlay_frame().context("No pane")?.lines;
    assert!(before[0].baseline != lines[0].baseline || before[0].text != lines[0].text);
    click(shell, buy);
    assert_eq!(gold(shell), Some(had - price));
    let after = shell.buy_sell_overlay_frame().context("No pane")?.lines;
    assert_eq!(after[0].baseline, before[0].baseline);
    assert_eq!(after[0].text, before[0].text);
    let bought = carried(shell)
        .into_iter()
        .find(|guid| !held.contains(guid))
        .context("Nothing bought")?;

    // Nobody sees it in the world, and it is known for what it is.
    let runtime = shell.script_runtime.as_ref().unwrap();
    assert!(runtime.thing_game_types.contains_key(&bought));
    let flags = runtime.world_state.item_flags.get(&bought);
    assert!(flags.is_some_and(|flags| flags & 2 != 0));
    assert_eq!(runtime.current_player_gold(), had - price);
    let plan = shell.scene_plan.as_ref().context("No scene")?;
    let mut things = plan.instances.iter();
    let drawn = things
        .find(|thing| thing.thing_guid == bought as u32)
        .context("It has no model")?;
    let scene = shell.scene_renderer.as_ref().context("No scene")?;
    let hidden = scene.hidden_model_thing_indices();
    assert!(hidden.contains(&(drawn.thing_index as usize)));

    // It goes back for less.
    let item = shell
        .shown_inventory_items()
        .into_iter()
        .find(|item| item.item_guid == bought)
        .unwrap();
    let [x, y, w, h] = re_ui::inventory_overlay_item_rect(width, height, &item).unwrap();
    let middle = re_ui::ui_canvas_point(width as f32, height as f32, [x + w * 0.5, y + h * 0.5]);
    click(shell, middle);
    let Some(WindowShopItem::Offer {
        item_guid,
        price: offered,
        ..
    }) = shell.buy_sell.as_ref().unwrap().shown.clone()
    else {
        panic!("the smith does not want it");
    };
    assert!(item_guid == bought && offered < price);
    click(shell, sell);
    assert_eq!(gold(shell), Some(had - price + offered));
    assert_eq!(carried(shell), held);

    // A shield shows on the arm that wears it.
    let (gold_before, held) = (gold(shell).unwrap(), carried(shell));
    shell.execute_window_console_line("cash 5000");
    shell.refill_buy_sell_in_place();
    let shop = shell.buy_sell.as_mut().unwrap();
    let row = shop
        .rows
        .iter()
        .position(|row| row.template_name.eq_ignore_ascii_case("buckler"))
        .context("No shield for sale")?;
    shop.selected = Some(row);
    shop.shown = Some(WindowShopItem::Goods(row));
    click(shell, buy);
    let shield = carried(shell)
        .into_iter()
        .find(|guid| !held.contains(guid))
        .context("No shield bought")?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let player = runtime.current_player_guid();
    let effects = runtime.set_item_worn_state(shield, player, true);
    shell.apply_window_script_effects("wear", effects);
    let render_guid = shell.render_actor_thing_guid(player).context("No player")?;
    let plan = shell.scene_plan.as_ref().context("No scene")?;
    let drawable = re_scene::actor_secondary_armor_drawable_index(plan, render_guid);
    anyhow::ensure!(drawable.is_some(), "the shield is not drawn");
    shell.execute_window_console_line(&format!("cash {gold_before}"));

    // The goods too dear are not sold.
    let rows = &shell.buy_sell.as_ref().unwrap().rows;
    if !rows[0].affordable {
        click(shell, first_row);
        click(shell, buy);
        assert_eq!(gold(shell), Some(had - price + offered));
    }
    click(shell, done);
    assert!(shell.buy_sell.is_none() && !shell.inventory_open);
    // The smith has a word to say at parting, one of two.
    let told = shell.console.runtime.output();
    assert!(
        told.iter().any(|line| {
            let said = line.text.starts_with("script_sound_create_at_thing");
            let line = &line.text;
            said && (line.contains("Jiri_0_0_85.wav") || line.contains("Jiri_0_0_86.wav"))
        }),
        "the smith keeps silent"
    );
    Ok(())
}

/// What a discipline gives wears off, and later the better it is known.
#[cfg(all(test, target_os = "windows"))]
fn a_discipline_lasts_as_long_as_its_level_says(shell: &mut WindowShell) -> Result<()> {
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let player = runtime.current_player_guid();
    let mut ends = Vec::new();
    for (name, level) in [("BloodStrength", 0), ("BloodStamina", 2)] {
        let scripts = &mut runtime.sessions[0].session.script_runtime;
        let handle = scripts.register_host_string("test", name);
        // A cast may fail by chance.
        let cast = (0..50).any(|_| {
            let cast = runtime.invoke_discipline_cast(0, player, 0, None, Some(handle), level, 0);
            let done = cast.map(|(invocation, _)| invocation.return_value);
            matches!(done, Ok(Some(re_game::CodexHostValue::Int(1))))
        });
        assert!(cast, "{name} is not cast");
        let effects = runtime.carried_effects(player);
        let given = effects.iter().find(|effect| {
            let wanted = format!("ef_disc_{name}");
            effect.name.eq_ignore_ascii_case(&wanted)
        });
        ends.push(given.context("It gives nothing")?.ends_at);
    }
    assert!(ends[0] > 0, "{ends:?}");
    assert_eq!(ends[1].saturating_sub(ends[0]), 30_000, "{ends:?}");
    Ok(())
}

/// Balms picked up from the ground belong to who took them, and heal one after another.
#[cfg(all(test, target_os = "windows"))]
fn a_balm_found_on_the_way_heals(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("SilverMines".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    shell.inventory_open = false;
    let runtime = shell.script_runtime.as_ref().context("No runtime")?;
    let player = runtime.current_player_guid();
    let balms: Vec<i32> = runtime
        .world_state
        .things
        .keys()
        .copied()
        .filter(|&guid| {
            runtime
                .thing_template_name(guid)
                .is_some_and(|name| name.eq_ignore_ascii_case("potionhealth"))
        })
        .take(2)
        .collect();
    assert_eq!(balms.len(), 2);
    for &balm in &balms {
        shell.pick_up_world_item(balm);
    }
    // The player of this game is a vampire already, whom a balm would not heal.
    let runtime = shell.script_runtime.as_mut().unwrap();
    let switches = runtime.console_switches();
    let mut unchecked = switches.clone();
    unchecked.insert("noitemstatchecks".into());
    runtime.keep_console_switches(unchecked);
    for &balm in &balms {
        let runtime = shell.script_runtime.as_mut().unwrap();
        let effects = runtime.use_item(balm, player);
        shell.apply_window_script_effects("use", effects);
        let runtime = shell.script_runtime.as_ref().unwrap();
        let actor = runtime.world_state.actor(player).unwrap();
        assert!(!actor.inventory.contains(&balm));
    }
    let runtime = shell.script_runtime.as_mut().unwrap();
    runtime.keep_console_switches(switches);
    Ok(())
}

/// What a script makes where the scene placed something can be pointed at and taken.
#[cfg(all(test, target_os = "windows"))]
fn the_barkeep_puts_a_potion_on_the_bar(shell: &mut WindowShell) -> Result<()> {
    free_replaced_gpu_resources(shell)?;
    shell.try_scene_request(
        WindowLoadRequest::Chronicle {
            chronicle: "prague.nsc".into(),
            location: Some("Inn4StagsDay".into()),
            entrance: None,
        },
        None,
        None,
    )?;
    let named = |shell: &WindowShell, name: &str| {
        let runtime = shell.script_runtime.as_ref()?;
        let mut things = runtime.world_state.things.keys().copied();
        things.find(|&guid| {
            runtime
                .thing_template_name(guid)
                .is_some_and(|template| template.eq_ignore_ascii_case(name))
        })
    };
    let barkeep = named(shell, "barkeep_prague").context("No barkeep")?;
    let runtime = shell.script_runtime.as_mut().context("No runtime")?;
    let Some(ClickTarget::Interactable(hit)) = runtime.click_target_for_thing(barkeep, [0.0; 3])
    else {
        panic!("the barkeep does not talk");
    };
    let report = runtime.activate_interactable(&hit.interactable);
    shell.apply_interaction_report(hit, report);
    let runtime = shell.script_runtime.as_mut().unwrap();
    let effects = runtime
        .abort_live_conversation(true)
        .context("No conversation")?;
    shell.apply_window_script_effects("conversation_abort", effects);

    let potion = named(shell, "potionmajorhealth").context("No potion")?;
    let runtime = shell.script_runtime.as_mut().unwrap();
    let place = runtime.thing_position(potion).context("Nowhere")?;
    assert_eq!(place, [152.0, -192.0, 64.0]);
    let camera = re_scene::SceneDebugCamera {
        target: [place[0], place[1], place[2] + 8.0],
        yaw_radians: std::f32::consts::FRAC_PI_2,
        pitch_radians: 0.5,
        distance: 200.0,
        ..re_scene::SceneDebugCamera::from_bounds(None)
    };
    let collision = &shell.player.as_ref().context("No player")?.collision;
    let none = BTreeSet::new();
    let under_cursor = runtime.screen_rollover_world_target(
        &camera,
        collision,
        [400.0, 300.0],
        800,
        600,
        &none,
        &none,
    );
    assert_eq!(under_cursor, Some(potion));
    assert!(matches!(
        runtime.click_target_for_thing(potion, place),
        Some(ClickTarget::Item(_))
    ));
    shell.pick_up_world_item(potion);
    let runtime = shell.script_runtime.as_ref().unwrap();
    let player = runtime
        .world_state
        .actor(runtime.current_player_guid())
        .context("No player")?;
    assert!(player.inventory.contains(&potion));
    Ok(())
}
