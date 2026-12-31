//! The two requests the pet makes (the update check and the Mini brain), over WinHTTP: system proxy, system
//! certificates, no extra runtime.

use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};

/// Replies larger than this are not ours.
const LIMIT: usize = 64 * 1024 * 1024;

pub struct Url {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    /// http and https only, without credentials in the address. What this returns is exactly what gets connected to.
    pub fn parse(text: &str) -> Option<Url> {
        let (secure, rest) = match text.split_once("://")? {
            ("https", rest) => (true, rest),
            ("http", rest) => (false, rest),
            _ => return None,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        if authority.contains('@') || authority.contains(char::is_whitespace) {
            return None;
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
            _ => (authority, if secure { 443 } else { 80 }),
        };
        let path = if path.starts_with('/') { path.into() } else { format!("/{path}") };
        (!host.is_empty()).then(|| Url { secure, host: host.to_lowercase(), port, path })
    }

    pub fn is_local(&self) -> bool {
        matches!(self.host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn handle(raw: *mut core::ffi::c_void) -> Option<Handle> {
    (!raw.is_null()).then(|| Handle(raw))
}

/// A GET, or a POST when there is a body. Returns the status and the reply. `headers` are CRLF separated. With
/// `redirects` off a redirect is answered as it is, so a key in the headers never travels to another address.
pub fn send(url: &Url, headers: &str, body: Option<&[u8]>, redirects: bool, timeout_ms: i32) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let session = handle(WinHttpOpen(wide("pixel-pet-native").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0))?;
        WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        let connection = handle(WinHttpConnect(session.0, wide(&url.host).as_ptr(), url.port, 0))?;
        let verb = wide(if body.is_some() { "POST" } else { "GET" });
        let flags = if url.secure { WINHTTP_FLAG_SECURE } else { 0 };
        let request = handle(WinHttpOpenRequest(connection.0, verb.as_ptr(), wide(&url.path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags))?;
        if !redirects {
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(request.0, WINHTTP_OPTION_REDIRECT_POLICY, (&raw const never).cast(), size_of::<u32>() as u32);
        }
        let headers = wide(headers);
        let data = body.unwrap_or_default();
        let sent = WinHttpSendRequest(
            request.0,
            if headers.len() > 1 { headers.as_ptr() } else { std::ptr::null() },
            if headers.len() > 1 { u32::MAX } else { 0 },
            if data.is_empty() { std::ptr::null() } else { data.as_ptr().cast() },
            data.len() as u32,
            data.len() as u32,
            0,
        );
        if sent == 0 || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return None;
        }
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        let query = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        if WinHttpQueryHeaders(request.0, query, std::ptr::null(), (&raw mut status).cast(), &mut size, std::ptr::null_mut()) == 0 {
            return None;
        }
        let (mut reply, mut chunk) = (Vec::new(), vec![0u8; 64 * 1024]);
        loop {
            let mut read = 0;
            if WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read) == 0 || reply.len() > LIMIT {
                return None;
            }
            if read == 0 {
                return Some((status, reply));
            }
            reply.extend_from_slice(&chunk[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_split_without_surprises() {
        let url = Url::parse("http://localhost:11434/v1/chat/completions").unwrap();
        assert!(!url.secure && url.is_local() && url.port == 11434 && url.path == "/v1/chat/completions");
        let url = Url::parse("https://API.groq.com/openai").unwrap();
        assert!(url.secure && url.port == 443 && url.host == "api.groq.com" && !url.is_local());
        assert!(Url::parse("http://[::1]/x").unwrap().is_local());
        assert!(Url::parse("https://localhost@evil.example/").is_none() && Url::parse("file://x").is_none());
    }
}
