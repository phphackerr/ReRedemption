use thiserror::Error;

pub const JAVA_CLASS_MAGIC: u32 = 0xCAFEBABE;
pub const JAVA_ACC_STATIC: u16 = 0x0008;
pub const JAVA_ACC: u16 = 0x0100;
pub const JAVA_ACC_INTERFACE: u16 = 0x0200;
pub const JAVA_ACC_ABSTRACT: u16 = 0x0400;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum JavaClassError {
    #[error("invalid Java classfile")]
    InvalidClass,
    #[error("unsupported Java constant pool tag {0}")]
    UnsupportedConstantTag(u8),
    #[error("truncated Java classfile")]
    Truncated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum JavaConstantPoolTag {
    Utf8 = 1,
    Integer = 3,
    Float = 4,
    Long = 5,
    Double = 6,
    Class = 7,
    String = 8,
    Fieldref = 9,
    Methodref = 10,
    InterfaceMethodref = 11,
    NameAndType = 12,
    MethodHandle = 15,
    MethodType = 16,
    InvokeDynamic = 18,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JavaConstantPoolEntry {
    pub tag: u8,
    pub utf8: String,
    pub index1: u16,
    pub index2: u16,
    pub data: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaClassField {
    pub access_flags: u16,
    pub name: String,
    pub descriptor: String,
    pub attribute_count: u32,
    pub static_field: bool,
    /// The number the class gives an integer constant.
    pub constant_int: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaClassMethod {
    pub access_flags: u16,
    pub name: String,
    pub descriptor: String,
    pub attribute_count: u32,
    pub static_method: bool,
    pub native_method: bool,
    pub abstract_method: bool,
    pub constructor: bool,
    pub class_initializer: bool,
    pub has_code: bool,
    pub max_stack: u16,
    pub max_locals: u16,
    pub code_size: u32,
    pub code: Vec<u8>,
    pub exception_table: Vec<JavaExceptionHandler>,
    pub code_attribute_count: u32,
}

/// A part of a method that is run after errors in another part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JavaExceptionHandler {
    pub start: u16,
    pub end: u16,
    pub handler: u16,
    /// The class of the errors it is for in the constant pool, 0 for any.
    pub catches: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaClassFile {
    pub relative_path: String,
    pub class_name: String,
    pub super_class_name: String,
    pub minor_version: u16,
    pub major_version: u16,
    pub access_flags: u16,
    pub constant_pool_count: u32,
    pub constant_pool: Vec<JavaConstantPoolEntry>,
    pub interfaces: Vec<String>,
    pub fields: Vec<JavaClassField>,
    pub methods: Vec<JavaClassMethod>,
    pub class_attribute_count: u32,
}

pub fn parse_java_classfile(
    relative_path: impl Into<String>,
    bytes: &[u8],
) -> Result<JavaClassFile, JavaClassError> {
    let mut reader = ClassReader::new(bytes);
    let magic = reader.read_u4()?;
    if magic != JAVA_CLASS_MAGIC {
        return Err(JavaClassError::InvalidClass);
    }

    let minor_version = reader.read_u2()?;
    let major_version = reader.read_u2()?;
    let constant_pool = read_constant_pool(&mut reader)?;
    let constant_pool_count = constant_pool.len() as u32;
    let access_flags = reader.read_u2()?;
    let this_class = reader.read_u2()?;
    let super_class = reader.read_u2()?;
    let class_name = class_name_at(&constant_pool, this_class);
    let super_class_name = class_name_at(&constant_pool, super_class);

    let interface_count = reader.read_u2()?;
    let mut interfaces = Vec::with_capacity(interface_count as usize);
    for _ in 0..interface_count {
        interfaces.push(class_name_at(&constant_pool, reader.read_u2()?));
    }

    let field_count = reader.read_u2()?;
    let mut fields = Vec::with_capacity(field_count as usize);
    for _ in 0..field_count {
        fields.push(read_field(&mut reader, &constant_pool)?);
    }

    let method_count = reader.read_u2()?;
    let mut methods = Vec::with_capacity(method_count as usize);
    for _ in 0..method_count {
        methods.push(read_method(&mut reader, &constant_pool)?);
    }

    let class_attribute_count = reader.read_u2()?;
    skip_attributes(&mut reader, class_attribute_count)?;
    if reader.cursor() != bytes.len() {
        return Err(JavaClassError::InvalidClass);
    }

    Ok(JavaClassFile {
        relative_path: relative_path.into(),
        class_name,
        super_class_name,
        minor_version,
        major_version,
        access_flags,
        constant_pool_count,
        constant_pool,
        interfaces,
        fields,
        methods,
        class_attribute_count: u32::from(class_attribute_count),
    })
}

pub fn java_constant_utf8_at(pool: &[JavaConstantPoolEntry], index: u16) -> Option<&str> {
    let entry = pool.get(index as usize)?;
    if entry.tag != JavaConstantPoolTag::Utf8 as u8 {
        return None;
    }
    Some(&entry.utf8)
}

pub fn java_class_name_at(pool: &[JavaConstantPoolEntry], index: u16) -> Option<String> {
    let entry = pool.get(index as usize)?;
    if entry.tag != JavaConstantPoolTag::Class as u8 {
        return None;
    }
    java_constant_utf8_at(pool, entry.index1).map(ToOwned::to_owned)
}

fn read_constant_pool(
    reader: &mut ClassReader<'_>,
) -> Result<Vec<JavaConstantPoolEntry>, JavaClassError> {
    let count = reader.read_u2()?;
    if count == 0 {
        return Err(JavaClassError::InvalidClass);
    }
    let mut pool = vec![JavaConstantPoolEntry::default(); count as usize];
    let mut index = 1u16;
    while index < count {
        let tag = reader.read_u1()?;
        pool[index as usize].tag = tag;
        match tag {
            1 => {
                let length = reader.read_u2()?;
                pool[index as usize].utf8 =
                    String::from_utf8_lossy(reader.read_bytes(length as usize)?).into_owned();
            }
            3 | 4 => {
                pool[index as usize].data = u64::from(reader.read_u4()?);
            }
            5 | 6 => {
                let high = u64::from(reader.read_u4()?);
                let low = u64::from(reader.read_u4()?);
                pool[index as usize].data = (high << 32) | low;
                index += 1;
            }
            7 | 8 | 16 => {
                pool[index as usize].index1 = reader.read_u2()?;
            }
            9 | 10 | 11 | 12 | 18 => {
                pool[index as usize].index1 = reader.read_u2()?;
                pool[index as usize].index2 = reader.read_u2()?;
            }
            15 => reader.skip(3)?,
            other => return Err(JavaClassError::UnsupportedConstantTag(other)),
        }
        index += 1;
    }
    Ok(pool)
}

fn read_field(
    reader: &mut ClassReader<'_>,
    pool: &[JavaConstantPoolEntry],
) -> Result<JavaClassField, JavaClassError> {
    let access_flags = reader.read_u2()?;
    let name_index = reader.read_u2()?;
    let descriptor_index = reader.read_u2()?;
    let attribute_count = reader.read_u2()?;
    let mut constant_int = None;
    for _ in 0..attribute_count {
        let name_index = reader.read_u2()?;
        let length = reader.read_u4()?;
        if length == 2 && utf8_at(pool, name_index) == "ConstantValue" {
            constant_int = pool
                .get(reader.read_u2()? as usize)
                .filter(|entry| entry.tag == JavaConstantPoolTag::Integer as u8)
                .map(|entry| entry.data as u32 as i32);
        } else {
            reader.skip(length as usize)?;
        }
    }
    Ok(JavaClassField {
        access_flags,
        name: utf8_at(pool, name_index),
        descriptor: utf8_at(pool, descriptor_index),
        attribute_count: u32::from(attribute_count),
        static_field: access_flags & JAVA_ACC_STATIC != 0,
        constant_int,
    })
}

fn read_method(
    reader: &mut ClassReader<'_>,
    pool: &[JavaConstantPoolEntry],
) -> Result<JavaClassMethod, JavaClassError> {
    let access_flags = reader.read_u2()?;
    let name_index = reader.read_u2()?;
    let descriptor_index = reader.read_u2()?;
    let attribute_count = reader.read_u2()?;
    let name = utf8_at(pool, name_index);
    let descriptor = utf8_at(pool, descriptor_index);
    let mut method = JavaClassMethod {
        access_flags,
        name,
        descriptor,
        attribute_count: u32::from(attribute_count),
        static_method: access_flags & JAVA_ACC_STATIC != 0,
        native_method: access_flags & JAVA_ACC != 0,
        abstract_method: access_flags & JAVA_ACC_ABSTRACT != 0,
        constructor: false,
        class_initializer: false,
        has_code: false,
        max_stack: 0,
        max_locals: 0,
        code_size: 0,
        code: Vec::new(),
        exception_table: Vec::new(),
        code_attribute_count: 0,
    };
    method.constructor = method.name == "<init>";
    method.class_initializer = method.name == "<clinit>";

    for _ in 0..attribute_count {
        let attr_name_index = reader.read_u2()?;
        let length = reader.read_u4()?;
        let attr_end = reader
            .cursor()
            .checked_add(length as usize)
            .ok_or(JavaClassError::InvalidClass)?;
        if attr_end > reader.len() {
            return Err(JavaClassError::Truncated);
        }
        if utf8_at(pool, attr_name_index) == "Code" {
            read_code_attribute(reader, attr_end, &mut method)?;
        } else {
            reader.skip(length as usize)?;
        }
    }
    Ok(method)
}

fn read_code_attribute(
    reader: &mut ClassReader<'_>,
    attr_end: usize,
    method: &mut JavaClassMethod,
) -> Result<(), JavaClassError> {
    method.max_stack = reader.read_u2()?;
    method.max_locals = reader.read_u2()?;
    let code_length = reader.read_u4()?;
    method.code = reader.read_bytes(code_length as usize)?.to_vec();
    method.has_code = true;
    method.code_size = code_length;
    let exception_count = reader.read_u2()?;
    for _ in 0..exception_count {
        method.exception_table.push(JavaExceptionHandler {
            start: reader.read_u2()?,
            end: reader.read_u2()?,
            handler: reader.read_u2()?,
            catches: reader.read_u2()?,
        });
    }
    let nested_attributes = reader.read_u2()?;
    skip_attributes(reader, nested_attributes)?;
    method.code_attribute_count = u32::from(nested_attributes);
    if reader.cursor() != attr_end {
        return Err(JavaClassError::InvalidClass);
    }
    Ok(())
}

fn skip_attributes(reader: &mut ClassReader<'_>, count: u16) -> Result<(), JavaClassError> {
    for _ in 0..count {
        let _name_index = reader.read_u2()?;
        let length = reader.read_u4()?;
        reader.skip(length as usize)?;
    }
    Ok(())
}

fn utf8_at(pool: &[JavaConstantPoolEntry], index: u16) -> String {
    java_constant_utf8_at(pool, index)
        .unwrap_or_default()
        .to_owned()
}

fn class_name_at(pool: &[JavaConstantPoolEntry], index: u16) -> String {
    java_class_name_at(pool, index).unwrap_or_default()
}

struct ClassReader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> ClassReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }

    fn cursor(&self) -> usize {
        self.cursor
    }

    fn len(&self) -> usize {
        self.bytes.len()
    }

    fn read_u1(&mut self) -> Result<u8, JavaClassError> {
        let byte = *self
            .bytes
            .get(self.cursor)
            .ok_or(JavaClassError::Truncated)?;
        self.cursor += 1;
        Ok(byte)
    }

    fn read_u2(&mut self) -> Result<u16, JavaClassError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn read_u4(&mut self) -> Result<u32, JavaClassError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_bytes(&mut self, count: usize) -> Result<&'a [u8], JavaClassError> {
        let end = self
            .cursor
            .checked_add(count)
            .ok_or(JavaClassError::InvalidClass)?;
        let bytes = self
            .bytes
            .get(self.cursor..end)
            .ok_or(JavaClassError::Truncated)?;
        self.cursor = end;
        Ok(bytes)
    }

    fn skip(&mut self, count: usize) -> Result<(), JavaClassError> {
        self.read_bytes(count).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_magic() {
        assert_eq!(
            parse_java_classfile("bad.class", b"nope").unwrap_err(),
            JavaClassError::InvalidClass
        );
    }
}
