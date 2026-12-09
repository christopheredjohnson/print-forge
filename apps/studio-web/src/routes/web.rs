use laravel::prelude::*;

use crate::http::handlers::editor;

pub fn routes(route: &mut Router) {
    route.fallback(editor::show);
}
