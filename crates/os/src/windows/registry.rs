//! The few places in the registry that this reads and writes.
#![allow(unsafe_code)]

use ::windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use ::windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW,
    RegGetValueW, RegSetKeyValueW,
};
use ::windows::core::HSTRING;

use super::text_of;

/// The user's own part.
pub const USER: HKEY = HKEY_CURRENT_USER;
/// The part for every user of the computer.
pub const COMPUTER: HKEY = HKEY_LOCAL_MACHINE;

/// Far more than a path has.
const MOST: usize = 4096;

/// A value that's a text. An empty name is the key's own value.
pub fn text(of: HKEY, key: &str, name: &str) -> Option<String> {
    let mut wide = [0u16; MOST];
    let mut size = size_of_val(&wide) as u32;
    // SAFETY: the buffer and its size belong together, and all of it lives until this returns
    let done = unsafe {
        let into = Some(wide.as_mut_ptr().cast());
        RegGetValueW(of, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, into, Some(&mut size))
    };
    done.is_ok().then(|| text_of(&wide))
}

/// The first byte of a value that's only bytes.
pub fn first_byte(of: HKEY, key: &str, name: &str) -> Option<u8> {
    let mut bytes = [0u8; 64];
    let mut size = bytes.len() as u32;
    // SAFETY: as above
    let done = unsafe {
        let into = Some(bytes.as_mut_ptr().cast());
        RegGetValueW(of, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_BINARY, None, into, Some(&mut size))
    };
    (done.is_ok() && size > 0).then_some(bytes[0])
}

pub fn set_text(of: HKEY, key: &str, name: &str, text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the size is the text's, in bytes
    let done = unsafe {
        let size = size_of_val(&wide[..]) as u32;
        RegSetKeyValueW(of, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(wide.as_ptr().cast()), size)
    };
    done.ok().map_err(|why| why.message())
}

/// Takes a value away, if it's there.
pub fn remove(of: HKEY, key: &str, name: &str) -> Result<(), String> {
    // SAFETY: both texts live until it returns
    let done = unsafe { RegDeleteKeyValueW(of, &HSTRING::from(key), &HSTRING::from(name)) };
    if done == ERROR_FILE_NOT_FOUND { Ok(()) } else { done.ok().map_err(|why| why.message()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_comes_and_goes() {
        let (key, name) = ("Software\\arc-host-test", format!("test-{}", std::process::id()));
        assert_eq!(text(USER, key, &name), None);
        set_text(USER, key, &name, "C:\\A folder\\é.exe").unwrap();
        assert_eq!(text(USER, key, &name).as_deref(), Some("C:\\A folder\\é.exe"));
        assert_eq!(first_byte(USER, key, &name), None, "it's a text");
        remove(USER, key, &name).unwrap();
        remove(USER, key, &name).unwrap();
        assert_eq!(text(USER, key, &name), None);
    }
}
