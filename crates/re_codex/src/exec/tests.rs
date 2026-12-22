use super::*;
use crate::abi::*;
use re_formats::*;
use std::collections::BTreeMap;
use std::sync::Arc;

fn method(code: &[u8], descriptor: &str, max_stack: u16, max_locals: u16) -> JavaClassMethod {
    JavaClassMethod {
        access_flags: 0,
        name: "test".to_owned(),
        descriptor: descriptor.to_owned(),
        attribute_count: 0,
        static_method: true,
        native_method: false,
        abstract_method: false,
        constructor: false,
        class_initializer: false,
        has_code: true,
        max_stack,
        max_locals,
        code_size: code.len() as u32,
        code: code.to_vec(),
        exception_table_count: 0,
        code_attribute_count: 0,
    }
}

fn class_with_int_constant(value: i32) -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 2,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Integer as u8,
                data: value as u32 as u64,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: Vec::new(),
        class_attribute_count: 0,
    }
}

fn class_with_field_roundtrip_method() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 11,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "x".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Fieldref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: vec![JavaClassField {
            access_flags: 0,
            name: "x".to_owned(),
            descriptor: "I".to_owned(),
            attribute_count: 0,
            static_field: false,
        }],
        methods: vec![JavaClassMethod {
            access_flags: 0x0001,
            name: "FieldRoundtrip".to_owned(),
            descriptor: "()I".to_owned(),
            attribute_count: 0,
            static_method: false,
            native_method: false,
            abstract_method: false,
            constructor: false,
            class_initializer: false,
            has_code: true,
            max_stack: 2,
            max_locals: 1,
            code_size: 10,
            code: vec![0x2a, 0x08, 0xb5, 0x00, 0x06, 0x2a, 0xb4, 0x00, 0x06, 0xac],
            exception_table_count: 0,
            code_attribute_count: 0,
        }],
        class_attribute_count: 0,
    }
}

fn class_with_noop_constructor_call() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 7,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "<init>".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "()V".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 8,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "java/lang/Object".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 7,
                index2: 9,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![
            JavaClassMethod {
                access_flags: 0x0001,
                name: "<init>".to_owned(),
                descriptor: "()V".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: true,
                class_initializer: false,
                has_code: true,
                max_stack: 1,
                max_locals: 1,
                code_size: 5,
                code: vec![0x2a, 0xb7, 0x00, 0x0a, 0xb1],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0009,
                name: "Make".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: true,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 1,
                code_size: 11,
                code: vec![
                    0xbb, 0x00, 0x01, 0x59, 0xb7, 0x00, 0x06, 0x4b, 0x10, 0x09, 0xac,
                ],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
        ],
        class_attribute_count: 0,
    }
}

fn class_with_field_getter_call() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 18,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "x".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Fieldref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 8,
                index2: 9,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "GetX".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "()I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 7,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 12,
                index2: 13,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "SetX".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "(I)V".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 11,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 16,
                index2: 9,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "GetXThroughHelper".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 15,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: vec![JavaClassField {
            access_flags: 0,
            name: "x".to_owned(),
            descriptor: "I".to_owned(),
            attribute_count: 0,
            static_field: false,
        }],
        methods: vec![
            JavaClassMethod {
                access_flags: 0x0001,
                name: "GetX".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 1,
                max_locals: 1,
                code_size: 5,
                code: vec![0x2a, 0xb4, 0x00, 0x06, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0001,
                name: "FieldViaGetter".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 1,
                code_size: 10,
                code: vec![0x2a, 0x08, 0xb5, 0x00, 0x06, 0x2a, 0xb6, 0x00, 0x0a, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0001,
                name: "SetX".to_owned(),
                descriptor: "(I)V".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 2,
                code_size: 6,
                code: vec![0x2a, 0x1b, 0xb5, 0x00, 0x06, 0xb1],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0001,
                name: "FieldViaSetter".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 1,
                code_size: 11,
                code: vec![
                    0x2a, 0x10, 0x09, 0xb6, 0x00, 0x0e, 0x2a, 0xb4, 0x00, 0x06, 0xac,
                ],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0001,
                name: "GetXThroughHelper".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 1,
                max_locals: 1,
                code_size: 5,
                code: vec![0x2a, 0xb6, 0x00, 0x0a, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0001,
                name: "FieldViaNestedGetter".to_owned(),
                descriptor: "()I".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 1,
                code_size: 10,
                code: vec![0x2a, 0x08, 0xb5, 0x00, 0x06, 0x2a, 0xb6, 0x00, 0x11, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
        ],
        class_attribute_count: 0,
    }
}

fn class_with_static_field_calls() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 15,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "s".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Fieldref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 8,
                index2: 9,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "SetS".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "(I)V".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 7,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 12,
                index2: 13,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "GetS".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "()I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 11,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: vec![JavaClassField {
            access_flags: 0x0008,
            name: "s".to_owned(),
            descriptor: "I".to_owned(),
            attribute_count: 0,
            static_field: true,
        }],
        methods: vec![
            JavaClassMethod {
                access_flags: 0x0009,
                name: "SetS".to_owned(),
                descriptor: "(I)V".to_owned(),
                attribute_count: 0,
                static_method: true,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 1,
                max_locals: 1,
                code_size: 5,
                code: vec![0x1a, 0xb3, 0x00, 0x06, 0xb1],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0009,
                name: "GetS".to_owned(),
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
                code_size: 4,
                code: vec![0xb2, 0x00, 0x06, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0009,
                name: "StaticRoundtrip".to_owned(),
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
                code_size: 9,
                code: vec![0x10, 0x0b, 0xb8, 0x00, 0x0a, 0xb8, 0x00, 0x0e, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
        ],
        class_attribute_count: 0,
    }
}

fn class_with_default_array_field_read() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 7,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "velocity".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "[F".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Fieldref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: vec![JavaClassField {
            access_flags: 0,
            name: "velocity".to_owned(),
            descriptor: "[F".to_owned(),
            attribute_count: 0,
            static_field: false,
        }],
        methods: vec![JavaClassMethod {
            access_flags: 0x0001,
            name: "ReadVelocityX".to_owned(),
            descriptor: "()F".to_owned(),
            attribute_count: 0,
            static_method: false,
            native_method: false,
            abstract_method: false,
            constructor: false,
            class_initializer: false,
            has_code: true,
            max_stack: 2,
            max_locals: 1,
            code_size: 7,
            code: vec![0x2a, 0xb4, 0x00, 0x06, 0x03, 0x30, 0xae],
            exception_table_count: 0,
            code_attribute_count: 0,
        }],
        class_attribute_count: 0,
    }
}

fn class_with_math_random_call() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 9,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 4,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "java/lang/Math".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 6,
                index2: 7,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "random".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "()D".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 3,
                index2: 5,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![JavaClassMethod {
            access_flags: 0x0009,
            name: "Rand".to_owned(),
            descriptor: "()D".to_owned(),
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
            code: vec![0xb8, 0x00, 0x08, 0xaf],
            exception_table_count: 0,
            code_attribute_count: 0,
        }],
        class_attribute_count: 0,
    }
}

fn class_with_switch_inline_target() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Test.class".to_owned(),
        class_name: "Test".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 7,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "Test".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "SwitchWithNew".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "(I)I".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![
            JavaClassMethod {
                access_flags: 0x0009,
                name: "SwitchWithNew".to_owned(),
                descriptor: "(I)I".to_owned(),
                attribute_count: 0,
                static_method: true,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 1,
                code_size: 30,
                code: vec![
                    0x1a, 0xab, 0x00, 0x00, 0x00, 0x00, 0x00, 0x16, 0x00, 0x00, 0x00, 0x01, 0x00,
                    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x13, 0x10, 0x07, 0xac, 0xbb, 0x00, 0x01,
                    0x57, 0x10, 0x09, 0xac,
                ],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
            JavaClassMethod {
                access_flags: 0x0009,
                name: "CallSwitch".to_owned(),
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
                code_size: 5,
                code: vec![0x04, 0xb8, 0x00, 0x06, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            },
        ],
        class_attribute_count: 0,
    }
}

fn load_class() -> LoadedClass {
    LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: JavaClassFile {
            relative_path: "CodexQuest.class".to_owned(),
            class_name: "CodexQuest".to_owned(),
            super_class_name: "java/lang/Object".to_owned(),
            minor_version: 0,
            major_version: 46,
            access_flags: 0,
            constant_pool_count: 1,
            constant_pool: vec![JavaConstantPoolEntry::default()],
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: vec![JavaClassMethod {
                access_flags: 0x0109,
                name: "Load".to_owned(),
                descriptor: "(Ljava/lang/String;)I".to_owned(),
                attribute_count: 0,
                static_method: true,
                native_method: true,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: false,
                max_stack: 0,
                max_locals: 0,
                code_size: 0,
                code: Vec::new(),
                exception_table_count: 0,
                code_attribute_count: 0,
            }],
            class_attribute_count: 0,
        },
    }
}

fn caller_class() -> LoadedClass {
    LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: JavaClassFile {
            relative_path: "Caller.class".to_owned(),
            class_name: "Caller".to_owned(),
            super_class_name: "java/lang/Object".to_owned(),
            minor_version: 0,
            major_version: 46,
            access_flags: 0,
            constant_pool_count: 7,
            constant_pool: vec![
                JavaConstantPoolEntry::default(),
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::Class as u8,
                    index1: 2,
                    ..Default::default()
                },
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::Utf8 as u8,
                    utf8: "CodexQuest".to_owned(),
                    ..Default::default()
                },
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::NameAndType as u8,
                    index1: 4,
                    index2: 5,
                    ..Default::default()
                },
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::Utf8 as u8,
                    utf8: "Load".to_owned(),
                    ..Default::default()
                },
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::Utf8 as u8,
                    utf8: "(Ljava/lang/String;)I".to_owned(),
                    ..Default::default()
                },
                JavaConstantPoolEntry {
                    tag: JavaConstantPoolTag::Methodref as u8,
                    index1: 1,
                    index2: 3,
                    ..Default::default()
                },
            ],
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: vec![JavaClassMethod {
                access_flags: 0x0009,
                name: "CallLoad".to_owned(),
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
                code_size: 5,
                code: vec![0x01, 0xb8, 0x00, 0x06, 0xac],
                exception_table_count: 0,
                code_attribute_count: 0,
            }],
            class_attribute_count: 0,
        },
    }
}

fn console_print_nls_caller_class() -> JavaClassFile {
    JavaClassFile {
        relative_path: "Caller.class".to_owned(),
        class_name: "Caller".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: 9,
        constant_pool: vec![
            JavaConstantPoolEntry::default(),
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Class as u8,
                index1: 2,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "CodexConsole".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::NameAndType as u8,
                index1: 4,
                index2: 5,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "PrintNLS".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "(IILjava/lang/String;)V".to_owned(),
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Methodref as u8,
                index1: 1,
                index2: 3,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::String as u8,
                index1: 8,
                ..Default::default()
            },
            JavaConstantPoolEntry {
                tag: JavaConstantPoolTag::Utf8 as u8,
                utf8: "GEN_DOORLOCKED".to_owned(),
                ..Default::default()
            },
        ],
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![JavaClassMethod {
            access_flags: 0x0009,
            name: "CallPrintNls".to_owned(),
            descriptor: "()V".to_owned(),
            attribute_count: 0,
            static_method: true,
            native_method: false,
            abstract_method: false,
            constructor: false,
            class_initializer: false,
            has_code: true,
            max_stack: 3,
            max_locals: 0,
            code_size: 10,
            code: vec![0x11, 0x00, 0xc8, 0x03, 0x12, 0x07, 0xb8, 0x00, 0x06, 0xb1],
            exception_table_count: 0,
            code_attribute_count: 0,
        }],
        class_attribute_count: 0,
    }
}

#[derive(Default)]
struct TestNativeHost {
    pub(crate) calls: usize,
}

impl CodexHost for TestNativeHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        self.calls += 1;
        assert_eq!(call.class_name, "CodexQuest");
        assert_eq!(call.method_name, "Load");
        assert_eq!(call.descriptor, "(Ljava/lang/String;)I");
        assert!(call.static_method);
        assert_eq!(call.args, &[CodexHostValue::Null]);
        CodexNativeOutcome::Returned(CodexHostValue::Int(7))
    }
}

#[derive(Default)]
struct TestConsoleHost {
    pub(crate) calls: Vec<(String, String, String, bool, Vec<CodexHostValue>)>,
}

impl CodexHost for TestConsoleHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        self.calls.push((
            call.class_name.to_owned(),
            call.method_name.to_owned(),
            call.descriptor.to_owned(),
            call.static_method,
            call.args.to_vec(),
        ));
        CodexNativeOutcome::Returned(CodexHostValue::Void)
    }
}

#[test]
fn add_to_inventory_runs_pickup_gate_before_mutation() {
    #[derive(Default)]
    struct InventoryHost {
        native_calls: usize,
        callback_class: &'static str,
    }

    impl CodexHost for InventoryHost {
        fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
            assert_eq!(call.class_name, "CodexActor");
            assert_eq!(call.method_name, "AddToActorInventory");
            assert_eq!(call.descriptor, "(I)Z");
            assert_eq!(
                call.args,
                &[CodexHostValue::Int(22), CodexHostValue::Int(30)]
            );
            self.native_calls += 1;
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        }

        fn script_callback_targets_for_thing(
            &self,
            thing_guid: i32,
            callback_name: &str,
        ) -> Vec<crate::abi::ScriptCallbackTarget> {
            assert_eq!(thing_guid, 30);
            if callback_name != "pickup" {
                return Vec::new();
            }
            vec![crate::abi::ScriptCallbackTarget {
                script_guid: 2,
                class_name: self.callback_class.to_owned(),
                capture_id: 17,
            }]
        }
    }

    fn pickup_callback_class(name: &str, accepted: bool) -> LoadedClass {
        LoadedClass {
            game_class: true,
            java_runtime_class: false,
            class: JavaClassFile {
                relative_path: format!("{name}.class"),
                class_name: name.to_owned(),
                super_class_name: "java/lang/Object".to_owned(),
                minor_version: 0,
                major_version: 46,
                access_flags: 0,
                constant_pool_count: 1,
                constant_pool: vec![JavaConstantPoolEntry::default()],
                interfaces: Vec::new(),
                fields: Vec::new(),
                methods: vec![JavaClassMethod {
                    access_flags: 0x0001,
                    name: "pickup".to_owned(),
                    descriptor: "(III)Z".to_owned(),
                    attribute_count: 0,
                    static_method: false,
                    native_method: false,
                    abstract_method: false,
                    constructor: false,
                    class_initializer: false,
                    has_code: true,
                    max_stack: 1,
                    max_locals: 4,
                    code_size: 2,
                    code: vec![if accepted { 0x04 } else { 0x03 }, 0xac],
                    exception_table_count: 0,
                    code_attribute_count: 0,
                }],
                class_attribute_count: 0,
            },
        }
    }

    for (callback_class, accepted) in [("PickupVeto", false), ("PickupAccept", true)] {
        let classes = vec![pickup_callback_class(callback_class, accepted)];
        let class_map = build_class_map(&classes);
        let mut host = InventoryHost {
            native_calls: 0,
            callback_class,
        };
        let mut context = NativeHostContext {
            classes: &classes,
            class_map: &class_map,
            host: &mut host,
        };
        let mut frame = VmFrame {
            locals: Vec::new(),
            stack: Vec::new(),
            heap: Vec::new(),
            objects: BTreeMap::new(),
            static_fields: BTreeMap::new(),
            next_object_id: 3,
            pc: 0,
            steps: 0,
            native_stub_invokes: 0,
            max_steps: 1_000,
        };
        let outcome = execute_codex_actor_add_to_inventory(
            &mut context,
            &mut frame,
            &[CodexHostValue::Int(22), CodexHostValue::Int(30)],
            0,
        );

        assert_eq!(
            outcome,
            Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(
                accepted
            )))
        );
        assert_eq!(host.native_calls, usize::from(accepted));
    }
}

#[test]
fn remove_worn_item_runs_unworn_gates_before_mutation() {
    struct RemoveHost {
        native_calls: usize,
        item_class: &'static str,
        actor_class: &'static str,
    }

    impl CodexHost for RemoveHost {
        fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
            assert_eq!(call.class_name, "CodexItem");
            assert_eq!(call.method_name, "RemoveItemFromInventory");
            assert_eq!(call.descriptor, "()I");
            assert_eq!(call.args, &[CodexHostValue::Int(30)]);
            self.native_calls += 1;
            CodexNativeOutcome::Returned(CodexHostValue::Int(22))
        }

        fn item_inventory_removal_context(&self, item_guid: i32) -> Option<(i32, bool, bool)> {
            assert_eq!(item_guid, 30);
            Some((22, true, false))
        }

        fn script_callback_targets_for_thing(
            &self,
            thing_guid: i32,
            callback_name: &str,
        ) -> Vec<crate::abi::ScriptCallbackTarget> {
            let class_name = match (thing_guid, callback_name) {
                (30, "unworn") => self.item_class,
                (22, "actorunworn") => self.actor_class,
                _ => return Vec::new(),
            };
            vec![crate::abi::ScriptCallbackTarget {
                script_guid: if thing_guid == 30 { 2 } else { 3 },
                class_name: class_name.to_owned(),
                capture_id: 17,
            }]
        }
    }

    fn bool_callback_class(name: &str, method_name: &str, accepted: bool) -> LoadedClass {
        LoadedClass {
            game_class: true,
            java_runtime_class: false,
            class: JavaClassFile {
                relative_path: format!("{name}.class"),
                class_name: name.to_owned(),
                super_class_name: "java/lang/Object".to_owned(),
                minor_version: 0,
                major_version: 46,
                access_flags: 0,
                constant_pool_count: 1,
                constant_pool: vec![JavaConstantPoolEntry::default()],
                interfaces: Vec::new(),
                fields: Vec::new(),
                methods: vec![JavaClassMethod {
                    access_flags: 0x0001,
                    name: method_name.to_owned(),
                    descriptor: "(III)Z".to_owned(),
                    attribute_count: 0,
                    static_method: false,
                    native_method: false,
                    abstract_method: false,
                    constructor: false,
                    class_initializer: false,
                    has_code: true,
                    max_stack: 1,
                    max_locals: 4,
                    code_size: 2,
                    code: vec![if accepted { 0x04 } else { 0x03 }, 0xac],
                    exception_table_count: 0,
                    code_attribute_count: 0,
                }],
                class_attribute_count: 0,
            },
        }
    }

    for (item_accepted, actor_accepted, native_calls) in
        [(false, true, 0), (true, false, 0), (true, true, 1)]
    {
        let item_class = if item_accepted {
            "ItemAccept"
        } else {
            "ItemVeto"
        };
        let actor_class = if actor_accepted {
            "ActorAccept"
        } else {
            "ActorVeto"
        };
        let classes = vec![
            bool_callback_class(item_class, "unworn", item_accepted),
            bool_callback_class(actor_class, "actorunworn", actor_accepted),
        ];
        let class_map = build_class_map(&classes);
        let mut host = RemoveHost {
            native_calls: 0,
            item_class,
            actor_class,
        };
        let mut context = NativeHostContext {
            classes: &classes,
            class_map: &class_map,
            host: &mut host,
        };
        let mut frame = VmFrame {
            locals: Vec::new(),
            stack: Vec::new(),
            heap: Vec::new(),
            objects: BTreeMap::new(),
            static_fields: BTreeMap::new(),
            next_object_id: 4,
            pc: 0,
            steps: 0,
            native_stub_invokes: 0,
            max_steps: 1_000,
        };

        let outcome = execute_codex_item_remove_from_inventory(
            &mut context,
            &mut frame,
            &[CodexHostValue::Int(30)],
            0,
        );
        assert_eq!(
            outcome,
            Some(CodexNativeOutcome::Returned(CodexHostValue::Int(
                if native_calls == 1 { 22 } else { 0 }
            )))
        );
        assert_eq!(host.native_calls, native_calls);
    }
}

#[test]
fn remove_worn_item_guards_run_before_unworn_callbacks() {
    struct BlockedRemoveHost;

    impl CodexHost for BlockedRemoveHost {
        fn call_native(&mut self, _call: CodexNativeCall<'_>) -> CodexNativeOutcome {
            panic!("host mutation must not run after the pre-callback inventory guard")
        }

        fn item_inventory_removal_context(&self, item_guid: i32) -> Option<(i32, bool, bool)> {
            assert_eq!(item_guid, 30);
            Some((22, true, true))
        }

        fn script_callback_targets_for_thing(
            &self,
            _thing_guid: i32,
            _callback_name: &str,
        ) -> Vec<crate::abi::ScriptCallbackTarget> {
            panic!("unworn callbacks must not run when the inventory guard rejects first")
        }
    }

    let classes = Vec::new();
    let class_map = build_class_map(&classes);
    let mut host = BlockedRemoveHost;
    let mut context = NativeHostContext {
        classes: &classes,
        class_map: &class_map,
        host: &mut host,
    };
    let mut frame = VmFrame {
        locals: Vec::new(),
        stack: Vec::new(),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 1,
        pc: 0,
        steps: 0,
        native_stub_invokes: 0,
        max_steps: 1_000,
    };

    assert_eq!(
        execute_codex_item_remove_from_inventory(
            &mut context,
            &mut frame,
            &[CodexHostValue::Int(30)],
            0,
        ),
        Some(CodexNativeOutcome::Returned(CodexHostValue::Int(0)))
    );
}

#[test]
fn damage_actor_runs_damaged_filter_before_applying_health() {
    #[derive(Default)]
    struct DamageHost {
        health: f32,
        applied_damage: Option<f32>,
    }

    impl CodexHost for DamageHost {
        fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
            assert_eq!(call.class_name, "CodexActor");
            assert_eq!(call.method_name, "DamageActor");
            let damage = f32::from_bits(host_value_to_float_bits(call.args[1]).unwrap());
            self.applied_damage = Some(damage);
            self.health -= damage;
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        }

        fn script_callback_targets_for_thing(
            &self,
            thing_guid: i32,
            callback_name: &str,
        ) -> Vec<crate::abi::ScriptCallbackTarget> {
            assert_eq!(thing_guid, 22);
            if callback_name == "damaged" {
                vec![crate::abi::ScriptCallbackTarget {
                    script_guid: 2,
                    class_name: "DamageFilter".to_owned(),
                    capture_id: 0,
                }]
            } else {
                Vec::new()
            }
        }

        fn actor_damage_blocked(&self, actor_guid: i32, damage_type: i32) -> Option<bool> {
            assert_eq!(actor_guid, 22);
            assert_eq!(damage_type, 0);
            Some(false)
        }

        fn actor_damage_soak_roll(
            &mut self,
            actor_guid: i32,
            damage_type: i32,
        ) -> Option<Option<f32>> {
            assert_eq!(actor_guid, 22);
            assert_eq!(damage_type, 0);
            Some(None)
        }
    }

    let callback_class = LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: JavaClassFile {
            relative_path: "DamageFilter.class".to_owned(),
            class_name: "DamageFilter".to_owned(),
            super_class_name: "java/lang/Object".to_owned(),
            minor_version: 0,
            major_version: 46,
            access_flags: 0,
            constant_pool_count: 1,
            constant_pool: vec![JavaConstantPoolEntry::default()],
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: vec![JavaClassMethod {
                access_flags: 0x0001,
                name: "damaged".to_owned(),
                descriptor: "(IIFII)F".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 6,
                code_size: 6,
                code: vec![0x25, 0x10, 0x0a, 0x86, 0x66, 0xae],
                exception_table_count: 0,
                code_attribute_count: 0,
            }],
            class_attribute_count: 0,
        },
    };
    let classes = vec![callback_class];
    let class_map = build_class_map(&classes);
    let mut host = DamageHost {
        health: 100.0,
        applied_damage: None,
    };
    let mut context = NativeHostContext {
        classes: &classes,
        class_map: &class_map,
        host: &mut host,
    };
    let mut frame = VmFrame {
        locals: Vec::new(),
        stack: Vec::new(),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 3,
        pc: 0,
        steps: 0,
        native_stub_invokes: 0,
        max_steps: 1_000,
    };
    let outcome = execute_codex_actor_damage(
        &mut context,
        &mut frame,
        &[
            CodexHostValue::Int(22),
            CodexHostValue::FloatBits(25.0f32.to_bits()),
            CodexHostValue::Int(0),
            CodexHostValue::Int(7),
        ],
        0,
    );

    assert_eq!(
        outcome,
        Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(true)))
    );
    assert_eq!(host.applied_damage, Some(15.0));
    assert_eq!(host.health, 85.0);
}

#[test]
fn damage_actor_runs_soaked_filter_before_applying_health() {
    struct SoakHost {
        health: f32,
        applied_damage: Option<f32>,
        random_calls: usize,
    }

    impl CodexHost for SoakHost {
        fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
            assert_eq!(call.class_name, "CodexActor");
            assert_eq!(call.method_name, "DamageActor");
            let damage = f32::from_bits(host_value_to_float_bits(call.args[1]).unwrap());
            self.applied_damage = Some(damage);
            self.health -= damage;
            CodexNativeOutcome::Returned(CodexHostValue::Boolean(true))
        }

        fn script_callback_targets_for_thing(
            &self,
            thing_guid: i32,
            callback_name: &str,
        ) -> Vec<crate::abi::ScriptCallbackTarget> {
            assert_eq!(thing_guid, 22);
            if callback_name == "soaked" {
                vec![crate::abi::ScriptCallbackTarget {
                    script_guid: 2,
                    class_name: "SoakFilter".to_owned(),
                    capture_id: 0,
                }]
            } else {
                Vec::new()
            }
        }

        fn actor_damage_blocked(&self, actor_guid: i32, damage_type: i32) -> Option<bool> {
            assert_eq!(actor_guid, 22);
            assert_eq!(damage_type, 0);
            Some(false)
        }

        fn actor_damage_soak_roll(
            &mut self,
            actor_guid: i32,
            damage_type: i32,
        ) -> Option<Option<f32>> {
            assert_eq!(actor_guid, 22);
            assert_eq!(damage_type, 0);
            let primary_roll = self.next_random()?;
            let fortitude_roll = self.next_random()?;
            Some(Some(primary_roll * 10.0 + fortitude_roll * 0.0))
        }
    }

    impl SoakHost {
        fn next_random(&mut self) -> Option<f32> {
            let value = match self.random_calls {
                0 => 0.5,
                1 => 0.0,
                _ => panic!("unexpected extra RNG draw"),
            };
            self.random_calls += 1;
            Some(value)
        }
    }

    let callback_class = LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: JavaClassFile {
            relative_path: "SoakFilter.class".to_owned(),
            class_name: "SoakFilter".to_owned(),
            super_class_name: "java/lang/Object".to_owned(),
            minor_version: 0,
            major_version: 46,
            access_flags: 0,
            constant_pool_count: 1,
            constant_pool: vec![JavaConstantPoolEntry::default()],
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: vec![JavaClassMethod {
                access_flags: 0x0001,
                name: "soaked".to_owned(),
                descriptor: "(IIFIFI)F".to_owned(),
                attribute_count: 0,
                static_method: false,
                native_method: false,
                abstract_method: false,
                constructor: false,
                class_initializer: false,
                has_code: true,
                max_stack: 2,
                max_locals: 7,
                code_size: 6,
                code: vec![0x17, 0x05, 0x05, 0x86, 0x66, 0xae],
                exception_table_count: 0,
                code_attribute_count: 0,
            }],
            class_attribute_count: 0,
        },
    };
    let classes = vec![callback_class];
    let class_map = build_class_map(&classes);
    let mut host = SoakHost {
        health: 100.0,
        applied_damage: None,
        random_calls: 0,
    };
    let mut context = NativeHostContext {
        classes: &classes,
        class_map: &class_map,
        host: &mut host,
    };
    let mut frame = VmFrame {
        locals: Vec::new(),
        stack: Vec::new(),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 3,
        pc: 0,
        steps: 0,
        native_stub_invokes: 0,
        max_steps: 1_000,
    };
    let outcome = execute_codex_actor_damage(
        &mut context,
        &mut frame,
        &[
            CodexHostValue::Int(22),
            CodexHostValue::FloatBits(20.0f32.to_bits()),
            CodexHostValue::Int(0),
            CodexHostValue::Int(7),
        ],
        0,
    );

    assert_eq!(
        outcome,
        Some(CodexNativeOutcome::Returned(CodexHostValue::Boolean(true)))
    );
    assert_eq!(host.random_calls, 2);
    assert_eq!(host.applied_damage, Some(17.0));
    assert_eq!(host.health, 83.0);
}

#[test]
fn executes_void_return() {
    let result = execute_code(None, &method(&[0xb1], "()V", 0, 0), &[]);
    assert_eq!(result.exit, ExecutionExit::ReturnedVoid);
    assert_eq!(result.steps, 1);
}

#[test]
fn executes_int_arithmetic_return() {
    let result = execute_code(None, &method(&[0x05, 0x06, 0x60, 0xac], "()I", 2, 0), &[]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.steps, 4);
}

#[test]
fn executes_ldc_int_return() {
    let class = class_with_int_constant(42);
    let result = execute_code(Some(&class), &method(&[0x12, 0x01, 0xac], "()I", 1, 0), &[]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
}

#[test]
fn executes_conditional_branch_return() {
    let result = execute_code(
        None,
        &method(
            &[0x03, 0x99, 0x00, 0x05, 0x04, 0xac, 0x06, 0xac],
            "()I",
            1,
            0,
        ),
        &[],
    );
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.pc, 7);
}

#[test]
fn executes_float_conversion_return() {
    let result = execute_synthetic_float_conversion();
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
}

#[test]
fn executes_array_load_store_return() {
    let result = execute_synthetic_array();
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
}

#[test]
fn reads_null_reference_array_symbolically() {
    let result = execute_code(
        None,
        &method(&[0x01, 0x03, 0x32, 0xb0], "()Ljava/lang/String;", 2, 0),
        &[],
    );
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Unknown));
}

#[test]
fn executes_instance_field_roundtrip() {
    let class = class_with_field_roundtrip_method();
    let result = execute_method_with_structural_members(&class, &class.methods[0]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.steps, 6);
}

#[test]
fn executes_noop_constructor_invoke() {
    let class = class_with_noop_constructor_call();
    let result = execute_method_with_structural_members(&class, &class.methods[1]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.steps, 6);
}

#[test]
fn executes_read_only_getter_invoke() {
    let class = class_with_field_getter_call();
    let result = execute_method_with_structural_members(&class, &class.methods[1]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Int(5)));
}

#[test]
fn records_swallowed_codex_console_print_nls() {
    let class = console_print_nls_caller_class();
    let classes = vec![LoadedClass {
        class: class.clone(),
        game_class: true,
        java_runtime_class: false,
    }];
    let class_map = build_class_map(&classes);
    let mut host = TestConsoleHost::default();
    let mut context = NativeHostContext {
        classes: &classes,
        class_map: &class_map,
        host: &mut host,
    };
    let result = execute_code_with_native_host_context(
        Some(&class),
        &class.methods[0],
        InitialState::default(),
        Some(&mut context),
        None,
        true,
        0,
    );

    assert_eq!(result.exit, ExecutionExit::ReturnedVoid);
    assert_eq!(
        host.calls,
        vec![(
            "CodexConsole".to_owned(),
            "PrintNLS".to_owned(),
            "(IILjava/lang/String;I)V".to_owned(),
            true,
            vec![
                CodexHostValue::Int(200),
                CodexHostValue::Int(0),
                CodexHostValue::Object(java_string_constant_handle("Caller", "GEN_DOORLOCKED")),
                CodexHostValue::Int(0x00ff_ffff),
            ],
        )]
    );
}

#[test]
fn propagates_inline_setter_field_state() {
    let class = class_with_field_getter_call();
    let result = execute_method_with_structural_members(&class, &class.methods[3]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Int(9)));
}

#[test]
fn executes_nested_inline_getter_chain() {
    let class = class_with_field_getter_call();
    let result = execute_method_with_structural_members(&class, &class.methods[5]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Int(5)));
}

#[test]
fn propagates_inline_static_field_state() {
    let class = class_with_static_field_calls();
    let result = execute_method_with_structural_members(&class, &class.methods[2]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Int(11)));
}

#[test]
fn reads_default_array_field_symbolically() {
    let class = class_with_default_array_field_read();
    let result = execute_method_with_structural_members(&class, &class.methods[0]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Float(0.0)));
}

#[test]
fn executes_structural_math_random() {
    let class = class_with_math_random_call();
    let result = execute_method_with_structural_members(&class, &class.methods[0]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Double(0.5)));
}

#[test]
fn inlines_switch_method_with_new_instruction() {
    let class = class_with_switch_inline_target();
    let result = execute_method_with_structural_members(&class, &class.methods[1]);
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.return_value, Some(VmValue::Int(7)));
}

#[test]
fn script_runtime_invokes_loaded_method() {
    let class = LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: class_with_switch_inline_target(),
    };
    let classes = vec![class];
    let class_map = build_class_map(&classes);
    let mut runtime = CodexScriptRuntime {
        classes: classes.into(),
        class_map: Arc::new(class_map),
        host: StubCodexHost::new(Default::default()),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 2,
    };
    let result = runtime
        .invoke("Test", "CallSwitch", "()I", &[])
        .expect("script method should resolve");
    assert_eq!(result.exit, CodexScriptExit::ReturnedValue);
    assert_eq!(result.return_value, Some(CodexHostValue::Int(7)));
    assert_eq!(runtime.class_count(), 1);
}

#[test]
fn script_runtime_persists_instance_fields() {
    let class = LoadedClass {
        game_class: true,
        java_runtime_class: false,
        class: class_with_field_getter_call(),
    };
    let classes = vec![class];
    let class_map = build_class_map(&classes);
    let mut runtime = CodexScriptRuntime {
        classes: classes.into(),
        class_map: Arc::new(class_map),
        host: StubCodexHost::new(Default::default()),
        heap: Vec::new(),
        objects: BTreeMap::new(),
        static_fields: BTreeMap::new(),
        next_object_id: 2,
    };
    let object = runtime.allocate_object_handle();
    let set_result = runtime
        .invoke_instance("Test", "SetX", "(I)V", object, &[CodexHostValue::Int(9)])
        .expect("setter should resolve");
    assert_eq!(set_result.exit, CodexScriptExit::ReturnedVoid);
    let get_result = runtime
        .invoke_instance("Test", "GetX", "()I", object, &[])
        .expect("getter should resolve");
    assert_eq!(get_result.exit, CodexScriptExit::ReturnedValue);
    assert_eq!(get_result.return_value, Some(CodexHostValue::Int(9)));
}

#[test]
fn a_class_gets_its_static_values_before_they_are_first_read() {
    let mut class = class_with_static_field_calls();
    let mut initializer = method(&[0x10, 0x07, 0xb3, 0x00, 0x06, 0xb1], "()V", 1, 0);
    initializer.name = "<clinit>".to_owned();
    initializer.static_method = true;
    initializer.class_initializer = true;
    class.methods.push(initializer);
    let mut runtime =
        CodexScriptRuntime::from_classes(vec![class], StubCodexHost::new(Default::default()));
    let mut get = || {
        let got = runtime.invoke("Test", "GetS", "()I", &[]).unwrap();
        got.return_value
    };
    assert_eq!(get(), Some(CodexHostValue::Int(7)));
    assert_eq!(get(), Some(CodexHostValue::Int(7)));
    // What a script puts there afterwards stays.
    let set = runtime.invoke("Test", "SetS", "(I)V", &[CodexHostValue::Int(9)]);
    assert_eq!(set.unwrap().exit, CodexScriptExit::ReturnedVoid);
    let got = runtime.invoke("Test", "GetS", "()I", &[]).unwrap();
    assert_eq!(got.return_value, Some(CodexHostValue::Int(9)));
}

#[test]
fn treats_inline_static_mismatch_as_boundary() {
    let class = class_with_field_getter_call();
    let caller = method(&[0xb8, 0x00, 0x0a, 0xac], "()I", 1, 0);
    let result = execute_method_with_structural_members(&class, &caller);
    assert_eq!(result.exit, ExecutionExit::NeedsHostBoundary);
    assert_eq!(result.pc, 0);
    assert_eq!(result.opcode, 0xb8);
}

#[test]
fn treats_inline_argument_underflow_as_boundary() {
    let class = class_with_static_field_calls();
    let caller = method(&[0xb8, 0x00, 0x0a, 0xb1], "()V", 0, 0);
    let result = execute_method_with_structural_members(&class, &caller);
    assert_eq!(result.exit, ExecutionExit::NeedsHostBoundary);
    assert_eq!(result.pc, 0);
    assert_eq!(result.opcode, 0xb8);
}

#[test]
fn stops_at_host_boundary() {
    let result = execute_code(None, &method(&[0xb8, 0x00, 0x01], "()V", 0, 0), &[]);
    assert_eq!(result.exit, ExecutionExit::NeedsHostBoundary);
    assert_eq!(result.pc, 0);
    assert_eq!(result.opcode, 0xb8);
}

#[test]
fn native_stub_invoke_continues_to_return() {
    let caller = caller_class();
    let loaded_class = load_class();
    let classes = vec![caller.clone(), loaded_class];
    let class_map = build_class_map(&classes);
    let mut host = TestNativeHost::default();
    let result = execute_method_with_native_host(
        &classes,
        &class_map,
        &caller,
        &caller.class.methods[0],
        &mut host,
    );
    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    assert_eq!(result.native_stub_invokes, 1);
    assert_eq!(host.calls, 1);
}

fn string_building_caller_class() -> JavaClassFile {
    let utf8 = |value: &str| JavaConstantPoolEntry {
        tag: JavaConstantPoolTag::Utf8 as u8,
        utf8: value.to_owned(),
        ..Default::default()
    };
    let entry = |tag: JavaConstantPoolTag, index1: u16, index2: u16| JavaConstantPoolEntry {
        tag: tag as u8,
        index1,
        index2,
        ..Default::default()
    };
    let constant_pool = vec![
        JavaConstantPoolEntry::default(),
        entry(JavaConstantPoolTag::Class, 2, 0),
        utf8("java/lang/StringBuffer"),
        entry(JavaConstantPoolTag::NameAndType, 4, 5),
        utf8("<init>"),
        utf8("()V"),
        entry(JavaConstantPoolTag::Methodref, 1, 3),
        entry(JavaConstantPoolTag::NameAndType, 8, 9),
        utf8("append"),
        utf8("(Ljava/lang/String;)Ljava/lang/StringBuffer;"),
        entry(JavaConstantPoolTag::Methodref, 1, 7),
        entry(JavaConstantPoolTag::NameAndType, 8, 12),
        utf8("(I)Ljava/lang/StringBuffer;"),
        entry(JavaConstantPoolTag::Methodref, 1, 11),
        entry(JavaConstantPoolTag::NameAndType, 15, 16),
        utf8("toString"),
        utf8("()Ljava/lang/String;"),
        entry(JavaConstantPoolTag::Methodref, 1, 14),
        entry(JavaConstantPoolTag::String, 19, 0),
        utf8("_L"),
    ];
    // name + "_L" + 7
    let code = vec![
        0xbb, 0x00, 0x01, // new StringBuffer
        0x59, // dup
        0xb7, 0x00, 0x06, // invokespecial <init>()V
        0x2a, // aload_0
        0xb6, 0x00, 0x0a, // append(String)
        0x12, 0x12, // ldc "_L"
        0xb6, 0x00, 0x0a, // append(String)
        0x10, 0x07, // bipush 7
        0xb6, 0x00, 0x0d, // append(int)
        0xb6, 0x00, 0x11, // toString()
        0xb0, // areturn
    ];
    JavaClassFile {
        relative_path: "Caller.class".to_owned(),
        class_name: "Caller".to_owned(),
        super_class_name: "java/lang/Object".to_owned(),
        minor_version: 0,
        major_version: 46,
        access_flags: 0,
        constant_pool_count: constant_pool.len() as u32,
        constant_pool,
        interfaces: Vec::new(),
        fields: Vec::new(),
        methods: vec![JavaClassMethod {
            access_flags: 0x0009,
            name: "Build".to_owned(),
            ..method(&code, "(Ljava/lang/String;)Ljava/lang/String;", 4, 1)
        }],
        class_attribute_count: 0,
    }
}

#[derive(Default)]
struct TestStringHost {
    strings: BTreeMap<u32, String>,
}

impl CodexHost for TestStringHost {
    fn call_native(&mut self, _call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        CodexNativeOutcome::Unimplemented
    }

    fn string_text(&self, handle: u32) -> Option<String> {
        self.strings.get(&handle).cloned()
    }

    fn intern_string(&mut self, value: String) -> Option<u32> {
        let handle = 1_000 + self.strings.len() as u32;
        self.strings.insert(handle, value);
        Some(handle)
    }
}

#[test]
fn string_concatenation_builds_a_string_natives_can_read() {
    let class = string_building_caller_class();
    let classes = vec![LoadedClass {
        class: class.clone(),
        game_class: true,
        java_runtime_class: false,
    }];
    let class_map = build_class_map(&classes);
    let mut host = TestStringHost::default();
    host.strings.insert(5, "CNVT_EXIT_DESC_1".to_owned());
    host.strings
        .insert(java_string_constant_handle("Caller", "_L"), "_L".to_owned());
    let mut context = NativeHostContext {
        classes: &classes,
        class_map: &class_map,
        host: &mut host,
    };
    let result = execute_code_with_native_host_context(
        Some(&class),
        &class.methods[0],
        InitialState {
            locals: vec![VmValue::Object(5)],
            ..InitialState::default()
        },
        Some(&mut context),
        None,
        true,
        0,
    );

    assert_eq!(result.exit, ExecutionExit::ReturnedValue);
    let Some(VmValue::Object(handle)) = result.return_value else {
        panic!("expected a string, got {:?}", result.return_value);
    };
    assert_eq!(
        host.string_text(handle).as_deref(),
        Some("CNVT_EXIT_DESC_1_L7")
    );
}

#[test]
fn numbers_are_written_as_java_writes_them() {
    let text = |value: f32| java_decimal_text(f64::from(value), &format!("{value:e}"));
    let written = [
        2.0, -0.5, 37.25, 0.1, 100.0, 0.001, 0.0001, 1.0e7, 1.5e10, 0.0,
    ]
    .map(text);
    let expected = [
        "2.0", "-0.5", "37.25", "0.1", "100.0", "0.001", "1.0E-4", "1.0E7", "1.5E10", "0.0",
    ];
    assert_eq!(written, expected);
    assert_eq!(text(f32::NAN), "NaN");
    assert_eq!(text(f32::NEG_INFINITY), "-Infinity");
}
