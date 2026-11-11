use base64::Engine;
use sha2::{Digest, Sha256};
use warp::{Filter, Rejection, Reply};

#[derive(Clone)]
pub struct BasicAuth {
    expected: Option<[u8; 32]>,
}

fn digest(value: &[u8]) -> [u8; 32] {
    let mut result = [0; 32];
    result.copy_from_slice(&Sha256::digest(value));
    result
}

impl BasicAuth {
    pub fn from_env() -> Result<Self, &'static str> {
        Self::new(std::env::var("BAILEYS_AUTH_USERNAME").ok(), std::env::var("BAILEYS_AUTH_PASSWORD").ok())
    }

    fn new(username: Option<String>, password: Option<String>) -> Result<Self, &'static str> {
        match (username, password) {
            (None, None) => Ok(Self { expected: None }),
            (Some(user), Some(pass)) if !user.is_empty() && !pass.is_empty()
                && user.len() <= 128 && pass.len() <= 256 && !user.contains(':')
                && user.bytes().chain(pass.bytes()).all(|b| (32..=126).contains(&b)) => {
                Ok(Self { expected: Some(digest(format!("{}:{}", user, pass).as_bytes())) })
            }
            _ => Err("Set both BAILEYS_AUTH_USERNAME and BAILEYS_AUTH_PASSWORD to nonempty printable ASCII values; username must not contain a colon"),
        }
    }

    fn accepts(&self, header: Option<&str>) -> bool {
        let expected = match self.expected { None => return true, Some(value) => value };
        let mut parts = match header { Some(value) if value.len() <= 1024 => value.split_whitespace(), _ => return false };
        if !parts.next().map(|s| s.eq_ignore_ascii_case("Basic")).unwrap_or(false) { return false; }
        let encoded = match parts.next() { Some(value) => value, None => return false };
        if parts.next().is_some() { return false; }
        let decoded = match base64::engine::general_purpose::STANDARD.decode(encoded) { Ok(value) => value, Err(_) => return false };
        let actual = digest(&decoded);
        actual.iter().zip(expected.iter()).fold(0u8, |difference, (a, b)| difference | (a ^ b)) == 0
    }
}

#[derive(Debug)]
struct Unauthorized;
impl warp::reject::Reject for Unauthorized {}

pub fn require(config: BasicAuth) -> impl Filter<Extract = (), Error = Rejection> + Clone {
    warp::header::optional::<String>("authorization")
        .and_then(move |header: Option<String>| {
            let allowed = config.accepts(header.as_deref());
            async move { if allowed { Ok(()) } else { Err(warp::reject::custom(Unauthorized)) } }
        }).untuple_one()
}

pub async fn recover(error: Rejection) -> Result<warp::reply::Response, Rejection> {
    if error.find::<Unauthorized>().is_none() { return Err(error); }
    let mut response = warp::reply::with_status(
        warp::reply::json(&serde_json::json!({"error":"Authentication required"})),
        warp::http::StatusCode::UNAUTHORIZED,
    ).into_response();
    response.headers_mut().insert("www-authenticate", "Basic realm=\"Baileys J2ME\"".parse().unwrap());
    response.headers_mut().insert("cache-control", "no-store".parse().unwrap());
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    #[tokio::test]
    async fn api_auth_rejects_before_handlers_and_accepts_members_credentials() {
        let auth = BasicAuth::new(Some("test-user".into()), Some("test-pass".into())).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let protected = require(auth).and(warp::any().map(move || {
            count.fetch_add(1, Ordering::SeqCst);
            warp::reply::json(&serde_json::json!({"status":"ok"}))
        })).recover(recover);
        for header in [None, Some("Bearer bad"), Some("Basic !!!"), Some("Basic dGVzdC11c2VyOndyb25n")] {
            let mut request = warp::test::request().path("/api/device/test/status");
            if let Some(header) = header { request = request.header("authorization", header); }
            let response = request.reply(&protected).await;
            assert_eq!(response.status(), 401);
            assert_eq!(response.headers()["www-authenticate"], "Basic realm=\"Baileys J2ME\"");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let token = base64::engine::general_purpose::STANDARD.encode(b"test-user:test-pass");
        let response = warp::test::request().method("POST").path("/api/device/test/send")
            .header("authorization", format!("Basic {}", token)).reply(&protected).await;
        assert_eq!(response.status(), 200);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn incomplete_configuration_fails_closed() {
        assert!(BasicAuth::new(Some("user".into()), None).is_err());
        assert!(BasicAuth::new(None, Some("pass".into())).is_err());
        assert!(BasicAuth::new(Some("".into()), Some("".into())).is_err());
        assert!(BasicAuth::new(Some("bad:user".into()), Some("pass".into())).is_err());
        assert!(BasicAuth::new(None, None).unwrap().accepts(None));
    }
}
