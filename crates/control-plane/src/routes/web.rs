use laravel::prelude::*;

use crate::http::handlers::{heroes, map_sessions, maps, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/maps/{slug}", maps::show);
    route.get("/maps/{slug}/play", map_sessions::show);
    route.inertia("/playground", "Playground");
    route.get("/heroes", heroes::index);
    route.inertia("/heroes/deprecated", "DeprecatedHeroes");
    route.redirect("/Heroes.html", "/heroes");
    route.redirect("/heroes.html", "/heroes");

    route.fallback(async || laravel::abort(404));
}
