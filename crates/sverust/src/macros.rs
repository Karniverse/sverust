/// Load the generated `dist/assets.rs` module into a `sverust::Assets` value.
#[macro_export]
macro_rules! assets {
    () => {{
        mod __sverust_assets {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/dist/assets.rs"));
        }
        __sverust_assets::assets()
    }};
}

/// Attach CLI-generated embedded static HTML from `dist/static-html.rs` to an `App`.
#[macro_export]
macro_rules! built_html {
    ($app:expr) => {{
        mod __sverust_static_html {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/dist/static-html.rs"));
        }
        $app.with_static_html(__sverust_static_html::static_html())
    }};
}

/// Build a `sverust::App` automatically from `dist/assets.rs` and `dist/routes.rs`.
#[macro_export]
macro_rules! app {
    () => {{
        mod __sverust_generated_app {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/dist/routes.rs"));
        }
        $crate::built_html!(__sverust_generated_app::build_app(None))
    }};
    ($locale:expr) => {{
        mod __sverust_generated_app {
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/dist/routes.rs"));
        }
        $crate::built_html!(__sverust_generated_app::build_app(Some($locale)))
    }};
}
