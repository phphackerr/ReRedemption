//! Shops: buy/sell sessions and stock.

use super::inventory::{ITEM_FOLEY_REMOVE, ITEM_FOLEY_WEAR, item_foley};
use super::*;

pub(crate) fn buy_sell_view(host: &crate::RuntimeCodexHost) -> Option<BuySellView> {
    let place = host.active_buy_sell_place()?;
    if place.shopper_guid == 0 {
        return None;
    }
    let rows = place
        .items
        .iter()
        .enumerate()
        .filter_map(|(row_index, item)| {
            if !item.resolved || item.stock == 0 {
                return None;
            }
            let template_name = item.resolved_template_name.as_deref()?;
            let metadata = host.template_metadata(template_name)?;
            let (width, height) = inventory_icon_grid_size(metadata.item_icon_size_code);
            Some(BuySellStockRow {
                row_index,
                template_name: template_name.to_owned(),
                stock: item.stock,
                price: host.template_buy_price(
                    template_name,
                    place.buy_rate_bits,
                    place.shopper_guid,
                )?,
                icon: metadata.item_icon_name().map(str::to_owned),
                cells: [width, height],
            })
        })
        .collect();
    Some(BuySellView {
        shopper_guid: place.shopper_guid,
        description: host.string_value(place.description_id).map(str::to_owned),
        gold: host.actor_gold(place.shopper_guid),
        rows,
    })
}

impl GameRuntime {
    /// The store open in the session `session_index`, with the goods it has left.
    pub fn active_buy_sell_view(&self, session_index: usize) -> Option<BuySellView> {
        let session = self.sessions.get(session_index)?;
        buy_sell_view(session.session.script_runtime.host())
    }

    /// Makes `shopper_guid` the one who buys and sells in the open store.
    pub fn set_active_buy_sell_shopper(&mut self, session_index: usize, shopper_guid: i32) {
        if let Some(session) = self.sessions.get_mut(session_index) {
            let host = session.session.script_runtime.host_mut();
            host.set_active_buy_sell_shopper(shopper_guid);
        }
    }

    /// What the open store gives for the shopper's `item_guid`; `None` when it does not deal in
    /// such things.
    pub fn active_buy_sell_offer(&self, session_index: usize, item_guid: i32) -> Option<i32> {
        let session = self.sessions.get(session_index)?;
        let host = session.session.script_runtime.host();
        host.active_buy_sell_offer(item_guid)
    }

    /// Whether `actor_guid` could use a thing of a template with these `requirements`.
    pub fn template_requirements_satisfied(
        &self,
        actor_guid: i32,
        requirements: &[Option<re_scene::ThingItemRequirementMetadata>],
    ) -> bool {
        if self.console_switches.contains("noitemstatchecks")
            && actor_guid == self.current_player_guid()
        {
            return true;
        }
        self.sessions
            .iter()
            .map(|session| session.session.script_runtime.host())
            .find(|host| host.knows_thing(actor_guid))
            .is_none_or(|host| host.actor_meets_requirements(actor_guid, requirements))
    }

    pub fn buy_sell_chronicle_info_flags(&self, session_index: usize) -> i32 {
        self.sessions
            .get(session_index)
            .map(|session| session.session.script_runtime.host().chronicle_info_flags())
            .unwrap_or(0)
    }

    /// Sells the shopper's `item_guid` to the open store, with what that led to.
    pub fn sell_active_buy_sell_item(
        &mut self,
        session_index: usize,
        item_guid: i32,
    ) -> Option<(crate::RuntimeSellOutcome, ScriptEffects)> {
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
        let mut effects = self.collect_post_callback_effects(session_index);
        let seller = self.current_player_guid();
        effects
            .sequence_events
            .push(item_foley(seller, item_guid, ITEM_FOLEY_REMOVE));
        Some((outcome, effects))
    }

    /// Buys from row `row_index` of the open store's goods, with what that led to.
    pub fn buy_active_buy_sell_row(
        &mut self,
        session_index: usize,
        row_index: usize,
    ) -> Result<(crate::RuntimePurchaseOutcome, ScriptEffects), crate::RuntimePurchaseFailure> {
        let outcome = self
            .sessions
            .get_mut(session_index)
            .ok_or(crate::RuntimePurchaseFailure::Invalid)?
            .session
            .script_runtime
            .host_mut()
            .purchase_active_buy_sell_row_detailed(row_index);
        let mut effects = self.collect_post_callback_effects(session_index);
        let buyer = self.current_player_guid();
        outcome.map(|outcome| {
            effects
                .sequence_events
                .push(item_foley(buyer, outcome.item_guid, ITEM_FOLEY_WEAR));
            (outcome, effects)
        })
    }

    /// Closes the open store; its script may hear of it. Gives how many callbacks ran and what
    /// they led to.
    pub fn close_active_buy_sell(
        &mut self,
        aborted: bool,
    ) -> Option<(crate::RuntimeBuySellCloseOutcome, usize, ScriptEffects)> {
        for (session_index, session) in self.sessions.iter_mut().enumerate() {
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
            let effects = self.collect_post_callback_effects(session_index);
            return Some((outcome, invocations, effects));
        }
        None
    }
}
