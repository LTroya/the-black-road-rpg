use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::catalog;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/catalog", catalog::show);
}
