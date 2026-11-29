use axum::http::{HeaderMap, HeaderValue};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;

pub const CSP_VALUE: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'";
pub const COOKIE_NAME: &str = "diode_mux_sid";

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn generate_worker_password() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[derive(Clone, Debug)]
pub struct AuthGuard {
    port: u16,
    token: String,
}

impl AuthGuard {
    pub fn new(port: u16) -> Self {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let token = URL_SAFE_NO_PAD.encode(bytes);
        Self { port, token }
    }

    pub fn with_token(port: u16, token: String) -> Self {
        Self { port, token }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn set_port(&mut self, port: u16) {
        self.port = port;
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    fn valid_host(&self, headers: &HeaderMap) -> bool {
        let Some(raw) = headers.get("host").and_then(|v| v.to_str().ok()) else {
            return false;
        };
        let h = raw.trim().to_ascii_lowercase();
        let expected_ip = format!("127.0.0.1:{}", self.port);
        let expected_lh = format!("localhost:{}", self.port);
        h == expected_ip || h == expected_lh || h == "127.0.0.1" || h == "localhost"
    }

    fn valid_origin(&self, headers: &HeaderMap) -> bool {
        let Some(raw) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
            return false;
        };
        let o = raw.trim().to_ascii_lowercase();
        let expected_ip = format!("http://127.0.0.1:{}", self.port);
        let expected_lh = format!("http://localhost:{}", self.port);
        o == expected_ip
            || o == expected_lh
            || o == "http://127.0.0.1"
            || o == "http://localhost"
    }

    fn extract_token(&self, headers: &HeaderMap, query_token: Option<&str>) -> Option<bool> {
        if let Some(qt) = query_token {
            if !qt.is_empty() && constant_time_eq(qt.as_bytes(), self.token.as_bytes()) {
                return Some(true);
            }
        }
        if let Some(raw_cookie) = headers.get("cookie").and_then(|v| v.to_str().ok()) {
            for part in raw_cookie.split(';') {
                if let Some((k, v)) = part.trim().split_once('=') {
                    if k.trim() == COOKIE_NAME
                        && constant_time_eq(v.trim().as_bytes(), self.token.as_bytes())
                    {
                        return Some(false);
                    }
                }
            }
        }
        if let Some(hdr_tok) = headers.get("x-mux-token").and_then(|v| v.to_str().ok()) {
            if constant_time_eq(hdr_tok.trim().as_bytes(), self.token.as_bytes()) {
                return Some(false);
            }
        }
        None
    }

    pub fn verify_http(
        &self,
        headers: &HeaderMap,
        query_token: Option<&str>,
    ) -> Result<bool, &'static str> {
        if !self.valid_host(headers) {
            return Err("invalid host");
        }
        self.extract_token(headers, query_token)
            .ok_or("unauthorized")
    }

    pub fn verify_ws(
        &self,
        headers: &HeaderMap,
        query_token: Option<&str>,
    ) -> Result<bool, &'static str> {
        if !self.valid_host(headers) {
            return Err("invalid host");
        }
        if !self.valid_origin(headers) {
            return Err("invalid origin");
        }
        self.extract_token(headers, query_token)
            .ok_or("unauthorized")
    }

    pub fn security_headers(&self, set_cookie: bool) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
        h.insert("x-frame-options", HeaderValue::from_static("DENY"));
        h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
        h.insert("cache-control", HeaderValue::from_static("no-store"));
        h.insert(
            "content-security-policy",
            HeaderValue::from_static(CSP_VALUE),
        );
        if set_cookie {
            if let Ok(val) = HeaderValue::from_str(&format!(
                "{}={}; Path=/; HttpOnly; SameSite=Strict",
                COOKIE_NAME, self.token
            )) {
                h.insert("set-cookie", val);
            }
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_rejects_missing_token_bad_host_and_bad_ws_origin() {
        let g = AuthGuard::new(8795);
        let mut h = HeaderMap::new();
        h.insert("host", "127.0.0.1:8795".parse().unwrap());
        assert!(g.verify_http(&h, None).is_err());
        assert!(g.verify_http(&h, Some(g.token())).unwrap());

        let mut bad_host = HeaderMap::new();
        bad_host.insert("host", "evil.example.com:8795".parse().unwrap());
        assert!(g.verify_http(&bad_host, Some(g.token())).is_err());

        let mut bad_origin = h.clone();
        bad_origin.insert("origin", "https://evil.example.com".parse().unwrap());
        assert!(g.verify_ws(&bad_origin, Some(g.token())).is_err());

        let mut good_ws = h.clone();
        good_ws.insert("origin", "http://127.0.0.1:8795".parse().unwrap());
        good_ws.insert(
            "cookie",
            format!("{}={}", COOKIE_NAME, g.token()).parse().unwrap(),
        );
        assert!(!g.verify_ws(&good_ws, None).unwrap());

        let sec = g.security_headers(true);
        assert_eq!(sec.get("x-frame-options").unwrap(), "DENY");
        assert_eq!(sec.get("x-content-type-options").unwrap(), "nosniff");
        assert!(sec
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("HttpOnly; SameSite=Strict"));
    }
}
