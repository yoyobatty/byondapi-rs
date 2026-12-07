//! [Newtype](https://doc.rust-lang.org/rust-by-example/generics/new_types.html) pattern over [`CByondValue`]

use byondapi_sys::{ByondValueType, CByondValue};

use crate::static_global::byond;

/// [Newtype](https://doc.rust-lang.org/rust-by-example/generics/new_types.html) pattern over [`CByondValue`]
#[repr(transparent)]
pub struct ByondValue(pub CByondValue);

/// It is safe to send ByondValue with ownership, but it is not safe to have references between threads.
unsafe impl Send for ByondValue {}

pub mod builtins;
pub mod constructors;
pub mod conversion;
pub mod functions;
pub mod list;
pub mod pointer;
pub mod trait_impls;
pub mod types;

fn is_pointer_shim(value: &ByondValue) -> bool {
    value.0.type_ == types::ValueType::Pointer as u8
}

// Typechecking
impl ByondValue {
    /// The value's type byte, see [`types::ValueType`]
    pub fn get_type(&self) -> ByondValueType {
        self.0.type_
    }

    pub fn is_null(&self) -> bool {
        self.0.type_ == types::ValueType::Null as u8
    }

    pub fn is_num(&self) -> bool {
        self.0.type_ == types::ValueType::Number as u8
    }

    pub fn is_str(&self) -> bool {
        self.0.type_ == types::ValueType::String as u8
    }

    /// True for any list type, including builtin lists like `contents` and `vars`
    pub fn is_list(&self) -> bool {
        // Safety: This operation only fails if our CByondValue is invalid, which cannot happen.
        unsafe { byond().ByondValue_IsList(&self.0) }
    }

    pub fn is_ptr(&self) -> bool {
        is_pointer_shim(self)
    }

    /// Truthiness by BYOND's rules
    pub fn is_true(&self) -> bool {
        // Safety: This operation only fails if our CByondValue is invalid, which cannot happen.
        unsafe { byond().ByondValue_IsTrue(&self.0) }
    }

    /// Whether BYOND counts references to this kind of value.
    /// Null, numbers and turfs aren't refcounted, so `IncRef` and `DecRef` do nothing for them.
    pub(crate) fn is_refcounted(&self) -> bool {
        const NULL: u8 = types::ValueType::Null as u8;
        const NUMBER: u8 = types::ValueType::Number as u8;
        const TURF: u8 = types::ValueType::Turf as u8;
        !matches!(self.0.type_, NULL | NUMBER | TURF)
    }
}
