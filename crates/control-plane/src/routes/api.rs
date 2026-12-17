use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ApiTokenGuard;
use crate::http::handlers::{
    auth_registrations, auth_tokens, catalog, character_stats, characters, lobbies,
    lobby_join_tokens, lobby_members, lobby_starts,
};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/catalog", catalog::show);

    route.post("/auth/register", auth_registrations::store);
    route.post("/auth/login", auth_tokens::store);

    route
        .middleware(Authenticate::via::<ApiTokenGuard>())
        .group(|route| {
            route.get("/auth/me", auth_tokens::show);
            route.post("/auth/logout", auth_tokens::destroy);

            route.get("/characters", characters::index);
            route.post("/characters", characters::store);
            route.get("/characters/{character}", characters::show);
            route.delete("/characters/{character}", characters::destroy);
            route.post("/characters/{character}/stats", character_stats::store);
            route.delete("/characters/{character}/stats", character_stats::destroy);

            route.get("/lobbies", lobbies::index);
            route.post("/lobbies", lobbies::store);
            route.get("/lobbies/{lobby}", lobbies::show);
            route.delete("/lobbies/{lobby}", lobbies::destroy);

            route.post("/lobbies/{lobby}/members", lobby_members::store);
            route.patch(
                "/lobbies/{lobby}/members/{character}",
                lobby_members::update,
            );
            route.delete(
                "/lobbies/{lobby}/members/{character}",
                lobby_members::destroy,
            );

            route.post("/lobbies/{lobby}/start", lobby_starts::store);
            route.post("/lobbies/{lobby}/join-tokens", lobby_join_tokens::store);
        });
}
