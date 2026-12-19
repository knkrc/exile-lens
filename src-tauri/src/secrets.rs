//! POESESSID gibi gizli değerleri Windows Credential Manager'da saklar.
//! Değerler asla diske düz metin olarak yazılmaz ve loglanmaz.

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::Security::Credentials::{
        CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW,
        CredFree, CredReadW, CredWriteW,
    };
    use windows::core::{HSTRING, PWSTR};

    fn target(name: &str) -> HSTRING {
        HSTRING::from(format!("exile-lens/{name}"))
    }

    pub fn set(name: &str, value: &str) -> Result<(), String> {
        let target = target(name);
        let user = HSTRING::from("exile-lens");
        let mut blob = value.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_ptr() as *mut _),
            Comment: PWSTR::null(),
            LastWritten: FILETIME::default(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: PWSTR::null(),
            UserName: PWSTR(user.as_ptr() as *mut _),
        };
        unsafe { CredWriteW(&cred, 0) }.map_err(|e| e.to_string())
    }

    pub fn get(name: &str) -> Option<String> {
        let target = target(name);
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        unsafe {
            CredReadW(&target, CRED_TYPE_GENERIC, None, &mut ptr).ok()?;
            let cred = &*ptr;
            let bytes = std::slice::from_raw_parts(
                cred.CredentialBlob,
                cred.CredentialBlobSize as usize,
            );
            let value = String::from_utf8(bytes.to_vec()).ok();
            CredFree(ptr as *const _);
            value
        }
    }

    pub fn delete(name: &str) {
        let target = target(name);
        let _ = unsafe { CredDeleteW(&target, CRED_TYPE_GENERIC, None) };
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn set(_: &str, _: &str) -> Result<(), String> {
        Err("unsupported platform".into())
    }
    pub fn get(_: &str) -> Option<String> {
        None
    }
    pub fn delete(_: &str) {}
}

pub const POESESSID: &str = "poesessid";

pub fn set(name: &str, value: &str) -> Result<(), String> {
    imp::set(name, value)
}

pub fn get(name: &str) -> Option<String> {
    imp::get(name).filter(|v| !v.is_empty())
}

pub fn delete(name: &str) {
    imp::delete(name)
}
