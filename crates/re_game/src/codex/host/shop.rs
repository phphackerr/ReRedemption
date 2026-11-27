//! Shop (buy/sell) host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn resolve_buy_sell_stock_source(
        &mut self,
        source: &BuyItemSource,
    ) -> Option<String> {
        match source {
            BuyItemSource::Definition(template_name) => Some(template_name.clone()),
            BuyItemSource::Numeric(class_id) => self
                .treasure_catalog
                .resolve_template(*class_id, &mut self.treasure_random_state)
                .map(str::to_owned),
        }
    }

    pub(crate) fn active_buy_sell_place(&self) -> Option<&RuntimeBuySellPlace> {
        let place_id = self.active_buy_sell_place_id?;
        self.buy_sell_places
            .iter()
            .find(|place| place.place_id == place_id)
    }

    #[cfg(test)]
    pub(crate) fn purchase_active_buy_sell_row(
        &mut self,
        row_index: usize,
    ) -> Option<RuntimePurchaseOutcome> {
        self.purchase_active_buy_sell_row_detailed(row_index).ok()
    }

    pub(crate) fn purchase_active_buy_sell_row_detailed(
        &mut self,
        row_index: usize,
    ) -> Result<RuntimePurchaseOutcome, RuntimePurchaseFailure> {
        let place_id = self
            .active_buy_sell_place_id
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        let (shopper_guid, buy_rate_bits, stock_count, template_name) = {
            let place = self
                .buy_sell_places
                .iter()
                .find(|place| place.place_id == place_id)
                .ok_or(RuntimePurchaseFailure::Invalid)?;
            let item = place
                .items
                .get(row_index)
                .ok_or(RuntimePurchaseFailure::Invalid)?;
            if place.shopper_guid == 0 || !item.resolved || item.stock == 0 {
                return Err(RuntimePurchaseFailure::Invalid);
            }
            let template_name = item
                .resolved_template_name
                .as_ref()
                .ok_or(RuntimePurchaseFailure::Invalid)?;
            (
                place.shopper_guid,
                place.buy_rate_bits,
                item.stock,
                template_name.clone(),
            )
        };

        // Cash/stock are mutated only after the spawned item survives the real
        // inventory placement. Reuse that exact primitive, then commit the stock
        // node mutation to the still-active place.
        let outcome = self.purchase_item_from_template_detailed(
            shopper_guid,
            &template_name,
            buy_rate_bits,
            stock_count,
        )?;
        let place = self
            .buy_sell_places
            .iter_mut()
            .find(|place| place.place_id == place_id)
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        let item = place
            .items
            .get_mut(row_index)
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        item.stock = outcome.remaining_stock;
        if outcome.remaining_stock == 0 {
            // The item is destroyed when finite stock reaches zero. The row remains
            // in the place and RefillAllBuySells can later rebuild its definition and
            // initial stock.
            item.resolved = false;
            item.resolved_template_name = None;
        }
        Ok(outcome)
    }

    pub(crate) fn game_sell_active_buy_sell_item(
        &mut self,
        item_guid: i32,
    ) -> Option<RuntimeSellOutcome> {
        let place_id = self.active_buy_sell_place_id?;
        let (shopper_guid, sell_rate_bits, sell_flags) = {
            let place = self
                .buy_sell_places
                .iter()
                .find(|place| place.place_id == place_id)?;
            if place.shopper_guid == 0 {
                return None;
            }
            (place.shopper_guid, place.sell_rate_bits, place.sell_flags)
        };
        self.sell_inventory_item(shopper_guid, item_guid, sell_rate_bits, sell_flags as u32)
    }

    pub(crate) fn active_buy_sell_query_script(&self, item_guid: i32) -> Option<Option<i32>> {
        let place_id = self.active_buy_sell_place_id?;
        let place = self
            .buy_sell_places
            .iter()
            .find(|place| place.place_id == place_id)?;
        if place.shopper_guid == 0
            || !self.can_sell_inventory_item(place.shopper_guid, item_guid, place.sell_flags as u32)
        {
            return None;
        }
        Some(
            ((place.flags & 0x04) != 0 && place.execute_script_guid != 0)
                .then_some(place.execute_script_guid),
        )
    }

    pub(crate) fn game_close_active_buy_sell(
        &mut self,
        aborted: bool,
    ) -> Option<RuntimeBuySellCloseOutcome> {
        let place_id = self.active_buy_sell_place_id?;
        let place = self
            .buy_sell_places
            .iter_mut()
            .find(|place| place.place_id == place_id)?;
        let outcome = RuntimeBuySellCloseOutcome {
            script_guid: place.execute_script_guid,
            feedback_requested: place.execute_script_guid != 0 && (place.flags & 0x04) != 0,
            aborted,
        };
        // Closing clears the place's shopper and the global active-place pointer.
        // It deliberately leaves the place's script pointer intact.
        place.shopper_guid = 0;
        self.active_buy_sell_place_id = None;
        Some(outcome)
    }

    pub fn buy_sell_events(&self) -> &[RuntimeBuySellEvent] {
        &self.buy_sell_events
    }

    pub(crate) fn item_inventory_placement(
        &self,
        item_guid: i32,
    ) -> Option<RuntimeInventoryPlacement> {
        let slot_code = self.item_inventory_slot_by_guid.get(&item_guid).copied()?;
        Some(RuntimeInventoryPlacement {
            slot_code,
            grid_x: self.item_inventory_grid_x_by_guid.get(&item_guid).copied(),
            grid_y: self.item_inventory_grid_y_by_guid.get(&item_guid).copied(),
        })
    }

    pub(crate) fn place_held_inventory_item_to_grid_cell(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
        grid_x: u32,
        grid_y: u32,
    ) -> bool {
        if self.actor_held_item(actor_guid) != item_guid || item_guid == 0 {
            return false;
        }
        let dimensions = inventory_grid_dimensions(grid_mask).or_else(|| match grid_mask {
            0x001 => Some((2, 2)),
            0x002 => Some((1, 1)),
            0x004 => Some((2, 3)),
            0x008 | 0x010 => Some((2, 3)),
            0x020 | 0x040 => Some((1, 2)),
            0x080 | 0x100 => Some((1, 1)),
            _ => None,
        });
        let Some((grid_columns, grid_rows)) = dimensions else {
            return false;
        };
        let allowed_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if allowed_mask & grid_mask == 0 {
            return false;
        }
        let Some(item_width) = self
            .item_inventory_grid_width_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        let Some(item_height) = self
            .item_inventory_grid_height_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        if item_width == 0
            || item_height == 0
            || grid_x.saturating_add(item_width) > grid_columns
            || grid_y.saturating_add(item_height) > grid_rows
            || self
                .inventory_item_overlap_at_grid_cell(
                    actor_guid, item_guid, grid_mask, grid_x, grid_y,
                )
                .is_some()
        {
            return false;
        }

        self.link_actor_inventory_item(actor_guid, item_guid);
        self.item_inventory_slot_by_guid
            .insert(item_guid, grid_mask);
        self.item_inventory_grid_x_by_guid.insert(item_guid, grid_x);
        self.item_inventory_grid_y_by_guid.insert(item_guid, grid_y);
        true
    }

    pub(crate) fn seed_actor_inventory_item_placement(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        placement: RuntimeInventoryPlacement,
    ) {
        if actor_guid == 0 || item_guid == 0 {
            return;
        }
        self.link_actor_inventory_item(actor_guid, item_guid);
        self.item_inventory_slot_by_guid
            .insert(item_guid, placement.slot_code);
        match placement.grid_x {
            Some(grid_x) => {
                self.item_inventory_grid_x_by_guid.insert(item_guid, grid_x);
            }
            None => {
                self.item_inventory_grid_x_by_guid.remove(&item_guid);
            }
        }
        match placement.grid_y {
            Some(grid_y) => {
                self.item_inventory_grid_y_by_guid.insert(item_guid, grid_y);
            }
            None => {
                self.item_inventory_grid_y_by_guid.remove(&item_guid);
            }
        }
    }

    pub(crate) fn seed_item_sell_mask(&mut self, item_guid: i32, sell_mask: u32) {
        if item_guid == 0 {
            return;
        }
        self.item_sell_mask_by_guid.insert(item_guid, sell_mask);
    }

    pub fn item_sell_mask(&self, item_guid: i32) -> Option<u32> {
        self.item_sell_mask_by_guid.get(&item_guid).copied()
    }

    /// Sell price: the sell rate is rounded toward zero before the
    /// quarter-value rule, then shopper stat 13 is applied with a second
    /// truncation.
    pub(crate) fn item_sell_price(
        &self,
        item_guid: i32,
        sell_rate_bits: u32,
        shopper_guid: i32,
    ) -> Option<i32> {
        if item_guid == 0 {
            return None;
        }
        let sell_rate = f32::from_bits(sell_rate_bits) as f64;
        if !sell_rate.is_finite() {
            return None;
        }
        let mut value = ((self.live_item_value(item_guid)? as f64) * sell_rate).trunc() as i32;
        let item_flags = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if item_flags & 0x2 == 0 {
            value = ((value as u32) >> 2) as i32;
        }
        if shopper_guid != 0 {
            let shopper_stat = f32::from_bits(self.actor_stat_bits(shopper_guid, 13)) as f64;
            if !shopper_stat.is_finite() {
                return None;
            }
            let shopper_factor = 0.7 + shopper_stat * 0.006;
            value = ((value as f64) * shopper_factor).trunc() as i32;
        }
        Some(if (value as u32) >= 1 { value } else { 1 })
    }

    #[cfg(test)]
    pub(crate) fn purchase_item_from_template(
        &mut self,
        actor_guid: i32,
        template_name: &str,
        buy_rate_bits: u32,
        stock_count: i32,
    ) -> Option<RuntimePurchaseOutcome> {
        self.purchase_item_from_template_detailed(
            actor_guid,
            template_name,
            buy_rate_bits,
            stock_count,
        )
        .ok()
    }

    pub(crate) fn purchase_item_from_template_detailed(
        &mut self,
        actor_guid: i32,
        template_name: &str,
        buy_rate_bits: u32,
        stock_count: i32,
    ) -> Result<RuntimePurchaseOutcome, RuntimePurchaseFailure> {
        let template_name = template_name.trim();
        if actor_guid == 0 || template_name.is_empty() || stock_count == 0 || stock_count < -1 {
            return Err(RuntimePurchaseFailure::Invalid);
        }
        let metadata = self
            .thing_template_defaults
            .get(&template_name.to_ascii_lowercase())
            .copied()
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        if !matches!(metadata.thing_type, Some(1 | 5 | 6)) {
            return Err(RuntimePurchaseFailure::Invalid);
        }
        let price = self
            .buy_price_from_parts(
                self.template_item_value(metadata),
                metadata.item_flags as i32,
                buy_rate_bits,
                actor_guid,
            )
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        let gold = self.actor_gold(actor_guid);
        // Price and cash are compared as unsigned integers.
        if (price as u32) > (gold as u32) {
            return Err(RuntimePurchaseFailure::InsufficientGold);
        }

        let (item_width, item_height) = metadata
            .item_icon_size_code
            .and_then(item_icon_grid_dimensions)
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        // This read-only 10x4 backpack preflight runs before the definition is
        // instantiated. It deliberately ignores allowed-grid policy; the actual
        // placement below enforces that.
        if !self.inventory_grid_has_room_for_dimensions(actor_guid, item_width, item_height, 0x400)
        {
            return Err(RuntimePurchaseFailure::InventoryFull);
        }

        let item_guid = self
            .spawn_unowned_thing_from_template(template_name)
            .ok_or(RuntimePurchaseFailure::Invalid)?;
        let old_item_flags = self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        let new_item_flags = old_item_flags | 0x2;
        if new_item_flags != old_item_flags {
            self.seed_item_flags(item_guid, new_item_flags);
            self.world_commands.push(RuntimeWorldCommand::ItemSetFlags {
                item_guid,
                old_flags: old_item_flags,
                new_flags: new_item_flags,
                changed_flags: 0x2,
            });
        }

        if !self.try_place_inventory_item_in_grid(actor_guid, item_guid, 0x400) {
            // The just-created clone is destroyed if the real placement rejects it
            // after the UI preflight. Cash and stock are untouched.
            self.remove_picked_up_item(item_guid);
            return Err(RuntimePurchaseFailure::InventoryFull);
        }
        self.world_commands
            .push(RuntimeWorldCommand::ActorAddToInventory {
                actor_guid,
                item_guid,
            });

        let remaining_stock = if stock_count == -1 {
            -1
        } else {
            stock_count - 1
        };
        let delta = price.wrapping_neg();
        self.actor_gold_by_guid
            .insert(actor_guid, gold.wrapping_add(delta));
        self.world_commands
            .push(RuntimeWorldCommand::ActorAddGold { actor_guid, delta });

        Ok(RuntimePurchaseOutcome {
            item_guid,
            price,
            remaining_stock,
        })
    }

    pub(crate) fn sell_inventory_item(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        sell_rate_bits: u32,
        sell_flags: u32,
    ) -> Option<RuntimeSellOutcome> {
        if !self.can_sell_inventory_item(actor_guid, item_guid, sell_flags) {
            return None;
        }

        // This is computed after the placement succeeds. We resolve it before
        // mutation so invalid host-side float state cannot strand an item outside
        // inventory; finite game data has identical arithmetic and observable
        // results.
        let price = self.item_sell_price(item_guid, sell_rate_bits, actor_guid)?;
        let removed_owner =
            match self.item_remove_from_inventory(&[CodexHostValue::Object(item_guid as u32)]) {
                CodexNativeOutcome::Returned(CodexHostValue::Int(owner_guid)) => owner_guid,
                _ => 0,
            };
        if removed_owner != actor_guid {
            return None;
        }

        let gold = self.actor_gold(actor_guid).wrapping_add(price);
        self.actor_gold_by_guid.insert(actor_guid, gold);
        self.world_commands.push(RuntimeWorldCommand::ActorAddGold {
            actor_guid,
            delta: price,
        });
        self.remove_picked_up_item(item_guid);
        Some(RuntimeSellOutcome { item_guid, price })
    }

    pub(crate) fn can_sell_inventory_item(
        &self,
        actor_guid: i32,
        item_guid: i32,
        sell_flags: u32,
    ) -> bool {
        if actor_guid == 0 || item_guid == 0 {
            return false;
        }
        if !matches!(
            self.thing_kinds_by_guid.get(&item_guid),
            Some(RuntimeThingKind::Item | RuntimeThingKind::Weapon | RuntimeThingKind::Armor)
        ) {
            return false;
        }
        let Some((owner_guid, _, blocked_before_callbacks)) =
            self.item_inventory_removal_context(item_guid)
        else {
            return false;
        };
        if owner_guid != actor_guid || blocked_before_callbacks {
            return false;
        }
        if self
            .item_flags_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0)
            & 0x10
            != 0
        {
            return false;
        }
        sell_flags == 0
            || self
                .item_sell_mask_by_guid
                .get(&item_guid)
                .copied()
                .unwrap_or(0)
                & sell_flags
                != 0
    }

    pub(crate) fn replace_actor_discipline_levels_named(
        &mut self,
        actor_guid: i32,
        levels: &[(String, i32)],
    ) -> Vec<(u32, String, i32)> {
        let old_slots_by_name = self
            .actor_discipline_slots_by_guid
            .iter()
            .filter_map(|(&(guid, handle), &slot)| {
                if guid != actor_guid {
                    return None;
                }
                let handle = handle?;
                let name = self.strings_by_handle.get(&handle)?;
                Some((name.to_ascii_lowercase(), slot))
            })
            .collect::<BTreeMap<_, _>>();
        let selected_name = self
            .actor_selected_discipline_by_guid
            .get(&actor_guid)
            .copied()
            .flatten()
            .and_then(|handle| self.strings_by_handle.get(&handle))
            .map(|name| name.to_ascii_lowercase());
        let old_handles = self
            .actor_discipline_levels_by_guid
            .keys()
            .filter_map(|&(guid, handle)| (guid == actor_guid).then_some(handle).flatten())
            .collect::<BTreeSet<_>>();
        self.actor_discipline_levels_by_guid
            .retain(|&(guid, _), _| guid != actor_guid);
        self.actor_discipline_slots_by_guid
            .retain(|&(guid, handle), _| {
                guid != actor_guid || !handle.is_some_and(|h| old_handles.contains(&h))
            });
        if self
            .actor_selected_discipline_by_guid
            .get(&actor_guid)
            .copied()
            .flatten()
            .is_some_and(|handle| old_handles.contains(&handle))
        {
            self.actor_selected_discipline_by_guid
                .insert(actor_guid, None);
        }
        for (name, level) in levels {
            let slot = old_slots_by_name.get(&name.to_ascii_lowercase()).copied();
            self.seed_actor_discipline_name(actor_guid, name, *level, slot);
        }
        if let Some(selected_name) = selected_name {
            let restored_handle =
                self.actor_discipline_levels_by_guid
                    .iter()
                    .find_map(|(&(guid, handle), _)| {
                        if guid != actor_guid {
                            return None;
                        }
                        let handle = handle?;
                        self.strings_by_handle
                            .get(&handle)
                            .is_some_and(|name| name.eq_ignore_ascii_case(&selected_name))
                            .then_some(handle)
                    });
            self.actor_selected_discipline_by_guid
                .insert(actor_guid, restored_handle);
        }
        self.actor_discipline_levels_with_handles(actor_guid)
    }

    pub(crate) fn execute_buy_sell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 5 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(shopper_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(place_index) = self
            .buy_sell_places
            .iter()
            .position(|place| place.keeper_guid == thing_guid)
        else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        if self.active_buy_sell_place_id.is_some()
            || self.buy_sell_places[place_index].shopper_guid != 0
            || self.current_player_guid == 0
        {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        // Codex ExecuteBuySell passes shopperGuid through, but the
        // local/single-player branch ignores it and stores the current player as
        // the shopper.
        let place_id = self.buy_sell_places[place_index].place_id;
        {
            let place = &mut self.buy_sell_places[place_index];
            place.flags = flags;
            place.execute_script_guid = script_guid;
            place.shopper_guid = self.current_player_guid;
        }
        self.active_buy_sell_place_id = Some(place_id);
        self.buy_sell_events.push(RuntimeBuySellEvent::Execute {
            script_guid,
            thing_guid,
            shopper_guid,
            flags,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn add_buy_sell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 9 {
            return CodexNativeOutcome::Fault;
        }
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(filename) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(thing_guid) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(description_id) = nullable_handle_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(flags) = int_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(buy_rate_bits) = float_bits_arg(args, 6) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(sell_rate_bits) = float_bits_arg(args, 7) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(sell_flags) = int_arg(args, 8) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(filename_handle) = filename else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(description_id_handle) = description_id else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let Some(filename_text) = self.strings_by_handle.get(&filename_handle).cloned() else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        if thing_guid == 0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }
        let buy_rate = f32::from_bits(buy_rate_bits);
        let sell_rate = f32::from_bits(sell_rate_bits);
        if !buy_rate.is_finite() || buy_rate <= 0.0 || !sell_rate.is_finite() || sell_rate <= 0.0 {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        }

        let filename_key = normalize_buy_sell_filename(&filename_text);
        if let Some(place) = self
            .buy_sell_places
            .iter_mut()
            .find(|place| place.keeper_guid == thing_guid)
        {
            // Registration stops at the first keeper match. It updates that record
            // only when the filename also matches; a filename mismatch falls through
            // to allocation of a new head record below.
            if place.filename.eq_ignore_ascii_case(&filename_key) {
                place.flags = flags;
                place.buy_rate_bits = buy_rate_bits;
                place.sell_rate_bits = sell_rate_bits;
                place.sell_flags = sell_flags;
                self.buy_sell_events.push(RuntimeBuySellEvent::Add {
                    script_guid,
                    filename,
                    thing_guid,
                    description_id,
                    flags,
                    buy_rate_bits,
                    sell_rate_bits,
                    sell_flags,
                });
                return CodexNativeOutcome::Returned(CodexHostValue::Boolean(true));
            }
        }

        let catalog = self
            .buy_catalogs_by_name
            .get(&filename_key)
            .or_else(|| {
                let normalized = filename_key.replace('\\', "/");
                let basename = normalized.rsplit('/').next()?;
                self.buy_catalogs_by_name.get(basename)
            })
            .cloned();
        let Some(catalog) = catalog else {
            return CodexNativeOutcome::Returned(CodexHostValue::Boolean(false));
        };
        let mut items = Vec::with_capacity(catalog.items.len());
        for BuyCatalogItem { source, stock } in catalog.items {
            let resolved_template_name = self.resolve_buy_sell_stock_source(&source);
            items.push(RuntimeBuySellStockItem {
                source,
                stock,
                original_stock: stock,
                resolved: resolved_template_name.is_some(),
                resolved_template_name,
            });
        }
        let place_id = self.next_buy_sell_place_id.max(1);
        self.next_buy_sell_place_id = place_id.saturating_add(1).max(1);
        self.buy_sell_places.insert(
            0,
            RuntimeBuySellPlace {
                place_id,
                filename: filename_key,
                keeper_guid: thing_guid,
                description_id: description_id_handle,
                flags,
                buy_rate_bits,
                sell_rate_bits,
                sell_flags,
                shopper_guid: 0,
                execute_script_guid: 0,
                items,
            },
        );
        self.buy_sell_events.push(RuntimeBuySellEvent::Add {
            script_guid,
            filename,
            thing_guid,
            description_id,
            flags,
            buy_rate_bits,
            sell_rate_bits,
            sell_flags,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
    }

    pub(crate) fn begin_buy_sell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(_script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(_flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        // BeginBuySell only resolves scriptGuid and always returns false.
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    }

    pub(crate) fn end_buy_sell(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(_script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(_flags) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        // EndBuySell is the same no-op as BeginBuySell and does not close or
        // mutate the active shop.
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(false))
    }

    pub(crate) fn refill_all_buy_sells(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 1 {
            return CodexNativeOutcome::Fault;
        }
        // Codex.RefillAllBuySells refills every place. Only rows whose resolved
        // definition is missing are rebuilt; finite rows regain their initial
        // stock at that point.
        let unresolved = self
            .buy_sell_places
            .iter()
            .enumerate()
            .flat_map(|(place_index, place)| {
                place
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| !item.resolved)
                    .map(move |(item_index, item)| (place_index, item_index, item.source.clone()))
            })
            .collect::<Vec<_>>();
        for (place_index, item_index, source) in unresolved {
            let resolved_template_name = self.resolve_buy_sell_stock_source(&source);
            let item = &mut self.buy_sell_places[place_index].items[item_index];
            if item.original_stock != -1 {
                item.stock = item.original_stock;
            }
            item.resolved = resolved_template_name.is_some();
            item.resolved_template_name = resolved_template_name;
        }
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn try_place_inventory_item_in_grid(
        &mut self,
        actor_guid: i32,
        item_guid: i32,
        grid_mask: u32,
    ) -> bool {
        let Some((grid_columns, grid_rows)) = inventory_grid_dimensions(grid_mask) else {
            return false;
        };
        let allowed_mask = self
            .item_inventory_allowed_grid_mask_by_guid
            .get(&item_guid)
            .copied()
            .unwrap_or(0);
        if allowed_mask & grid_mask == 0 {
            return false;
        }
        let Some(item_width) = self
            .item_inventory_grid_width_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        let Some(item_height) = self
            .item_inventory_grid_height_by_guid
            .get(&item_guid)
            .copied()
        else {
            return false;
        };
        if item_width == 0
            || item_height == 0
            || item_width > grid_columns
            || item_height > grid_rows
        {
            return false;
        }

        let mut inventory_items = Vec::new();
        let mut cursor = self
            .actor_first_inventory_item_by_guid
            .get(&actor_guid)
            .copied()
            .unwrap_or(0);
        while cursor != 0 {
            inventory_items.push(cursor);
            cursor = self
                .item_next_inventory_item_by_guid
                .get(&cursor)
                .copied()
                .unwrap_or(0);
        }

        for y in 0..=(grid_rows - item_height) {
            for x in 0..=(grid_columns - item_width) {
                let overlaps = inventory_items.iter().copied().any(|other_guid| {
                    if self.item_inventory_slot_by_guid.get(&other_guid).copied() != Some(grid_mask)
                    {
                        return false;
                    }
                    let Some(other_x) =
                        self.item_inventory_grid_x_by_guid.get(&other_guid).copied()
                    else {
                        return false;
                    };
                    let Some(other_y) =
                        self.item_inventory_grid_y_by_guid.get(&other_guid).copied()
                    else {
                        return false;
                    };
                    let Some(other_width) = self
                        .item_inventory_grid_width_by_guid
                        .get(&other_guid)
                        .copied()
                    else {
                        return false;
                    };
                    let Some(other_height) = self
                        .item_inventory_grid_height_by_guid
                        .get(&other_guid)
                        .copied()
                    else {
                        return false;
                    };
                    x < other_x.saturating_add(other_width)
                        && other_x < x.saturating_add(item_width)
                        && y < other_y.saturating_add(other_height)
                        && other_y < y.saturating_add(item_height)
                });
                if overlaps {
                    continue;
                }

                if self.item_inventory_owner_by_guid.get(&item_guid).copied() != Some(actor_guid) {
                    self.link_actor_inventory_item(actor_guid, item_guid);
                }
                self.item_inventory_slot_by_guid
                    .insert(item_guid, grid_mask);
                self.item_inventory_grid_x_by_guid.insert(item_guid, x);
                self.item_inventory_grid_y_by_guid.insert(item_guid, y);
                return true;
            }
        }
        false
    }
}
