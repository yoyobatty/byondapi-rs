use std::ffi::CString;

use byondapi_sys::{ByondValueType, CByondValue};

use super::ByondValue;
use crate::{static_global::byond, Error};

/// # Compatibility with the C++ API
impl ByondValue {
    /// This is available for when you really really need access to the raw [`CByondValue`] but you shouldn't use this
    /// normally. The reference this value held goes with the [`CByondValue`]: returning it from a bind hands it to
    /// BYOND, which is what the bind macros do.
    /// # Safety
    /// I will not forget to decref this later
    /// Unless I am passing this CByondValue back to byond and dont want that to happen
    pub unsafe fn into_inner(mut self) -> CByondValue {
        std::mem::replace(&mut self.0, unsafe { std::mem::zeroed() })
    }

    /// Try to get a [`bool`], the value's truthyness is based on byond's rules
    pub fn get_bool(&self) -> bool {
        self.is_true()
    }

    /// Try to get an [`f32`] or fail if this isn't a number type. NaN is a number too.
    pub fn get_number(&self) -> Result<f32, Error> {
        if self.is_num() {
            // Safety: number values always hold a float
            Ok(unsafe { self.0.data.num })
        } else {
            Err(Error::NotANum(format!("{:?}", self)))
        }
    }

    /// Try to get a [`CString`] from this value, equivalent to byond's ToString
    pub fn get_cstring(&self) -> Result<CString, Error> {
        use std::cell::RefCell;

        thread_local! {
            static BUFFER: RefCell<Vec<u8>> = RefCell::new(Vec::with_capacity(1));
        }

        let bytes = BUFFER.with_borrow_mut(|buff| -> Result<Vec<u8>, Error> {
            let mut len = buff.capacity() as u32;
            // Safety: buffer capacity is passed to byond, which makes sure it writes in-bound
            let initial_res =
                unsafe { byond().Byond_ToString(&self.0, buff.as_mut_ptr().cast(), &mut len) };
            match (initial_res, len) {
                (false, 1..) => {
                    buff.reserve_exact(len as usize);
                    // Safety: buffer capacity is passed to byond, which makes sure it writes in-bound
                    unsafe {
                        map_byond_error!(byond().Byond_ToString(
                            &self.0,
                            buff.as_mut_ptr().cast(),
                            &mut len
                        ))?
                    };
                    // Safety: buffer should be written to at this point
                    unsafe { buff.set_len(len as usize) };
                    Ok(std::mem::take(buff))
                }
                (true, _) => {
                    // Safety: buffer should be written to at this point
                    unsafe { buff.set_len(len as usize) };
                    Ok(std::mem::take(buff))
                }
                (false, 0) => Err(Error::get_last_byond_error()),
            }
        })?;
        CString::from_vec_with_nul(bytes).map_err(|_| Error::NonUtf8String)
    }

    /// Try to get a [`String`] or fail if the string returned is invalid, or an error is returned
    /// by byond
    pub fn get_string(&self) -> Result<String, Error> {
        self.get_cstring().map(|cstring| {
            cstring
                .to_str()
                .map_err(|_| Error::NonUtf8String)
                .map(str::to_owned)
        })?
    }

    /// Get the underlying ref number to this value
    pub fn get_ref(&self) -> u32 {
        unsafe { byond().ByondValue_GetRef(&self.0) }
    }

    /// Get the string id of this value, fail if this isn't a string
    pub fn get_strid(&self) -> Result<u32, Error> {
        if !self.is_str() {
            Err(Error::NotAString(format!("{:?}", self)))
        } else {
            Ok(self.get_ref())
        }
    }
}

/// # In-place modifiers
impl ByondValue {
    /// Replaces whatever is currently in this value with a number
    pub fn set_number(&mut self, f: f32) {
        unsafe {
            byond().ByondValue_DecRef(&self.0);
            byond().ByondValue_SetNum(&mut self.0, f);
        }
    }

    /// Replaces whatever is currently in this value with a string
    pub fn set_str<T: Into<Vec<u8>>>(&mut self, f: T) -> Result<(), Error> {
        // Made before the DecRef: a nul byte panics here, and the value must still hold its reference then
        let c_string = CString::new(f).unwrap();
        unsafe {
            byond().ByondValue_DecRef(&self.0);
            // SetStr adds the reference this value will hold
            byond().ByondValue_SetStr(&mut self.0, c_string.as_ptr())
        }
        if self.is_null() {
            return Err(Error::UnableToCreateString(c_string));
        }
        Ok(())
    }

    /// Replaces whatever is currently in this value with a string that's pointed to by the stringid
    pub fn set_strid(&mut self, strid: u32) {
        unsafe {
            byond().ByondValue_DecRef(&self.0);
            byond().ByondValue_SetStrId(&mut self.0, strid);
            // SetStrId doesn't add a reference, but this value will give one back when dropped
            byond().ByondValue_IncRef(&self.0);
        }
    }

    /// Replaces whatever is currently in this value with a ref
    pub fn set_ref(&mut self, type_: ByondValueType, ref_: u32) {
        unsafe {
            byond().ByondValue_DecRef(&self.0);
            byond().ByondValue_SetRef(&mut self.0, type_, ref_);
            // SetRef doesn't add a reference, but this value will give one back when dropped
            byond().ByondValue_IncRef(&self.0);
        }
    }

    /// Clears whatevers in this value and sets it to null
    pub fn clear(&mut self) {
        unsafe {
            byond().ByondValue_DecRef(&self.0);
            byond().ByondValue_Clear(&mut self.0);
        }
    }
}

/// # Accessors
impl ByondValue {
    /// Read a variable through the ref. Fails if this isn't a ref type.
    pub fn read_var<T: Into<Vec<u8>>>(&self, name: T) -> Result<ByondValue, Error> {
        let c_string = CString::new(name).unwrap();
        unsafe {
            let mut new_value = std::mem::MaybeUninit::uninit();
            map_byond_error!(byond().Byond_ReadVar(
                &self.0,
                c_string.as_ptr(),
                new_value.as_mut_ptr()
            ))?;
            Ok(ByondValue(new_value.assume_init()))
        }
    }

    /// Write to a variable through the ref. Fails if this isn't a ref type.
    pub fn write_var<T: Into<Vec<u8>>>(
        &mut self,
        name: T,
        other: &ByondValue,
    ) -> Result<(), Error> {
        let c_string = CString::new(name).unwrap();

        unsafe { map_byond_error!(byond().Byond_WriteVar(&self.0, c_string.as_ptr(), &other.0)) }
    }

    /// Call a proc using self as src. Fails if this isn't a ref type.
    ///
    /// Implicitly set waitfor=0, will never block.
    pub fn call<T: Into<Vec<u8>>>(
        &self,
        name: T,
        args: &[ByondValue],
    ) -> Result<ByondValue, Error> {
        let c_string = CString::new(name).unwrap();
        unsafe {
            let mut new_value = std::mem::MaybeUninit::uninit();
            map_byond_error!(byond().Byond_CallProc(
                &self.0,
                c_string.as_ptr(),
                args.as_ptr().cast(),
                args.len() as u32,
                new_value.as_mut_ptr()
            ))?;
            Ok(ByondValue(new_value.assume_init()))
        }
    }
}

/// # Accessors by ids
impl ByondValue {
    /// Read a variable through the ref. Fails if this isn't a ref type, or the id is invalid.
    pub fn read_var_id(&self, name: u32) -> Result<ByondValue, Error> {
        unsafe {
            let mut new_value = std::mem::MaybeUninit::uninit();
            map_byond_error!(byond().Byond_ReadVarByStrId(&self.0, name, new_value.as_mut_ptr()))?;
            Ok(ByondValue(new_value.assume_init()))
        }
    }

    /// Write to a variable through the ref. Fails if this isn't a ref type, or the id is invalid.
    pub fn write_var_id(&mut self, name: u32, other: &ByondValue) -> Result<(), Error> {
        unsafe { map_byond_error!(byond().Byond_WriteVarByStrId(&self.0, name, &other.0)) }
    }

    /// Call a proc using self as src. Fails if this isn't a ref type, or the id is invalid.
    ///
    /// Implicitly set waitfor=0, will never block unless called on another thread.
    pub fn call_id(&self, name: u32, args: &[ByondValue]) -> Result<ByondValue, Error> {
        unsafe {
            let mut new_value = std::mem::MaybeUninit::uninit();
            map_byond_error!(byond().Byond_CallProcByStrId(
                &self.0,
                name,
                args.as_ptr().cast(),
                args.len() as u32,
                new_value.as_mut_ptr()
            ))?;
            Ok(ByondValue(new_value.assume_init()))
        }
    }
}

/// # Refcount operations
impl ByondValue {
    /// Adds a reference to the value. Every `ByondValue` already gives back one reference when dropped.
    /// # Safety
    ///
    /// Each extra reference must be given back with [`ByondValue::decrement_ref`], or the value is never freed.
    pub unsafe fn increment_ref(&mut self) {
        unsafe { byond().ByondValue_IncRef(&self.0) }
    }

    /// Gives back a reference to the value.
    /// # Safety
    ///
    /// Only give back references you added with [`ByondValue::increment_ref`]. The one this value holds is
    /// given back when it's dropped, so giving it back here too can free the value while it's still in use.
    pub unsafe fn decrement_ref(&mut self) {
        unsafe { byond().ByondValue_DecRef(&self.0) }
    }

    /// Gets the reference count of this value, errors if this is not a valid reference and more
    ///
    /// Strings always read 0 here, however many references they have (tested on 516.1689), so this can't
    /// be used to check string references. DM's `refcount()` does count them.
    pub fn get_refcount(&self) -> Result<u32, Error> {
        let mut result = 0u32;
        unsafe { map_byond_error!(byond().Byond_Refcount(&self.0, &mut result))? };
        Ok(result)
    }

    /// Tests the reference inside this value if its a reference, turns it into a null if its not a
    /// valid reference
    pub fn test_ref(&mut self) -> bool {
        unsafe { byond().Byond_TestRef(&mut self.0) }
    }
}

/// # Helpers
impl ByondValue {
    /// Reads a number from a var. Fails if this isn't a ref type or this isn't a number.
    pub fn read_number<T: Into<Vec<u8>>>(&self, name: T) -> Result<f32, Error> {
        self.read_var(name)?.get_number()
    }

    /// Reads a string from a var. Fails if this isn't a ref type or this isn't a string.
    pub fn read_string<T: Into<Vec<u8>>>(&self, name: T) -> Result<String, Error> {
        self.read_var(name)?.get_string()
    }

    /// Reads a list from a var. Fails if this isn't a ref type or this isn't a list.
    pub fn read_list<T: Into<Vec<u8>>>(&self, name: T) -> Result<Vec<ByondValue>, Error> {
        self.read_var(name)?.get_list()
    }

    /// Reads a number from a var id. Fails if this isn't a ref type or this isn't a number.
    pub fn read_number_id(&self, id: u32) -> Result<f32, Error> {
        self.read_var_id(id)?.get_number()
    }

    /// Reads a string from a var id. Fails if this isn't a ref type or this isn't a string.
    pub fn read_string_id(&self, id: u32) -> Result<String, Error> {
        self.read_var_id(id)?.get_string()
    }

    /// Reads a list from a var id. Fails if this isn't a ref type or this isn't a list.
    pub fn read_list_id(&self, id: u32) -> Result<Vec<ByondValue>, Error> {
        self.read_var_id(id)?.get_list()
    }

    /// Iterates through the list as (key, value) pairs, if the value isn't a list then it returns an error.
    /// Items without an associated value (and every item of a non-assoc list) come with a null value.
    ///
    /// Reads the whole list up front, so changes to the list while iterating aren't seen.
    pub fn iter(&self) -> Result<impl Iterator<Item = (ByondValue, ByondValue)> + '_, Error> {
        if !self.is_list() {
            return Err(Error::NotAList(format!("{:?}", self)));
        }
        let pairs: Vec<(ByondValue, ByondValue)> = match self.get_list() {
            Ok(flat) => {
                let mut flat = flat.into_iter();
                std::iter::from_fn(|| Some((flat.next()?, flat.next()?))).collect()
            }
            // Builtin lists like vars and contents can't be read with their values in one go
            Err(_) => self
                .get_list_values()?
                .into_iter()
                .map(|key| {
                    // A number item is not a key, looking it up would read the list by index
                    let value = if key.is_num() {
                        ByondValue::null()
                    } else {
                        self.read_list_index_internal(&key).unwrap_or_default()
                    };
                    (key, value)
                })
                .collect(),
        };
        Ok(pairs.into_iter())
    }

    /// Iterates through the items of the list (the keys, for an assoc list)
    ///
    /// Reads the whole list up front, so changes to the list while iterating aren't seen.
    pub fn values(&self) -> Result<impl Iterator<Item = ByondValue> + '_, Error> {
        Ok(self.get_list_values()?.into_iter())
    }
}
