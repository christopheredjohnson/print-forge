use laravel::prelude::*;
use serde_json::{Value, json};

pub async fn show() -> Json<Value> {
    Json(json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}
