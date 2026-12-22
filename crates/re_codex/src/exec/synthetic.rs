//! Tiny synthetic programs that exercise the interpreter without game data.

use super::*;

pub fn execute_synthetic_int_arithmetic() -> ExecutionResult {
    let method = JavaClassMethod {
        access_flags: 0,
        name: "syntheticAdd".to_owned(),
        descriptor: "()I".to_owned(),
        attribute_count: 0,
        static_method: true,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack: 2,
        max_locals: 0,
        code_size: 4,
        code: vec![0x05, 0x06, 0x60, 0xac],
        exception_table: Vec::new(),
        code_attribute_count: 0,
    };
    execute_code(None, &method, &[])
}

pub fn execute_synthetic_branch() -> ExecutionResult {
    let method = JavaClassMethod {
        access_flags: 0,
        name: "syntheticBranch".to_owned(),
        descriptor: "()I".to_owned(),
        attribute_count: 0,
        static_method: true,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack: 1,
        max_locals: 0,
        code_size: 8,
        code: vec![0x03, 0x99, 0x00, 0x05, 0x04, 0xac, 0x06, 0xac],
        exception_table: Vec::new(),
        code_attribute_count: 0,
    };
    execute_code(None, &method, &[])
}

pub fn execute_synthetic_float_conversion() -> ExecutionResult {
    let method = JavaClassMethod {
        access_flags: 0,
        name: "syntheticFloatConversion".to_owned(),
        descriptor: "()I".to_owned(),
        attribute_count: 0,
        static_method: true,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack: 2,
        max_locals: 0,
        code_size: 6,
        code: vec![0x08, 0x86, 0x0c, 0x6a, 0x8b, 0xac],
        exception_table: Vec::new(),
        code_attribute_count: 0,
    };
    execute_code(None, &method, &[])
}

pub fn execute_synthetic_array() -> ExecutionResult {
    let method = JavaClassMethod {
        access_flags: 0,
        name: "syntheticArray".to_owned(),
        descriptor: "()I".to_owned(),
        attribute_count: 0,
        static_method: true,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack: 4,
        max_locals: 1,
        code_size: 13,
        code: vec![
            0x05, 0xbc, 0x0a, 0x4b, 0x2a, 0x03, 0x10, 0x2a, 0x4f, 0x2a, 0x03, 0x2e, 0xac,
        ],
        exception_table: Vec::new(),
        code_attribute_count: 0,
    };
    execute_code(None, &method, &[])
}
