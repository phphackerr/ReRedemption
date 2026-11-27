//! Shops: buy/sell sessions and stock.

use super::*;

pub(crate) fn buy_sell_view(
    session_index: usize,
    host: &crate::RuntimeCodexHost,
    world_state: &crate::RuntimeWorldState,
    mode: BuySellMode,
) -> Option<BuySellView> {
    let place = host.active_buy_sell_place()?;
    if place.shopper_guid == 0 {
        return None;
    }
    let rows = match mode {
        BuySellMode::Buy => place
            .items
            .iter()
            .enumerate()
            .filter_map(|(row_index, item)| {
                if !item.resolved || item.stock == 0 {
                    return None;
                }
                let template_name = item.resolved_template_name.as_deref()?;
                let price = host.template_buy_price(
                    template_name,
                    place.buy_rate_bits,
                    place.shopper_guid,
                )?;
                Some(BuySellStockRow {
                    action: BuySellRowAction::Buy { row_index },
                    template_name: template_name.to_owned(),
                    stock: item.stock,
                    price,
                })
            })
            .collect(),
        BuySellMode::Sell => {
            let actor = world_state.actor(place.shopper_guid)?;
            let mut item_guids = actor.inventory.clone();
            if let Some(held_item_guid) = actor.held_item_guid
                && !item_guids.contains(&held_item_guid)
            {
                item_guids.push(held_item_guid);
            }
            item_guids
                .into_iter()
                .filter_map(|item_guid| {
                    host.active_buy_sell_query_script(item_guid)?;
                    let price =
                        host.item_sell_price(item_guid, place.sell_rate_bits, place.shopper_guid)?;
                    Some(BuySellStockRow {
                        action: BuySellRowAction::Sell { item_guid },
                        template_name: host
                            .thing_template_name(item_guid)
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("item {}", item_guid)),
                        stock: 1,
                        price,
                    })
                })
                .collect()
        }
    };
    Some(BuySellView {
        source_session_index: session_index,
        keeper_guid: place.keeper_guid,
        shopper_guid: place.shopper_guid,
        description: host.string_value(place.description_id).map(str::to_owned),
        gold: host.actor_gold(place.shopper_guid),
        rows,
    })
}

impl GameRuntime {
    pub fn active_buy_sell_view(
        &self,
        session_index: usize,
        mode: BuySellMode,
    ) -> Option<BuySellView> {
        let host = self
            .sessions
            .get(session_index)?
            .session
            .script_runtime
            .host();
        buy_sell_view(session_index, host, &self.world_state, mode)
    }

    pub fn buy_sell_chronicle_info_flags(&self, session_index: usize) -> i32 {
        self.sessions
            .get(session_index)
            .map(|session| session.session.script_runtime.host().chronicle_info_flags())
            .unwrap_or(0)
    }

    pub fn sell_active_buy_sell_item(
        &mut self,
        session_index: usize,
        item_guid: i32,
    ) -> Option<crate::RuntimeSellOutcome> {
        let outcome = {
            let session = self.sessions.get_mut(session_index)?;
            let query_script = session
                .session
                .script_runtime
                .host()
                .active_buy_sell_query_script(item_guid)?;
            if let Some(script_guid) = query_script
                && !session
                    .session
                    .buy_sell_query(script_guid, false, item_guid)
            {
                return None;
            }
            session
                .session
                .script_runtime
                .host_mut()
                .game_sell_active_buy_sell_item(item_guid)?
        };
        let _ = self.apply_new_world_commands_for_session(session_index);
        Some(outcome)
    }

    pub fn buy_active_buy_sell_row(
        &mut self,
        session_index: usize,
        row_index: usize,
    ) -> Result<crate::RuntimePurchaseOutcome, crate::RuntimePurchaseFailure> {
        let outcome = self
            .sessions
            .get_mut(session_index)
            .ok_or(crate::RuntimePurchaseFailure::Invalid)?
            .session
            .script_runtime
            .host_mut()
            .purchase_active_buy_sell_row_detailed(row_index);
        let _ = self.apply_new_world_commands_for_session(session_index);
        outcome
    }

    pub fn close_active_buy_sell(
        &mut self,
        aborted: bool,
    ) -> Option<(crate::RuntimeBuySellCloseOutcome, usize)> {
        for session in &mut self.sessions {
            let outcome = session
                .session
                .script_runtime
                .host_mut()
                .game_close_active_buy_sell(aborted);
            let Some(outcome) = outcome else {
                continue;
            };
            let invocations = if outcome.feedback_requested {
                session
                    .session
                    .buy_sell_ended(outcome.script_guid, outcome.aborted)
                    .len()
            } else {
                0
            };
            return Some((outcome, invocations));
        }
        None
    }
}
