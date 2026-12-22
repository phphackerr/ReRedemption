//! Camera and screen-effect host methods.

use super::*;

impl RuntimeCodexHost {
    pub(crate) fn camera_setup_cutscene(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target0_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target1_guid) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraSetupCutscene {
                client_guid,
                target0_guid,
                target1_guid,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn camera_set_shot(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 6 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(shot) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(angle) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(distance) = int_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(side) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(lerp_time_bits) = float_bits_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraSetShot {
                client_guid,
                shot,
                angle,
                distance,
                side,
                lerp_time_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn begin_cutscene(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraHold { client_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn camera_release(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraRelease { client_guid });
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }

    pub(crate) fn camera_play_path(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 4 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(script_guid) = int_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(path_name) = nullable_handle_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(speed_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        self.world_commands
            .push(RuntimeWorldCommand::CameraPlayPath {
                client_guid,
                script_guid,
                path_name,
                speed_bits,
            });
        CodexNativeOutcome::Returned(CodexHostValue::Boolean(path_name.is_some()))
    }

    pub(crate) fn camera_add_fade(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 5 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(initial_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fade_time_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(bounce) = bool_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let fade_guid = self.next_camera_effect_guid;
        self.next_camera_effect_guid = self.next_camera_effect_guid.saturating_add(1).max(1);
        self.world_commands.push(RuntimeWorldCommand::CameraFade {
            fade_guid,
            client_guid,
            initial_bits,
            target_bits,
            fade_time_bits,
            bounce,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Int(fade_guid))
    }

    pub(crate) fn camera_add_flash(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 6 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(initial_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(target_bits) = float_bits_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(fade_time_bits) = float_bits_arg(args, 3) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(color) = int_arg(args, 4) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(bounce) = bool_arg(args, 5) else {
            return CodexNativeOutcome::Fault;
        };
        let flash_guid = self.next_camera_effect_guid;
        self.next_camera_effect_guid = self.next_camera_effect_guid.saturating_add(1).max(1);
        self.world_commands.push(RuntimeWorldCommand::CameraFlash {
            flash_guid,
            client_guid,
            initial_bits,
            target_bits,
            fade_time_bits,
            color,
            bounce,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Int(flash_guid))
    }

    pub(crate) fn camera_add_filter(&mut self, args: &[CodexHostValue]) -> CodexNativeOutcome {
        if args.len() != 3 {
            return CodexNativeOutcome::Fault;
        }
        let Some(client_guid) = int_arg(args, 0) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(filter_time_bits) = float_bits_arg(args, 1) else {
            return CodexNativeOutcome::Fault;
        };
        let Some(color) = int_arg(args, 2) else {
            return CodexNativeOutcome::Fault;
        };
        let filter_guid = self.next_camera_effect_guid;
        self.next_camera_effect_guid = self.next_camera_effect_guid.saturating_add(1).max(1);
        self.world_commands.push(RuntimeWorldCommand::CameraFilter {
            filter_guid,
            client_guid,
            filter_time_bits,
            color,
        });
        CodexNativeOutcome::Returned(CodexHostValue::Int(filter_guid))
    }
}
