use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ApiTokenGuard;
use crate::http::middleware::finish_stale_lobby_closes;
use crate::http::handlers::{
    auth_registrations, auth_tokens, catalog, catalog_merchant, catalog_recipes, character_crafts, character_equipment,
    character_inventory, character_items, character_merchant_purchases, character_merchant_sales,
    character_professions, character_quest_turn_ins, character_quests, character_stats, characters,
    craft_order_fulfillments, craft_orders, lobbies, lobby_join_tokens, lobby_members,
    lobby_starts, loot_checkpoints, room_reports, trade_acceptances, trades, work_orders,
};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.get("/catalog", catalog::show);
    route.get("/catalog/recipes", catalog_recipes::index);
    route.get("/catalog/merchant", catalog_merchant::index);

    route.post("/auth/register", auth_registrations::store);
    route.post("/auth/login", auth_tokens::store);

    route.post("/game-server/checkpoints", loot_checkpoints::store);
    route.post("/game-server/rooms", room_reports::store);

    route
        .middleware((Authenticate::via::<ApiTokenGuard>(), finish_stale_lobby_closes))
        .group(|route| {
            route.get("/auth/me", auth_tokens::show);
            route.post("/auth/logout", auth_tokens::destroy);

            route.get("/characters", characters::index);
            route.post("/characters", characters::store);
            route.get("/characters/{character}", characters::show);
            route.delete("/characters/{character}", characters::destroy);
            route.post("/characters/{character}/stats", character_stats::store);
            route.delete("/characters/{character}/stats", character_stats::destroy);

            route.get("/characters/{character}/inventory", character_inventory::show);
            route.post("/characters/{character}/equipment", character_equipment::store);
            route.delete(
                "/characters/{character}/equipment/{slot}",
                character_equipment::destroy,
            );
            route.patch("/characters/{character}/items/{item}", character_items::update);
            route.delete("/characters/{character}/items/{item}", character_items::destroy);
            route.post("/characters/{character}/merchant-sales", character_merchant_sales::store);
            route.post(
                "/characters/{character}/merchant-purchases",
                character_merchant_purchases::store,
            );

            route.get("/characters/{character}/professions", character_professions::index);
            route.post("/characters/{character}/professions", character_professions::store);
            route.delete(
                "/characters/{character}/professions/{profession}",
                character_professions::destroy,
            );

            route.post("/characters/{character}/crafts", character_crafts::store);

            route.get("/characters/{character}/quests", character_quests::index);
            route.post("/characters/{character}/quests", character_quests::store);
            route.delete("/characters/{character}/quests/{quest}", character_quests::destroy);
            route.post(
                "/characters/{character}/quests/{quest}/turn-in",
                character_quest_turn_ins::store,
            );

            route.get("/trades", trades::index);
            route.post("/trades", trades::store);
            route.get("/trades/{trade_offer}", trades::show);
            route.delete("/trades/{trade_offer}", trades::destroy);
            route.post("/trades/{trade_offer}/acceptance", trade_acceptances::store);

            route.get("/craft-orders", craft_orders::index);
            route.post("/craft-orders", craft_orders::store);
            route.get("/craft-orders/{craft_order}", craft_orders::show);
            route.delete("/craft-orders/{craft_order}", craft_orders::destroy);
            route.post(
                "/craft-orders/{craft_order}/fulfillment",
                craft_order_fulfillments::store,
            );

            route.get("/work-orders", work_orders::index);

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
