mod models;
mod formatting;
mod store;
mod session;
mod routes;
mod crypto;
mod auth;

use warp::Filter;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use crate::session::{cleanup_idle_sessions, DeviceRegistry};
use crate::routes::create_routes;

#[tokio::main]
async fn main() {
    println!("=====================================================");
    println!("   Baileys-J2ME Multi-Device Server & Bridge");
    println!("=====================================================");

    let registry: DeviceRegistry = Arc::new(Mutex::new(HashMap::new()));
    tokio::spawn(cleanup_idle_sessions(registry.clone()));
    let config = auth::BasicAuth::from_env().expect("Invalid Baileys API authentication configuration");
    let routes = service_routes().or(auth::require(config).and(create_routes(registry))).recover(auth::recover);

    let port = std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok()).unwrap_or(8085);
    println!("Starting server on 0.0.0.0:{}...", port);
    warp::serve(routes).run(([0, 0, 0, 0], port)).await;
}

// The configured client base is the server origin ("/"); the client adds /api/device.
fn service_routes() -> impl Filter<Extract = (impl warp::Reply,), Error = warp::Rejection> + Clone {
    let root = warp::path::end().and(warp::get()).map(|| {
        warp::reply::json(&serde_json::json!({
            "service": "Baileys J2ME", "base_path": "/", "api_path": "/api",
            "health": "/healthz", "device_status": "/api/device/{device_id}/status"
        }))
    });
    let health = warp::path!("healthz").and(warp::get()).map(|| {
        warp::reply::json(&serde_json::json!({"status": "ok"}))
    });
    root.or(health)
}

#[cfg(test)]
mod endpoint_tests {
    use super::*;
    #[tokio::test]
    async fn default_base_is_root() {
        let response = warp::test::request().path("/").reply(&service_routes()).await;
        assert_eq!(response.status(), 200);
        let body: serde_json::Value = serde_json::from_slice(response.body()).unwrap();
        assert_eq!(body["base_path"], "/");
        assert_eq!(body["device_status"], "/api/device/{device_id}/status");
        let health = warp::test::request().path("/healthz").reply(&service_routes()).await;
        assert_eq!(health.status(), 200);
    }
}
