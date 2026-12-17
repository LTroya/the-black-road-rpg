use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};
use rpg_core::registry::GameRegistry;

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::Account;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<Account>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
        .booted(async |app| {
            // Fail fast at boot if any data/*.toml file fails schema or reference validation...
            app.resolve::<GameRegistry>().await?;

            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}
