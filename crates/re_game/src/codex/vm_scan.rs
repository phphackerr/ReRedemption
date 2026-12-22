//! Whole-install interpreter coverage scan.

#[allow(unused_imports)]
use crate::codex::host::RuntimeCodexHost;
#[allow(unused_imports)]
use re_assets::{AssetClass, AssetDirectoryEntry, AssetProvider, DataError};
#[allow(unused_imports)]
use re_codex::abi::*;
#[allow(unused_imports)]
use re_codex::exec::*;
#[allow(unused_imports)]
use re_formats::*;
#[allow(unused_imports)]
use std::collections::{BTreeMap, HashMap};
#[allow(unused_imports)]
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CodexVmExecScan {
    pub ready: bool,
    pub(crate) game_classes_only: bool,
    pub(crate) class_count: usize,
    pub(crate) code_method_count: usize,
    pub(crate) attempted_method_count: usize,
    pub(crate) executable_method_count: usize,
    pub(crate) return_only_method_count: usize,
    pub(crate) return_only_executed_count: usize,
    pub(crate) returned_void_method_count: usize,
    pub(crate) returned_value_method_count: usize,
    pub(crate) host_boundary_method_count: usize,
    pub(crate) host_boundary_invoke_method_count: usize,
    pub(crate) host_boundary_field_method_count: usize,
    pub(crate) host_boundary_allocation_method_count: usize,
    pub(crate) host_boundary_monitor_method_count: usize,
    pub(crate) host_boundary_native_invoke_method_count: usize,
    pub(crate) host_boundary_game_native_invoke_method_count: usize,
    pub(crate) host_boundary_java_runtime_invoke_method_count: usize,
    pub(crate) host_boundary_native_call_packable_method_count: usize,
    pub(crate) host_boundary_native_call_pack_failed_method_count: usize,
    pub(crate) host_boundary_native_call_stack_ready_method_count: usize,
    pub(crate) host_boundary_native_call_stack_underflow_method_count: usize,
    pub(crate) host_boundary_native_call_arg_slot_count: u32,
    pub(crate) host_boundary_native_call_max_arg_slots: u32,
    pub(crate) host_boundary_unresolved_method_count: usize,
    pub(crate) stub_host_attempted_method_count: usize,
    pub(crate) stub_host_native_invoke_method_count: usize,
    pub(crate) stub_host_native_invoke_count: u32,
    pub(crate) stub_host_returned_method_count: usize,
    pub(crate) stub_host_boundary_method_count: usize,
    pub(crate) stub_host_unsupported_method_count: usize,
    pub(crate) stub_host_fault_method_count: usize,
    pub(crate) stub_host_max_executed_steps: u32,
    pub(crate) structural_host_attempted_method_count: usize,
    pub(crate) structural_host_native_invoke_method_count: usize,
    pub(crate) structural_host_native_invoke_count: u32,
    pub(crate) structural_host_returned_method_count: usize,
    pub(crate) structural_host_boundary_method_count: usize,
    pub(crate) structural_host_unsupported_method_count: usize,
    pub(crate) structural_host_fault_method_count: usize,
    pub(crate) structural_host_step_limit_method_count: usize,
    pub(crate) structural_host_max_executed_steps: u32,
    pub(crate) structural_host_top_fault_opcode: u8,
    pub(crate) structural_host_top_fault_opcode_count: usize,
    pub(crate) structural_host_top_boundary_opcode: u8,
    pub(crate) structural_host_top_boundary_opcode_count: usize,
    pub(crate) structural_host_sample_boundary_class: String,
    pub(crate) structural_host_sample_boundary_method: String,
    pub(crate) structural_host_sample_boundary_descriptor: String,
    pub(crate) structural_host_sample_boundary_pc: usize,
    pub(crate) structural_host_sample_boundary_opcode: u8,
    pub(crate) structural_host_sample_boundary_stack_depth: usize,
    pub(crate) structural_host_sample_boundary_target_class: String,
    pub(crate) structural_host_sample_boundary_target_name: String,
    pub(crate) structural_host_sample_boundary_target_descriptor: String,
    pub(crate) structural_host_sample_fault_class: String,
    pub(crate) structural_host_sample_fault_method: String,
    pub(crate) structural_host_sample_fault_descriptor: String,
    pub(crate) structural_host_sample_fault_pc: usize,
    pub(crate) structural_host_sample_fault_opcode: u8,
    pub(crate) structural_host_sample_fault_stack_depth: usize,
    pub(crate) unsupported_method_count: usize,
    pub(crate) step_limit_method_count: usize,
    pub(crate) fault_method_count: usize,
    pub(crate) max_executed_steps: u32,
    pub(crate) sample_return_only_ok: bool,
    pub(crate) sample_int_arithmetic_ok: bool,
    pub(crate) sample_branch_ok: bool,
    pub(crate) sample_float_conversion_ok: bool,
    pub(crate) sample_array_ok: bool,
    pub(crate) sample_ok: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct BoundaryInfo {
    pub(crate) invoke: bool,
    pub(crate) field: bool,
    pub(crate) allocation: bool,
    pub(crate) monitor: bool,
    pub(crate) resolved: bool,
    pub(crate) native_invoke: bool,
    pub(crate) game_native_invoke: bool,
    pub(crate) java_runtime_invoke: bool,
    pub(crate) native_call_packable: bool,
    pub(crate) native_call_stack_ready: bool,
    pub(crate) native_call_arg_slots: u32,
}

pub(crate) fn scan_codex_vm_exec(provider: &AssetProvider) -> Result<CodexVmExecScan, DataError> {
    let classes = load_codex_classes(provider)?;
    let class_map = build_class_map(&classes);
    let catalog = build_codex_native_catalog_from_game_class_files(
        classes
            .iter()
            .filter(|loaded| loaded.game_class)
            .map(|loaded| &loaded.class),
    );
    let mut runtime_host = RuntimeCodexHost::new(catalog.clone());
    let mut structural_host = RuntimeCodexHost::new(catalog);
    let mut structural_fault_opcodes = [0usize; 256];
    let mut structural_boundary_opcodes = [0usize; 256];
    let mut scan = CodexVmExecScan {
        game_classes_only: true,
        class_count: classes.iter().filter(|loaded| loaded.game_class).count(),
        ..Default::default()
    };

    for loaded in &classes {
        if !loaded.game_class {
            continue;
        }
        for method in &loaded.class.methods {
            if !method.has_code {
                continue;
            }

            scan.code_method_count += 1;
            if is_return_only_method(method) {
                scan.return_only_method_count += 1;
            }

            let result = execute_method(&loaded.class, method);
            scan.attempted_method_count += 1;
            scan.max_executed_steps = scan.max_executed_steps.max(result.steps);
            update_scan_from_result(&classes, &class_map, loaded, method, &result, &mut scan);

            let stub_result = execute_method_with_native_host(
                &classes,
                &class_map,
                loaded,
                method,
                &mut runtime_host,
            );
            scan.stub_host_attempted_method_count += 1;
            scan.stub_host_max_executed_steps =
                scan.stub_host_max_executed_steps.max(stub_result.steps);
            scan.stub_host_native_invoke_count += stub_result.native_stub_invokes;
            if stub_result.native_stub_invokes != 0 {
                scan.stub_host_native_invoke_method_count += 1;
            }
            match stub_result.exit {
                ExecutionExit::ReturnedVoid | ExecutionExit::ReturnedValue => {
                    scan.stub_host_returned_method_count += 1;
                }
                ExecutionExit::NeedsHostBoundary => {
                    scan.stub_host_boundary_method_count += 1;
                }
                ExecutionExit::Unsupported => {
                    scan.stub_host_unsupported_method_count += 1;
                }
                ExecutionExit::Fault => {
                    scan.stub_host_fault_method_count += 1;
                }
                ExecutionExit::StepLimit | ExecutionExit::Threw(_) => {}
            }

            let structural_result = execute_method_with_structural_native_host(
                &classes,
                &class_map,
                loaded,
                method,
                &mut structural_host,
            );
            scan.structural_host_attempted_method_count += 1;
            scan.structural_host_max_executed_steps = scan
                .structural_host_max_executed_steps
                .max(structural_result.steps);
            scan.structural_host_native_invoke_count += structural_result.native_stub_invokes;
            if structural_result.native_stub_invokes != 0 {
                scan.structural_host_native_invoke_method_count += 1;
            }
            match structural_result.exit {
                ExecutionExit::ReturnedVoid | ExecutionExit::ReturnedValue => {
                    scan.structural_host_returned_method_count += 1;
                }
                ExecutionExit::NeedsHostBoundary => {
                    scan.structural_host_boundary_method_count += 1;
                    structural_boundary_opcodes[structural_result.opcode as usize] += 1;
                    if scan.structural_host_sample_boundary_class.is_empty() {
                        record_structural_boundary_sample(
                            &mut scan,
                            loaded,
                            method,
                            &structural_result,
                        );
                    }
                }
                ExecutionExit::Unsupported => {
                    scan.structural_host_unsupported_method_count += 1;
                }
                ExecutionExit::Fault => {
                    scan.structural_host_fault_method_count += 1;
                    structural_fault_opcodes[structural_result.opcode as usize] += 1;
                    if scan.structural_host_sample_fault_class.is_empty() {
                        scan.structural_host_sample_fault_class = loaded.class.class_name.clone();
                        scan.structural_host_sample_fault_method = method.name.clone();
                        scan.structural_host_sample_fault_descriptor = method.descriptor.clone();
                        scan.structural_host_sample_fault_pc = structural_result.pc;
                        scan.structural_host_sample_fault_opcode = structural_result.opcode;
                        scan.structural_host_sample_fault_stack_depth =
                            structural_result.stack_depth;
                    }
                }
                ExecutionExit::Threw(_) => {}
                ExecutionExit::StepLimit => {
                    scan.structural_host_step_limit_method_count += 1;
                }
            }
        }
    }

    let (top_fault_opcode, top_fault_opcode_count) = top_opcode_count(&structural_fault_opcodes);
    scan.structural_host_top_fault_opcode = top_fault_opcode;
    scan.structural_host_top_fault_opcode_count = top_fault_opcode_count;
    let (top_boundary_opcode, top_boundary_opcode_count) =
        top_opcode_count(&structural_boundary_opcodes);
    scan.structural_host_top_boundary_opcode = top_boundary_opcode;
    scan.structural_host_top_boundary_opcode_count = top_boundary_opcode_count;

    scan.sample_return_only_ok = classes.iter().any(|loaded| {
        loaded.class.class_name == "PragueChronicle"
            && loaded.class.methods.iter().any(|method| {
                method.name == "Step"
                    && method.descriptor == "(I)V"
                    && is_return_only_method(method)
                    && execute_method(&loaded.class, method).exit == ExecutionExit::ReturnedVoid
            })
    });
    scan.sample_int_arithmetic_ok =
        execute_synthetic_int_arithmetic().exit == ExecutionExit::ReturnedValue;
    scan.sample_branch_ok = execute_synthetic_branch().exit == ExecutionExit::ReturnedValue;
    scan.sample_float_conversion_ok =
        execute_synthetic_float_conversion().exit == ExecutionExit::ReturnedValue;
    scan.sample_array_ok = execute_synthetic_array().exit == ExecutionExit::ReturnedValue;
    scan.sample_ok = scan.sample_return_only_ok
        && scan.sample_int_arithmetic_ok
        && scan.sample_branch_ok
        && scan.sample_float_conversion_ok
        && scan.sample_array_ok
        && scan.return_only_method_count == 12
        && scan.return_only_executed_count == scan.return_only_method_count;
    scan.ready = scan.game_classes_only
        && scan.class_count > 0
        && scan.code_method_count > 0
        && scan.attempted_method_count == scan.code_method_count
        && scan.host_boundary_native_call_packable_method_count
            == scan.host_boundary_native_invoke_method_count
        && scan.host_boundary_native_call_pack_failed_method_count == 0
        && scan.host_boundary_native_call_stack_ready_method_count
            == scan.host_boundary_native_invoke_method_count
        && scan.host_boundary_native_call_stack_underflow_method_count == 0
        && scan.stub_host_attempted_method_count == scan.code_method_count
        && scan.stub_host_native_invoke_count
            >= scan.host_boundary_native_invoke_method_count as u32
        && scan.stub_host_fault_method_count == 0
        && scan.fault_method_count == 0
        && scan.sample_ok;
    Ok(scan)
}

pub(crate) fn update_scan_from_result(
    classes: &[LoadedClass],
    class_map: &HashMap<String, usize>,
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    result: &ExecutionResult,
    scan: &mut CodexVmExecScan,
) {
    match result.exit {
        ExecutionExit::ReturnedVoid => {
            scan.executable_method_count += 1;
            scan.returned_void_method_count += 1;
            if is_return_only_method(method) {
                scan.return_only_executed_count += 1;
            }
        }
        ExecutionExit::ReturnedValue => {
            scan.executable_method_count += 1;
            scan.returned_value_method_count += 1;
        }
        ExecutionExit::NeedsHostBoundary => {
            scan.host_boundary_method_count += 1;
            let boundary = classify_host_boundary(classes, class_map, loaded, method, result);
            if boundary.invoke {
                scan.host_boundary_invoke_method_count += 1;
            }
            if boundary.field {
                scan.host_boundary_field_method_count += 1;
            }
            if boundary.allocation {
                scan.host_boundary_allocation_method_count += 1;
            }
            if boundary.monitor {
                scan.host_boundary_monitor_method_count += 1;
            }
            if boundary.native_invoke {
                scan.host_boundary_native_invoke_method_count += 1;
                if boundary.native_call_packable {
                    scan.host_boundary_native_call_packable_method_count += 1;
                    scan.host_boundary_native_call_arg_slot_count += boundary.native_call_arg_slots;
                    scan.host_boundary_native_call_max_arg_slots = scan
                        .host_boundary_native_call_max_arg_slots
                        .max(boundary.native_call_arg_slots);
                    if boundary.native_call_stack_ready {
                        scan.host_boundary_native_call_stack_ready_method_count += 1;
                    } else {
                        scan.host_boundary_native_call_stack_underflow_method_count += 1;
                    }
                } else {
                    scan.host_boundary_native_call_pack_failed_method_count += 1;
                }
            }
            if boundary.game_native_invoke {
                scan.host_boundary_game_native_invoke_method_count += 1;
            }
            if boundary.java_runtime_invoke {
                scan.host_boundary_java_runtime_invoke_method_count += 1;
            }
            if !boundary.resolved {
                scan.host_boundary_unresolved_method_count += 1;
            }
        }
        ExecutionExit::Unsupported => scan.unsupported_method_count += 1,
        ExecutionExit::Threw(_) => {}
        ExecutionExit::StepLimit => scan.step_limit_method_count += 1,
        ExecutionExit::Fault => scan.fault_method_count += 1,
    }
}

pub(crate) fn record_structural_boundary_sample(
    scan: &mut CodexVmExecScan,
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    result: &ExecutionResult,
) {
    scan.structural_host_sample_boundary_class = loaded.class.class_name.clone();
    scan.structural_host_sample_boundary_method = method.name.clone();
    scan.structural_host_sample_boundary_descriptor = method.descriptor.clone();
    scan.structural_host_sample_boundary_pc = result.pc;
    scan.structural_host_sample_boundary_opcode = result.opcode;
    scan.structural_host_sample_boundary_stack_depth = result.stack_depth;

    if let Some(reference) = boundary_member_reference(&loaded.class, method, result) {
        scan.structural_host_sample_boundary_target_class = reference.target_class;
        scan.structural_host_sample_boundary_target_name = reference.target_name;
        scan.structural_host_sample_boundary_target_descriptor = reference.target_descriptor;
    }
}

pub(crate) fn boundary_member_reference(
    class: &JavaClassFile,
    method: &JavaClassMethod,
    result: &ExecutionResult,
) -> Option<MemberRef> {
    let cp_index = read_u2(&method.code, result.pc + 1)?;
    let expected = match result.opcode {
        0xb2..=0xb5 => JavaConstantPoolTag::Fieldref,
        0xb9 => JavaConstantPoolTag::InterfaceMethodref,
        0xb6..=0xb8 => JavaConstantPoolTag::Methodref,
        _ => return None,
    };
    resolve_member_reference(class, cp_index, expected)
}

pub(crate) fn top_opcode_count(counts: &[usize; 256]) -> (u8, usize) {
    counts
        .iter()
        .copied()
        .enumerate()
        .max_by_key(|&(_, count)| count)
        .map_or((0, 0), |(opcode, count)| (opcode as u8, count))
}

pub(crate) fn classify_host_boundary(
    classes: &[LoadedClass],
    class_map: &HashMap<String, usize>,
    loaded: &LoadedClass,
    method: &JavaClassMethod,
    result: &ExecutionResult,
) -> BoundaryInfo {
    let opcode = result.opcode;
    let pc = result.pc;
    let mut info = BoundaryInfo::default();

    if (0xb2..=0xb5).contains(&opcode) {
        info.field = true;
        let Some(cp_index) = read_u2(&method.code, pc + 1) else {
            return info;
        };
        if let Some(reference) =
            resolve_member_reference(&loaded.class, cp_index, JavaConstantPoolTag::Fieldref)
        {
            info.resolved = find_field_in_hierarchy(
                classes,
                class_map,
                &reference.target_class,
                &reference.target_name,
                &reference.target_descriptor,
            )
            .is_some();
        }
        return info;
    }

    if (0xb6..=0xba).contains(&opcode) {
        info.invoke = true;
        if opcode == 0xba {
            info.resolved = true;
            return info;
        }
        let Some(cp_index) = read_u2(&method.code, pc + 1) else {
            return info;
        };
        let expected = if opcode == 0xb9 {
            JavaConstantPoolTag::InterfaceMethodref
        } else {
            JavaConstantPoolTag::Methodref
        };
        if let Some(reference) = resolve_member_reference(&loaded.class, cp_index, expected) {
            if let Some((target_class, target_method)) = find_method_in_hierarchy(
                classes,
                class_map,
                &reference.target_class,
                &reference.target_name,
                &reference.target_descriptor,
            ) {
                info.resolved = true;
                info.native_invoke = target_method.native_method;
                info.game_native_invoke = target_method.native_method && target_class.game_class;
                info.java_runtime_invoke = target_class.java_runtime_class;
                if target_method.native_method {
                    if let Some(descriptor) =
                        parse_codex_method_descriptor(&target_method.descriptor)
                    {
                        info.native_call_packable = true;
                        let required_values = descriptor.parameters.len()
                            + if target_method.static_method { 0 } else { 1 };
                        info.native_call_stack_ready = result.stack_depth >= required_values;
                        info.native_call_arg_slots = descriptor.parameter_slot_count
                            + if target_method.static_method { 0 } else { 1 };
                    }
                }
            }
        }
        return info;
    }

    if opcode == 0xc2 || opcode == 0xc3 {
        info.monitor = true;
        info.resolved = true;
        return info;
    }

    if (0xbb..=0xc1).contains(&opcode) || opcode == 0xc5 {
        info.allocation = true;
        info.resolved = match opcode {
            0xbc | 0xbe | 0xbf => true,
            0xbb | 0xbd | 0xc0 | 0xc1 | 0xc5 => read_u2(&method.code, pc + 1)
                .and_then(|cp_index| resolve_class_reference(&loaded.class, cp_index))
                .is_some_and(|class_name| {
                    class_name.starts_with('[') || class_map.contains_key(&class_name)
                }),
            _ => false,
        };
    }

    info
}
