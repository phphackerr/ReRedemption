//! Actor descriptions used by aura-reading disciplines.
use super::*;
use re_save::traits::AURA_OWN_TEXT;

impl RuntimeCodexHost {
    fn aura_name(&self, index: usize) -> &str {
        self.aura_names
            .get(index)
            .or_else(|| self.aura_names.first())
            .map(String::as_str)
            .unwrap_or_default()
    }
    pub fn actor_aura(&self, id: i32) -> &str {
        if let Some((_, text)) = self.actor_auras.get(&id) {
            return text;
        }
        let index = self.thing_template_metadata(id).map_or(0, |m| m.actor_aura);
        self.aura_name(usize::from(index))
    }
    pub(crate) fn seed_actor_aura(&mut self, id: i32, text: &str) {
        self.actor_auras
            .insert(id, (AURA_OWN_TEXT, text.to_owned()));
    }
    /// The aura a script gave the actor: which of the game's it is, or its own text.
    pub(crate) fn actor_aura_given(&self, id: i32) -> Option<(u8, Option<&str>)> {
        let (index, text) = self.actor_auras.get(&id)?;
        Some((*index, (*index == AURA_OWN_TEXT).then_some(text)))
    }
    /// Takes up again the aura an actor was saved with.
    pub(crate) fn restore_actor_aura(&mut self, id: i32, index: u8, text: Option<&str>) {
        let text = match text {
            Some(text) => text,
            None => self.aura_name(usize::from(index)),
        };
        self.actor_auras.insert(id, (index, text.to_owned()));
    }
    pub(super) fn get_actor_aura(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(id) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let handle = self.intern_host_string(self.actor_aura(id).to_owned());
        CodexNativeOutcome::Returned(CodexHostValue::Object(handle))
    }
    pub(super) fn set_actor_aura(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(id) = receiver_guid(args) else {
            return CodexNativeOutcome::Fault;
        };
        let (index, text) = match args.get(1) {
            Some(CodexHostValue::Int(index)) => (*index as u8, self.aura_name(*index as usize)),
            Some(CodexHostValue::Object(handle)) => {
                let Some(text) = self.string_value(*handle) else {
                    return CodexNativeOutcome::Fault;
                };
                (AURA_OWN_TEXT, text)
            }
            _ => return CodexNativeOutcome::Fault,
        };
        self.actor_auras.insert(id, (index, text.to_owned()));
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
