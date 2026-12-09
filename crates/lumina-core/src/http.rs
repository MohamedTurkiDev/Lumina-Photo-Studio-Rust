use crate::error::{LuminaError, Result};

/// Zero-bloat native Windows HTTPS GET using WinHttp (0 extra crates, works on Win 8.1/10/11).
#[cfg(windows)]
pub fn https_get_bytes(host: &str, path: &str, user_agent: &str) -> Result<Vec<u8>> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let agent_w = to_wide(user_agent);
    let host_w = to_wide(host);
    let verb_w = to_wide("GET");
    let path_w = to_wide(path);

    unsafe {
        let session = WinHttpOpen(
            agent_w.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err(LuminaError::Platform("WinHttpOpen failed".into()));
        }

        let connect = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err(LuminaError::Platform("WinHttpConnect failed".into()));
        }

        let request = WinHttpOpenRequest(
            connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(LuminaError::Platform("WinHttpOpenRequest failed".into()));
        }

        let sent = WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0);
        let recv = if sent != 0 {
            WinHttpReceiveResponse(request, std::ptr::null_mut())
        } else {
            0
        };

        let mut out = Vec::new();
        if recv != 0 {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(request, &mut avail) == 0 || avail == 0 {
                    break;
                }
                let start = out.len();
                out.resize(start + avail as usize, 0);
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request,
                    out[start..].as_mut_ptr() as *mut core::ffi::c_void,
                    avail,
                    &mut read,
                ) == 0
                {
                    break;
                }
                out.truncate(start + read as usize);
            }
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);

        if out.is_empty() {
            Err(LuminaError::Platform("Empty HTTP response".into()))
        } else {
            Ok(out)
        }
    }
}

#[cfg(not(windows))]
pub fn https_get_bytes(_host: &str, _path: &str, _user_agent: &str) -> Result<Vec<u8>> {
    Err(LuminaError::Platform("WinHttp is Windows-only".into()))
}