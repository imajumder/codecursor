//! API keys at rest.
//!
//! On Windows a key is encrypted with DPAPI (the data-protection API bound to
//! the current user) before it is written to settings, and decrypted only in
//! memory. Stored values carry a `dpapi:` marker so an older plaintext value is
//! still readable and is upgraded on the next save. On other platforms the
//! value is kept as provided, which is documented rather than pretended.

/// Marker of an encrypted value.
const PREFIX: &str = "dpapi:";

pub fn is_protected(value: &str) -> bool {
    value.starts_with(PREFIX)
}

/// Encrypts a secret, or `None` when the platform or the API cannot.
pub fn protect_secret(secret: &str) -> Option<String> {
    if secret.is_empty() {
        return None;
    }
    protect(secret.as_bytes()).map(|bytes| PREFIX.to_string() + &hex(&bytes))
}

/// Decrypts a value written by [`protect_secret`].
pub fn reveal_secret(value: &str) -> Option<String> {
    let encoded = value.strip_prefix(PREFIX)?;
    let bytes = unhex(encoded)?;
    let plain = unprotect(&bytes)?;
    String::from_utf8(plain).ok()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let mut index = 0;
    while index < text.len() {
        out.push(u8::from_str_radix(&text[index..index + 2], 16).ok()?);
        index += 2;
    }
    Some(out)
}

#[cfg(windows)]
fn protect(plain: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = plain.to_vec();
    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut output_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output_blob,
        )
    };
    if ok == 0 {
        return None;
    }
    let output =
        unsafe { std::slice::from_raw_parts(output_blob.pbData, output_blob.cbData as usize) }
            .to_vec();
    unsafe {
        LocalFree(output_blob.pbData as *mut _);
    }
    Some(output)
}

#[cfg(windows)]
fn unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = cipher.to_vec();
    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut output_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output_blob,
        )
    };
    if ok == 0 {
        return None;
    }
    let output =
        unsafe { std::slice::from_raw_parts(output_blob.pbData, output_blob.cbData as usize) }
            .to_vec();
    unsafe {
        LocalFree(output_blob.pbData as *mut _);
    }
    Some(output)
}

#[cfg(not(windows))]
fn protect(_plain: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
fn unprotect(_cipher: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        let bytes = [0u8, 1, 15, 16, 255];
        assert_eq!(unhex(&hex(&bytes)), Some(bytes.to_vec()));
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("zz"), None);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trips_a_secret() {
        let protected = protect_secret("sk-test-value").expect("protected");
        assert!(is_protected(&protected));
        assert!(!protected.contains("sk-test-value"));
        assert_eq!(reveal_secret(&protected).as_deref(), Some("sk-test-value"));
    }
}
