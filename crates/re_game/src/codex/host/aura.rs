//! Actor descriptions used by aura-reading disciplines.
use super::*;

impl RuntimeCodexHost {
    fn aura_name(&self, index: usize) -> &str {
        self.aura_names
            .get(index)
            .or_else(|| self.aura_names.first())
            .map(String::as_str)
            .unwrap_or_default()
    }
    pub fn actor_aura(&self, id: i32) -> &str {
        if let Some(text) = self.actor_auras.get(&id) {
            return text;
        }
        let index = self.thing_template_metadata(id).map_or(0, |m| m.actor_aura);
        self.aura_name(usize::from(index))
    }
    pub(crate) fn seed_actor_aura(&mut self, id: i32, text: &str) {
        self.actor_auras.insert(id, text.to_owned());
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
        let text = match args.get(1) {
            Some(CodexHostValue::Int(index)) => self.aura_name(*index as usize),
            Some(CodexHostValue::Object(handle)) => {
                let Some(text) = self.string_value(*handle) else {
                    return CodexNativeOutcome::Fault;
                };
                text
            }
            _ => return CodexNativeOutcome::Fault,
        };
        self.actor_auras.insert(id, text.to_owned());
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}
