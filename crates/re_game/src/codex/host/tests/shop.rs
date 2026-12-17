//! Tests: shop (buy/sell) host methods.

use super::*;

#[test]
pub(crate) fn add_buy_sell_builds_and_updates_place_state() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "Stores/TestShop");
    host.register_string(22, "SHOP_DESC");
    host.register_string(23, "stores/other.nbs");
    host.register_string(24, "stores/missing.nbs");
    host.seed_buy_catalog(
        "stores/testshop.nbs",
        re_formats::parse_buy(b"d BloodPack 3\np 12 0\n"),
    );
    host.seed_buy_catalog(
        "stores/other.nbs",
        re_formats::parse_buy(b"d OtherItem 2\n"),
    );
    let receiver = CodexHostValue::Object(1);
    let call_add = |host: &mut RuntimeCodexHost,
                    filename: u32,
                    description: CodexHostValue,
                    buy_rate: f32,
                    sell_rate: f32,
                    flags: i32,
                    sell_flags: i32| {
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(filename),
                CodexHostValue::Int(400),
                description,
                CodexHostValue::Int(flags),
                CodexHostValue::FloatBits(buy_rate.to_bits()),
                CodexHostValue::FloatBits(sell_rate.to_bits()),
                CodexHostValue::Int(sell_flags),
            ],
        })
    };

    assert_eq!(
        call_add(&mut host, 21, CodexHostValue::Object(22), 1.25, 0.5, 5, 6),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.buy_sell_places.len(), 1);
    let place = &host.buy_sell_places[0];
    assert_eq!(place.filename, "stores\\testshop.nbs");
    assert_eq!(place.keeper_guid, 400);
    assert_eq!(place.description_id, 22);
    assert_eq!(place.flags, 5);
    assert_eq!(f32::from_bits(place.buy_rate_bits), 1.25);
    assert_eq!(f32::from_bits(place.sell_rate_bits), 0.5);
    assert_eq!(place.sell_flags, 6);
    assert_eq!(
        place.items,
        vec![
            RuntimeBuySellStockItem {
                source: BuyItemSource::Definition("bloodpack".to_owned()),
                stock: 3,
                original_stock: 3,
                resolved: true,
                resolved_template_name: Some("bloodpack".to_owned()),
            },
            RuntimeBuySellStockItem {
                source: BuyItemSource::Numeric(12),
                stock: -1,
                original_stock: -1,
                resolved: false,
                resolved_template_name: None,
            },
        ]
    );

    // Same first keeper record + same filename only updates the four mutable
    // place parameters. Description and stock remain unchanged.
    assert_eq!(
        call_add(
            &mut host,
            21,
            CodexHostValue::Object(22),
            2.0,
            0.25,
            9,
            0x44
        ),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.buy_sell_places.len(), 1);
    let place = &host.buy_sell_places[0];
    assert_eq!(place.items[0].stock, 3);
    assert_eq!(place.flags, 9);
    assert_eq!(f32::from_bits(place.buy_rate_bits), 2.0);
    assert_eq!(f32::from_bits(place.sell_rate_bits), 0.25);
    assert_eq!(place.sell_flags, 0x44);

    // First matching keeper with a different filename falls through to a
    // fresh allocation, which is inserted at the head of the place list.
    assert_eq!(
        call_add(&mut host, 23, CodexHostValue::Object(22), 1.0, 1.0, 1, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.buy_sell_places.len(), 2);
    assert_eq!(host.buy_sell_places[0].filename, "stores\\other.nbs");
    assert_eq!(host.buy_sell_places[1].filename, "stores\\testshop.nbs");

    let event_count = host.buy_sell_events.len();
    assert_eq!(
        call_add(&mut host, 24, CodexHostValue::Object(22), 1.0, 1.0, 1, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        call_add(&mut host, 21, CodexHostValue::Null, 1.0, 1.0, 1, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(
        call_add(&mut host, 21, CodexHostValue::Object(22), 0.0, 1.0, 1, 2),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );
    assert_eq!(host.buy_sell_events.len(), event_count);
    assert_eq!(host.buy_sell_places.len(), 2);
}

#[test]
pub(crate) fn execute_buy_sell_uses_local_player_and_begin_end_stubs() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "testshop");
    host.register_string(22, "shop_desc");
    host.register_string(23, "other_shop");
    host.seed_buy_catalog("testshop.nbs", re_formats::parse_buy(b"d item_a 2\n"));
    host.seed_buy_catalog("other_shop.nbs", re_formats::parse_buy(b"d item_b 1\n"));
    host.register_thing_kind(500, RuntimeThingKind::Player);
    let receiver = CodexHostValue::Object(1);

    let add = |host: &mut RuntimeCodexHost, filename: u32, keeper: i32| {
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(filename),
                CodexHostValue::Int(keeper),
                CodexHostValue::Object(22),
                CodexHostValue::Int(1),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::Int(0xff),
            ],
        })
    };
    assert_eq!(
        add(&mut host, 21, 400),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(101),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0x44),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let active_id = host.active_buy_sell_place_id.expect("active place id");
    let active = host.active_buy_sell_place().expect("active place");
    assert_eq!(active.keeper_guid, 400);
    assert_eq!(active.shopper_guid, 500);
    assert_eq!(active.flags, 0x44);
    assert_eq!(active.execute_script_guid, 101);
    assert_eq!(
        host.buy_sell_events.last(),
        Some(&RuntimeBuySellEvent::Execute {
            script_guid: 101,
            thing_guid: 400,
            shopper_guid: 999,
            flags: 0x44,
        })
    );

    // A second Execute is rejected while a place is active.
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(102),
                CodexHostValue::Int(400),
                CodexHostValue::Int(500),
                CodexHostValue::Int(1),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    );

    // Inserting a new head place must not invalidate global active-place
    // identity (the active place is tracked by identity, not by list index).
    assert_eq!(
        add(&mut host, 23, 401),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(host.active_buy_sell_place_id, Some(active_id));
    assert_eq!(
        host.active_buy_sell_place().map(|place| place.keeper_guid),
        Some(400)
    );

    let event_count = host.buy_sell_events.len();
    for method_name in ["BeginBuySell", "EndBuySell"] {
        assert_eq!(
            host.call_native(CodexNativeCall {
                class_name: "Codex",
                method_name,
                descriptor: "(II)Z",
                static_method: false,
                args: &[receiver, CodexHostValue::Int(101), CodexHostValue::Int(4),],
            }),
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
        );
    }
    assert_eq!(host.buy_sell_events.len(), event_count);
    assert_eq!(host.active_buy_sell_place_id, Some(active_id));
}

#[test]
pub(crate) fn refill_all_buy_sells_only_reconstructs_unresolved_rows() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "testshop");
    host.register_string(22, "shop_desc");
    host.seed_buy_catalog(
        "testshop.nbs",
        re_formats::parse_buy(b"d finite 3\nd infinite 0\nd live 5\n"),
    );
    let receiver = CodexHostValue::Object(1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let place = &mut host.buy_sell_places[0];
    place.items[0].stock = 0;
    place.items[0].resolved = false;
    place.items[1].stock = -1;
    place.items[1].resolved = false;
    place.items[2].stock = 2;
    place.items[2].resolved = true;

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "RefillAllBuySells",
            descriptor: "()V",
            static_method: false,
            args: &[receiver],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    let place = &host.buy_sell_places[0];
    assert_eq!(place.items[0].stock, 3);
    assert!(place.items[0].resolved);
    assert_eq!(place.items[1].stock, -1);
    assert!(place.items[1].resolved);
    assert_eq!(place.items[2].stock, 2);
    assert!(place.items[2].resolved);
}

#[test]
pub(crate) fn active_buy_sell_purchase_consumes_finite_stock_and_refill_restores_it() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "testshop");
    host.register_string(22, "shop_desc");
    host.seed_buy_catalog(
        "testshop.nbs",
        re_formats::parse_buy(b"d finiteitem 2\nd infiniteitem 0\n"),
    );
    for name in ["finiteitem", "infiniteitem"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(1),
                item_icon_size_code: Some(0),
                item_category: 9,
                item_value: 10,
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.register_thing_kind(500, RuntimeThingKind::Player);
    host.seed_actor_base_stat_bits(500, 13, 50.0f32.to_bits());
    host.seed_actor_gold(500, 100);
    let receiver = CodexHostValue::Object(1);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(101),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0x04),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    let first = host
        .purchase_active_buy_sell_row(0)
        .expect("first finite purchase");
    assert_eq!(first.remaining_stock, 1);
    assert_eq!(host.active_buy_sell_place().unwrap().items[0].stock, 1);
    assert!(host.active_buy_sell_place().unwrap().items[0].resolved);

    let second = host
        .purchase_active_buy_sell_row(0)
        .expect("second finite purchase");
    assert_eq!(second.remaining_stock, 0);
    assert_eq!(host.active_buy_sell_place().unwrap().items[0].stock, 0);
    assert!(!host.active_buy_sell_place().unwrap().items[0].resolved);
    assert_eq!(host.purchase_active_buy_sell_row(0), None);

    let infinite = host
        .purchase_active_buy_sell_row(1)
        .expect("infinite purchase");
    assert_eq!(infinite.remaining_stock, -1);
    assert_eq!(host.active_buy_sell_place().unwrap().items[1].stock, -1);
    assert!(host.active_buy_sell_place().unwrap().items[1].resolved);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "RefillAllBuySells",
            descriptor: "()V",
            static_method: false,
            args: &[receiver],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    assert_eq!(host.active_buy_sell_place().unwrap().items[0].stock, 2);
    assert!(host.active_buy_sell_place().unwrap().items[0].resolved);
    assert!(host.purchase_active_buy_sell_row(0).is_some());
}

#[test]
pub(crate) fn numeric_buy_sell_row_resolves_through_treasure_class_rng() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "randomshop");
    host.register_string(22, "shop_desc");
    host.seed_treasure_catalog(re_formats::parse_ntt(
        b"CATEG: shopitems treasure_a treasure_b\n\
          CLASS: 12\n\
          CITEM: shopitems 100 - 0 - 0 - 0\n",
    ));
    host.seed_treasure_random_state(1);
    host.seed_buy_catalog("randomshop.nbs", re_formats::parse_buy(b"p 12 1\n"));
    for name in ["treasure_a", "treasure_b"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(1),
                item_icon_size_code: Some(0),
                item_category: 9,
                item_value: 10,
                ..ThingTemplateMetadata::default()
            },
        );
    }
    host.register_thing_kind(500, RuntimeThingKind::Player);
    host.seed_actor_base_stat_bits(500, 13, 50.0f32.to_bits());
    host.seed_actor_gold(500, 100);
    let receiver = CodexHostValue::Object(1);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let row = &host.buy_sell_places[0].items[0];
    assert!(row.resolved);
    assert!(matches!(
        row.resolved_template_name.as_deref(),
        Some("treasure_a" | "treasure_b")
    ));
    let first_resolved_template = row.resolved_template_name.clone();
    let rng_after_add = host.treasure_random_state();
    assert_ne!(rng_after_add, 1);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(101),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0x04),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let purchase = host
        .purchase_active_buy_sell_row(0)
        .expect("numeric treasure purchase");
    assert_eq!(purchase.remaining_stock, 0);
    let exhausted = &host.active_buy_sell_place().unwrap().items[0];
    assert!(!exhausted.resolved);
    assert_eq!(exhausted.resolved_template_name, None);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "RefillAllBuySells",
            descriptor: "()V",
            static_method: false,
            args: &[receiver],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    );
    let refilled = &host.active_buy_sell_place().unwrap().items[0];
    assert_eq!(refilled.stock, 1);
    assert!(refilled.resolved);
    assert!(matches!(
        refilled.resolved_template_name.as_deref(),
        Some("treasure_a" | "treasure_b")
    ));
    assert_ne!(host.treasure_random_state(), rng_after_add);
    assert!(first_resolved_template.is_some());
}

#[test]
pub(crate) fn active_buy_sell_sale_uses_place_shopper_rate_and_sell_mask() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "sellshop");
    host.register_string(22, "shop_desc");
    host.seed_buy_catalog("sellshop.nbs", re_formats::parse_buy(b"d stockitem 1\n"));
    host.register_thing_kind(500, RuntimeThingKind::Player);
    host.seed_actor_base_stat_bits(500, 13, 25.0f32.to_bits());
    host.seed_actor_gold(500, 10);
    let receiver = CodexHostValue::Object(1);

    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.25f32.to_bits()),
                CodexHostValue::Int(0x04),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(101),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0x04),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );

    let seed_sell_item = |host: &mut RuntimeCodexHost, item_guid: i32, sell_mask: u32| {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.seed_item_template_profile(item_guid, 0, Some(0), 9, 0, 0, 1, [0, 0]);
        host.seed_item_value(item_guid, 101);
        host.seed_item_sell_mask(item_guid, sell_mask);
        assert!(host.try_pickup_item_into_grids_once(500, item_guid));
    };

    seed_sell_item(&mut host, 30, 0x04);
    assert_eq!(host.active_buy_sell_query_script(30), Some(Some(101)));
    let sold = host
        .game_sell_active_buy_sell_item(30)
        .expect("active shop sale");
    assert_eq!(
        sold,
        RuntimeSellOutcome {
            item_guid: 30,
            price: 26
        }
    );
    assert_eq!(host.actor_gold(500), 36);

    seed_sell_item(&mut host, 31, 0x02);
    assert_eq!(host.active_buy_sell_query_script(31), None);
    assert_eq!(host.game_sell_active_buy_sell_item(31), None);
    assert_eq!(host.item_inventory_owner_by_guid.get(&31), Some(&500));

    // Without WANTFEEDBACK the sell path bypasses buysellquery even though
    // the execute script pointer remains attached to the place.
    let active_place_id = host.active_buy_sell_place_id.unwrap();
    host.buy_sell_places
        .iter_mut()
        .find(|place| place.place_id == active_place_id)
        .unwrap()
        .flags &= !0x04;
    seed_sell_item(&mut host, 32, 0x04);
    assert_eq!(host.active_buy_sell_query_script(32), Some(None));
    assert!(host.game_sell_active_buy_sell_item(32).is_some());

    host.active_buy_sell_place_id = None;
    assert_eq!(host.active_buy_sell_query_script(31), None);
    assert_eq!(host.game_sell_active_buy_sell_item(31), None);
}

#[test]
pub(crate) fn closing_active_buy_sell_clears_shopper_and_preserves_feedback_script() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.register_string(21, "closeshop");
    host.register_string(22, "shop_desc");
    host.seed_buy_catalog("closeshop.nbs", re_formats::parse_buy(b"d item 1\n"));
    host.register_thing_kind(500, RuntimeThingKind::Player);
    let receiver = CodexHostValue::Object(1);
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "AddBuySell",
            descriptor: "(ILjava/lang/String;ILjava/lang/String;IFFI)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(100),
                CodexHostValue::Object(21),
                CodexHostValue::Int(400),
                CodexHostValue::Object(22),
                CodexHostValue::Int(0),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::FloatBits(1.0f32.to_bits()),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(321),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0x04),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    let place_id = host.active_buy_sell_place_id.expect("active shop");
    let outcome = host.game_close_active_buy_sell(true).expect("shop close");
    assert_eq!(
        outcome,
        RuntimeBuySellCloseOutcome {
            script_guid: 321,
            feedback_requested: true,
            aborted: true,
        }
    );
    assert_eq!(host.active_buy_sell_place_id, None);
    let place = host
        .buy_sell_places
        .iter()
        .find(|place| place.place_id == place_id)
        .unwrap();
    assert_eq!(place.shopper_guid, 0);
    assert_eq!(place.execute_script_guid, 321);

    // The same place can be executed again after close.
    assert_eq!(
        host.call_native(CodexNativeCall {
            class_name: "Codex",
            method_name: "ExecuteBuySell",
            descriptor: "(IIII)Z",
            static_method: false,
            args: &[
                receiver,
                CodexHostValue::Int(654),
                CodexHostValue::Int(400),
                CodexHostValue::Int(999),
                CodexHostValue::Int(0),
            ],
        }),
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    );
    assert_eq!(
        host.game_close_active_buy_sell(false),
        Some(RuntimeBuySellCloseOutcome {
            script_guid: 654,
            feedback_requested: false,
            aborted: false,
        })
    );
}

#[test]
pub(crate) fn advancement_discipline_state_keeps_negative_one_and_replace_removes_unlocks() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_discipline_definitions(re_formats::parse_ndd(
        b"PresenceOne DGRP_Presence icon Script - 0x0 1 0 1 0 0 500 0 0 0 0 0 0 0 0 0 0 - - - - - -\n\
          PresenceTwo DGRP_Presence icon Script - 0x0 1 0 1 0 0 600 0 0 0 0 0 0 0 0 0 0 - - - - - -\n",
    ));

    let first = host
        .seed_actor_discipline_name(7, "PresenceOne", 1, Some(2))
        .expect("first handle");
    let second = host
        .seed_actor_discipline_name(7, "PresenceTwo", -1, None)
        .expect("unlocked handle");
    assert_ne!(first, second);
    assert!(
        host.actor_discipline_levels_named(7)
            .iter()
            .any(|(name, level)| name.eq_ignore_ascii_case("PresenceTwo") && *level == -1)
    );

    let restored = host.replace_actor_discipline_levels_named(7, &[("PresenceOne".to_owned(), 1)]);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].1.to_ascii_lowercase(), "presenceone");
    let restored_handle = restored[0].0;
    assert_eq!(
        host.actor_discipline_slots_by_guid
            .get(&(7, Some(restored_handle))),
        Some(&2)
    );
    assert!(
        !host
            .actor_discipline_levels_named(7)
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("PresenceTwo"))
    );
}

#[test]
pub(crate) fn inventory_grid_placement_matches_icon_mask_order_and_dimensions() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    let seed_profile =
        |host: &mut RuntimeCodexHost, item_guid: i32, category: u32, size_code: u32| {
            host.register_thing_kind(item_guid, RuntimeThingKind::Item);
            let (width, height) = item_icon_grid_dimensions(size_code).expect("size code");
            host.item_inventory_allowed_grid_mask_by_guid.insert(
                item_guid,
                item_icon_allowed_grid_mask(category, width, height),
            );
            host.item_inventory_grid_width_by_guid
                .insert(item_guid, width);
            host.item_inventory_grid_height_by_guid
                .insert(item_guid, height);
        };

    seed_profile(&mut host, 201, 9, 0);
    assert!(host.try_pickup_item_into_grids_once(22, 201));
    assert_eq!(host.item_inventory_slot_by_guid.get(&201), Some(&0x200));
    assert_eq!(host.item_inventory_grid_x_by_guid.get(&201), Some(&0));
    assert_eq!(host.item_inventory_grid_y_by_guid.get(&201), Some(&0));

    seed_profile(&mut host, 202, 9, 0);
    assert!(host.try_pickup_item_into_grids_once(22, 202));
    assert_eq!(host.item_inventory_slot_by_guid.get(&202), Some(&0x200));
    assert_eq!(host.item_inventory_grid_x_by_guid.get(&202), Some(&1));

    seed_profile(&mut host, 203, 2, 0);
    assert!(host.try_pickup_item_into_grids_once(22, 203));
    assert_eq!(host.item_inventory_slot_by_guid.get(&203), Some(&0x400));
    assert_eq!(host.item_inventory_grid_x_by_guid.get(&203), Some(&0));
    assert_eq!(host.item_inventory_grid_y_by_guid.get(&203), Some(&0));

    seed_profile(&mut host, 204, 9, 7);
    assert!(host.try_pickup_item_into_grids_once(22, 204));
    assert_eq!(host.item_inventory_slot_by_guid.get(&204), Some(&0x400));
    assert_eq!(host.item_inventory_grid_width_by_guid.get(&204), Some(&2));
    assert_eq!(host.item_inventory_grid_height_by_guid.get(&204), Some(&1));

    seed_profile(&mut host, 205, 9, 0);
    assert!(host.try_place_inventory_item_in_grid(22, 205, 0x4000));
    assert_eq!(host.item_inventory_slot_by_guid.get(&205), Some(&0x4000));

    seed_profile(&mut host, 206, 2, 0);
    host.register_thing_kind(206, RuntimeThingKind::Weapon);
    host.weapon_active_attack_mode_by_guid.insert(206, 0);
    host.weapon_attack_flags_by_guid.insert(206, [0x20, 0]);
    assert!(host.try_pickup_item_into_grids_once(22, 206));
    assert_eq!(host.item_inventory_slot_by_guid.get(&206), Some(&0x200));
    assert_eq!(host.item_inventory_grid_x_by_guid.get(&206), Some(&2));
}

#[test]
pub(crate) fn purchase_room_check_matches_backpack_rectangle_without_allowed_mask_gate() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);

    // The shop preflight receives icon dimensions, not the item's
    // allowed-grid mask. A 2x1 offer therefore reports room in the 10x4
    // backpack even when its normal placement mask omits 0x400.
    host.register_thing_kind(900, RuntimeThingKind::Item);
    host.item_inventory_allowed_grid_mask_by_guid
        .insert(900, 0x200);
    host.item_inventory_grid_width_by_guid.insert(900, 2);
    host.item_inventory_grid_height_by_guid.insert(900, 1);
    assert!(host.inventory_grid_has_room_for_item_icon(22, 900, 0x400));

    for index in 0..40i32 {
        let item_guid = 1_000 + index;
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.item_inventory_allowed_grid_mask_by_guid
            .insert(item_guid, 0x400);
        host.item_inventory_grid_width_by_guid.insert(item_guid, 1);
        host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
        assert!(host.try_place_inventory_item_in_grid(22, item_guid, 0x400));
    }
    assert!(!host.inventory_grid_has_room_for_item_icon(22, 900, 0x400));
}

#[test]
pub(crate) fn buy_price_matches_x87_rate_and_shopper_truncation_order() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(30, RuntimeThingKind::Item);
    host.seed_item_value(30, 101);
    host.seed_item_flags(30, 0);
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 25.0f32.to_bits());

    // trunc(101 * 1.25) = 126, then
    // trunc(126 * (1.3 - 25 * .006)) = trunc(144.9) = 144.
    assert_eq!(host.item_buy_price(30, 1.25f32.to_bits(), 22), Some(144));

    // item flag 0x08 bypasses the shop buy-rate multiplication but still
    // applies the shopper adjustment.
    host.seed_item_flags(30, 0x08);
    assert_eq!(host.item_buy_price(30, 9.0f32.to_bits(), 22), Some(116));

    host.seed_item_value(30, 0);
    host.seed_item_flags(30, 0);
    host.seed_actor_base_stat_bits(22, 13, 500.0f32.to_bits());
    assert_eq!(host.item_buy_price(30, 0.1f32.to_bits(), 22), Some(1));
}

#[test]
pub(crate) fn item_value_includes_template_effect_costs_for_definition_and_purchased_live_item() {
    fn fixed_name(value: &str) -> [u8; 32] {
        let mut name = [0u8; 32];
        for (dst, src) in name
            .iter_mut()
            .take(31)
            .zip(value.as_bytes().iter().copied())
        {
            *dst = src;
        }
        name
    }

    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.seed_effect_definitions(re_formats::parse_ned(
        b"ef_perm none 0 none 0 0 0 0 0 2.5 0 0 0 0 0 0 0\n\
          ef_duration none 0 none 0 0 0 0 0 0 0.25 0 0 0 0 0 0\n",
    ));
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 50.0f32.to_bits());
    host.seed_actor_gold(22, 500);

    let mut effects = [None; crate::ITEM_EFFECT_SLOT_COUNT];
    effects[0] = Some(crate::ThingItemEffectMetadata {
        name: fixed_name("ef_perm"),
        level: -1,
        value_bits: 2.0f32.to_bits(),
        duration_ms: 0,
    });
    effects[1] = Some(crate::ThingItemEffectMetadata {
        name: fixed_name("ef_duration"),
        level: 0,
        value_bits: 1.5f32.to_bits(),
        duration_ms: 4,
    });
    host.seed_thing_template_defaults(
        "valueditem",
        ThingTemplateMetadata {
            thing_type: Some(1),
            item_icon_size_code: Some(0),
            item_category: 9,
            item_charges: 3,
            item_value: 100,
            item_effects: effects,
            item_effect_count: 2,
            ..ThingTemplateMetadata::default()
        },
    );

    // Definition GetValue: 100 + trunc(2.5*2) +
    // trunc(.25*1.5*4*3) = 109. Stat 13=50 makes both shop factors 1.0.
    assert_eq!(
        host.template_buy_price("valueditem", 1.0f32.to_bits(), 22),
        Some(109)
    );

    let purchase = host
        .purchase_item_from_template(22, "valueditem", 1.0f32.to_bits(), 1)
        .expect("purchase");
    assert_eq!(purchase.price, 109);
    assert_eq!(host.live_item_value(purchase.item_guid), Some(109));
    assert_eq!(
        host.item_sell_price(purchase.item_guid, 1.0f32.to_bits(), 22),
        Some(109)
    );

    // A live item without purchase flag 0x2 returns only the base value.
    host.seed_item_flags(purchase.item_guid, 0);
    assert_eq!(host.live_item_value(purchase.item_guid), Some(100));
}

#[test]
pub(crate) fn sell_price_matches_rate_quarter_and_shopper_truncation_order() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(30, RuntimeThingKind::Item);
    host.seed_item_value(30, 101);
    host.seed_item_flags(30, 0);
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 25.0f32.to_bits());

    // trunc(101 * 1.25) = 126, non-purchased items are quartered
    // with a right shift to 31, then trunc(31 * (0.7 + 25 * .006)) = 26.
    assert_eq!(host.item_sell_price(30, 1.25f32.to_bits(), 22), Some(26));

    // Purchase sets item flag 0x2; that bypasses the quarter-value rule.
    host.seed_item_flags(30, 0x2);
    assert_eq!(host.item_sell_price(30, 1.25f32.to_bits(), 22), Some(107));

    host.seed_item_value(30, 0);
    host.seed_actor_base_stat_bits(22, 13, 0.0f32.to_bits());
    assert_eq!(host.item_sell_price(30, 0.1f32.to_bits(), 22), Some(1));
}

#[test]
pub(crate) fn sell_inventory_item_matches_owner_flags_mask_and_removal_order() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 25.0f32.to_bits());
    host.seed_actor_gold(22, 10);

    let seed_item = |host: &mut RuntimeCodexHost, item_guid: i32, flags: i32, sell_mask: u32| {
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.seed_item_template_profile(item_guid, 0, Some(0), 9, 0, flags as u32, 1, [0, 0]);
        host.seed_item_value(item_guid, 101);
        host.seed_item_sell_mask(item_guid, sell_mask);
        assert!(host.try_pickup_item_into_grids_once(22, item_guid));
    };

    seed_item(&mut host, 30, 0, 0x04);
    let outcome = host
        .sell_inventory_item(22, 30, 1.25f32.to_bits(), 0x04)
        .expect("sale");
    assert_eq!(
        outcome,
        RuntimeSellOutcome {
            item_guid: 30,
            price: 26
        }
    );
    assert_eq!(host.actor_gold(22), 36);
    assert_eq!(host.item_inventory_owner_by_guid.get(&30), None);
    assert!(host.removed_thing_guids.contains(&30));
    assert!(host.world_commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorRemoveFromInventory {
            actor_guid: 22,
            item_guid: 30
        }
    )));
    assert!(host.world_commands.iter().any(|command| matches!(
        command,
        RuntimeWorldCommand::ActorAddGold {
            actor_guid: 22,
            delta: 26
        }
    )));

    seed_item(&mut host, 31, 0x10, 0x04);
    let gold_before = host.actor_gold(22);
    assert_eq!(
        host.sell_inventory_item(22, 31, 1.0f32.to_bits(), 0x04),
        None
    );
    assert_eq!(host.actor_gold(22), gold_before);
    assert_eq!(host.item_inventory_owner_by_guid.get(&31), Some(&22));

    seed_item(&mut host, 32, 0, 0x02);
    assert_eq!(
        host.sell_inventory_item(22, 32, 1.0f32.to_bits(), 0x04),
        None
    );
    assert_eq!(host.item_inventory_owner_by_guid.get(&32), Some(&22));

    host.register_thing_kind(23, RuntimeThingKind::Actor);
    assert_eq!(host.sell_inventory_item(23, 32, 1.0f32.to_bits(), 0), None);
    assert_eq!(host.item_inventory_owner_by_guid.get(&32), Some(&22));
}

#[test]
pub(crate) fn purchase_item_from_template_mutates_only_after_real_backpack_placement() {
    let seed_offer = |host: &mut RuntimeCodexHost, name: &str, category: u32| {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(1),
                item_icon_size_code: Some(0),
                item_category: category,
                item_value: 100,
                ..ThingTemplateMetadata::default()
            },
        );
    };

    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 50.0f32.to_bits());
    host.seed_actor_gold(22, 500);
    seed_offer(&mut host, "shopitem", 9);

    let outcome = host
        .purchase_item_from_template(22, "ShopItem", 1.0f32.to_bits(), 3)
        .expect("purchase");
    assert_eq!(outcome.price, 100);
    assert_eq!(outcome.remaining_stock, 2);
    assert_eq!(host.actor_gold(22), 400);
    assert_eq!(
        host.item_inventory_slot_by_guid.get(&outcome.item_guid),
        Some(&0x400)
    );
    assert_eq!(
        host.item_inventory_owner_by_guid.get(&outcome.item_guid),
        Some(&22)
    );
    assert_eq!(
        host.item_flags_by_guid
            .get(&outcome.item_guid)
            .copied()
            .unwrap_or(0)
            & 0x2,
        0x2
    );

    let infinite = host
        .purchase_item_from_template(22, "shopitem", 1.0f32.to_bits(), -1)
        .expect("infinite stock purchase");
    assert_eq!(infinite.remaining_stock, -1);
    assert_eq!(host.actor_gold(22), 300);

    let commands_before = host.world_commands.len();
    host.seed_actor_gold(22, 99);
    assert_eq!(
        host.purchase_item_from_template_detailed(22, "shopitem", 1.0f32.to_bits(), 1,),
        Err(RuntimePurchaseFailure::InsufficientGold)
    );
    assert_eq!(
        host.purchase_item_from_template(22, "shopitem", 1.0f32.to_bits(), 1),
        None
    );
    assert_eq!(host.actor_gold(22), 99);
    assert_eq!(host.world_commands.len(), commands_before);

    // The UI preflight accepts the icon rectangle, but an unknown item
    // category yields no allowed-grid bits, so the real 0x400 placement
    // rejects the freshly instantiated item. That clone is destroyed without
    // charging cash or consuming stock.
    seed_offer(&mut host, "rejecteditem", 99);
    host.seed_actor_gold(22, 500);
    let commands_before = host.world_commands.len();
    assert_eq!(
        host.purchase_item_from_template_detailed(22, "rejecteditem", 1.0f32.to_bits(), 7,),
        Err(RuntimePurchaseFailure::InventoryFull)
    );
    // The detailed call above consumed and destroyed one rejected clone.
    let next_guid_before = host.next_spawned_thing_guid;
    assert_eq!(
        host.purchase_item_from_template(22, "rejecteditem", 1.0f32.to_bits(), 7),
        None
    );
    assert_eq!(host.actor_gold(22), 500);
    assert_eq!(host.next_spawned_thing_guid, next_guid_before + 1);
    assert!(
        host.world_commands[commands_before..]
            .iter()
            .any(|command| matches!(command, RuntimeWorldCommand::ThingRemove { .. }))
    );
    assert!(
        host.world_commands[commands_before..]
            .iter()
            .all(|command| !matches!(command, RuntimeWorldCommand::ActorAddGold { .. }))
    );
}

#[test]
pub(crate) fn purchase_item_from_template_rejects_full_backpack_before_spawning() {
    let mut host = RuntimeCodexHost::new(world_state_test_catalog());
    host.register_thing_kind(22, RuntimeThingKind::Actor);
    host.seed_actor_base_stat_bits(22, 13, 50.0f32.to_bits());
    host.seed_actor_gold(22, 500);
    host.seed_thing_template_defaults(
        "shopitem",
        ThingTemplateMetadata {
            thing_type: Some(1),
            item_icon_size_code: Some(0),
            item_category: 9,
            item_value: 100,
            ..ThingTemplateMetadata::default()
        },
    );

    for index in 0..40i32 {
        let item_guid = 50_000 + index;
        host.register_thing_kind(item_guid, RuntimeThingKind::Item);
        host.item_inventory_allowed_grid_mask_by_guid
            .insert(item_guid, 0x400);
        host.item_inventory_grid_width_by_guid.insert(item_guid, 1);
        host.item_inventory_grid_height_by_guid.insert(item_guid, 1);
        assert!(host.try_place_inventory_item_in_grid(22, item_guid, 0x400));
    }

    let next_guid_before = host.next_spawned_thing_guid;
    let commands_before = host.world_commands.len();
    assert_eq!(
        host.purchase_item_from_template_detailed(22, "shopitem", 1.0f32.to_bits(), 1,),
        Err(RuntimePurchaseFailure::InventoryFull)
    );
    assert_eq!(
        host.purchase_item_from_template(22, "shopitem", 1.0f32.to_bits(), 1),
        None
    );
    assert_eq!(host.next_spawned_thing_guid, next_guid_before);
    assert_eq!(host.actor_gold(22), 500);
    assert_eq!(host.world_commands.len(), commands_before);
}

#[test]
pub(crate) fn inventory_placement_snapshot_preserves_grid_occupancy_across_host_mirrors() {
    let mut source = RuntimeCodexHost::new(world_state_test_catalog());
    source.register_thing_kind(22, RuntimeThingKind::Actor);
    source.register_thing_kind(30, RuntimeThingKind::Item);
    source.seed_item_template_profile(30, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    assert!(source.try_pickup_item_into_grids_once(22, 30));
    let placement = source
        .item_inventory_placement(30)
        .expect("source placement");
    assert_eq!(placement.slot_code, 0x200);
    assert_eq!(placement.grid_x, Some(0));
    assert_eq!(placement.grid_y, Some(0));

    let mut mirror = RuntimeCodexHost::new(world_state_test_catalog());
    mirror.register_thing_kind(22, RuntimeThingKind::Actor);
    mirror.register_thing_kind(30, RuntimeThingKind::Item);
    mirror.seed_item_template_profile(30, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    mirror.seed_actor_held_item(22, 30);
    assert_eq!(mirror.actor_held_item(22), 30);
    mirror.seed_actor_inventory_item_placement(22, 30, placement);
    assert_eq!(mirror.actor_held_item(22), 0);
    assert_eq!(mirror.item_inventory_placement(30), Some(placement));

    mirror.register_thing_kind(31, RuntimeThingKind::Item);
    mirror.seed_item_template_profile(31, 0, Some(0), 9, 0, 0, 0, [0, 0]);
    assert!(mirror.try_pickup_item_into_grids_once(22, 31));
    assert_eq!(mirror.item_inventory_grid_x_by_guid.get(&31), Some(&1));
    assert_eq!(mirror.item_inventory_grid_y_by_guid.get(&31), Some(&0));
}

#[test]
fn actor_drop_prefers_fixed_item_and_only_rolls_for_classes() {
    let mut host = RuntimeCodexHost::new(story_command_test_catalog());
    host.seed_treasure_catalog(re_formats::parse_ntt(
        b"ALTER: amount P - 0 0 0 0 11 50\nCATEG: coins goldbag\nCLASS: 12\nCITEM: coins 100 amount 0 - 0 - 0\n",
    ));
    host.seed_treasure_random_state(1);
    let mut actor = ThingTemplateMetadata {
        treasure_class: 12,
        ..Default::default()
    };
    host.seed_thing_template_defaults("guard", actor);
    actor.drop_template[..6].copy_from_slice(b"Dagger");
    host.seed_thing_template_defaults("boss", actor);
    for name in ["dagger", "goldbag"] {
        host.seed_thing_template_defaults(
            name,
            ThingTemplateMetadata {
                thing_type: Some(1),
                item_flags: 0x80,
                item_charges: 3,
                ..Default::default()
            },
        );
    }
    assert_eq!(host.roll_actor_drop("BOSS").unwrap().0, "Dagger");
    assert_eq!(host.treasure_random_state(), 1);
    assert_eq!(host.roll_actor_drop("guard").unwrap().0, "goldbag");
    assert_ne!(host.treasure_random_state(), 1);
    assert!((11..=50).contains(&host.roll_actor_drop("guard").unwrap().1.item_charges));
    assert_eq!(host.roll_actor_drop("boss").unwrap().1.item_charges, 3);
}
