use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::routes;
use crate::support::api_error;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_routing(|routing, _| {
            routing.api(routes::api::routes).routes(routes::web::routes);
        })
        .with_errors(|errors, _| {
            api_error::register(errors);
        })
}

pub fn create() -> Application {
    configure().create()
}
