mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::actions::lobbies;

pub use handle_inertia_requests::HandleInertiaRequests;

/// Releases heroes from lobbies whose close is stuck on a room that stopped reporting.
#[middleware]
pub async fn finish_stale_lobby_closes(request: Request, next: Next) -> Response {
    if let Err(error) = lobbies::finish_stale_closes().await {
        tracing::error!(?error, "Could not finish stale lobby closes");
    }
    next.run(request).await
}

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
