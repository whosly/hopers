pub mod auth_handler;
pub mod cache_handler;
pub mod config_handler;
pub mod folder_handler;
pub mod health_handler;
pub mod image_handler;
pub mod monitor_handler;
pub mod pages;

pub use auth_handler::routes as auth_routes;
pub use cache_handler::{auto_cleanup_cache, clear_all_cache, decay_heat_scores, get_cache_stats};
pub use config_handler::{update_runtime_config, update_site_config};
pub use folder_handler::{
    create_folder, delete_folder, get_folder_tree, list_folders, move_images, rename_folder,
};
pub use health_handler::{get_system_stats, health_check_detailed};
pub use image_handler::{
    delete_image, get_image, get_image_info, get_stats, query_images_get, query_images_post,
    upload_image,
};
pub use monitor_handler::routes as monitor_routes;
pub use pages::{
    admin_account, admin_cache, admin_dashboard, admin_forgot_password, admin_images, admin_login,
    admin_monitor, admin_reset_password, admin_settings, cache_management_redirect, docs_page,
    home_page, serve_asset,
};
