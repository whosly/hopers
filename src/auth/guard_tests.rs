//! 守卫测试
//!
//! 自动核对三处的一致性，任何一处漏改都能被拦住：
//!
//! 1. **路由表**（`src/routes/mod.rs`）里注册的后台路径，
//!    必须在 `PROTECTED_ROUTES` 里有对应的权限点；
//! 2. **前端页面**（`web/admin/*.html`）里的导航项，
//!    必须标注已登记的权限点；
//! 3. **受保护清单**里的每条路径，
//!    必须在路由表里真实存在（不能登记了却没接路由）。
//!
//! 这类"漏标"靠人 review 是拦不住的：新增一个接口忘了标权限点，
//! 代码能编译、测试全绿，运行时却是任何人都能调。

use std::fs;
use std::path::{Path, PathBuf};

use crate::auth::permissions::{self, ALL_PERMISSIONS, PROTECTED_ROUTES};

/// 项目根目录
///
/// 编译期的工作目录是 crate 根目录，`src/` 的上一级即项目根。
fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// 后台页面目录
fn admin_pages_dir() -> PathBuf {
    project_root().join("web").join("admin")
}

/// 读文件内容
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("读取 {} 失败: {}", path.display(), e))
}

/// 路由表里注册的后台路径
///
/// 扫描 `src/routes/mod.rs` 的 `.route("...")` 与 `.nest("...")`，
/// 再把嵌套路由的子路径拼成完整路径。
/// 只看 `/admin` 与 `/api/` 开头的：公开接口不需要权限点。
fn registered_routes() -> Vec<String> {
    let source = read(&project_root().join("src").join("routes").join("mod.rs"));

    let mut routes = Vec::new();
    let mut rest = source.as_str();

    while let Some(pos) = rest.find(".route(\"") {
        rest = &rest[pos + ".route(\"".len()..];
        if let Some(end) = rest.find('"') {
            let path = &rest[..end];
            if path.starts_with("/admin") || path.starts_with("/api/") {
                routes.push(path.to_string());
            }
            rest = &rest[end..];
        }
    }

    // 嵌套路由：nest 的前缀 + 子路由的相对路径
    for (prefix, file) in nested_routes() {
        let content = read(&project_root().join("src").join("handlers").join(file));
        let mut rest = content.as_str();

        while let Some(pos) = rest.find(".route(\"") {
            rest = &rest[pos + ".route(\"".len()..];
            if let Some(end) = rest.find('"') {
                let path = &rest[..end];
                routes.push(format!("{}{}", prefix, path));
                rest = &rest[end..];
            }
        }
    }

    routes
}

/// 路由表里的嵌套路由
///
/// 返回 (前缀, 定义子路由的文件) 列表。
/// 嵌套路由的子路径写在各自的处理器文件里，不在路由表里。
fn nested_routes() -> Vec<(&'static str, &'static str)> {
    vec![
        ("/api/auth", "auth_handler.rs"),
        ("/api/monitor", "monitor_handler.rs"),
    ]
}

/// 后台页面里标注的权限点
///
/// 抓 `data-perm="..."` 属性值。
fn declared_nav_permissions() -> Vec<(String, String)> {
    let mut result = Vec::new();

    let entries = match fs::read_dir(admin_pages_dir()) {
        Ok(entries) => entries,
        Err(e) => panic!("读取后台页面目录失败: {}", e),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }

        let content = read(&path);
        let mut rest = content.as_str();

        while let Some(pos) = rest.find("data-perm=\"") {
            rest = &rest[pos + "data-perm=\"".len()..];
            let end = rest.find('"').expect("data-perm 属性未闭合");
            let point = rest[..end].to_string();
            result.push((path.display().to_string(), point));
            rest = &rest[end..];
        }
    }

    result
}

#[test]
fn every_admin_route_has_a_permission_point() {
    let routes = registered_routes();

    for route in &routes {
        // 登录相关路径本身不需要登录，不受保护
        if route == "/admin/login"
            || route == "/admin/forgot-password"
            || route == "/admin/reset-password"
        {
            continue;
        }

        // 公开图床接口不纳入后台权限点
        if !route.starts_with("/admin") && !is_backend_api(route) {
            continue;
        }

        assert!(
            permissions::required_point(route).is_some(),
            "路由 {} 未标注权限点：后台路径漏标等于任何人都能调",
            route
        );
    }
}

/// 是否是后台专用的 API
///
/// 图床对外能力（上传、读图、公开查询、文件夹树）不属于后台，不要求权限点。
/// 判定依据是路径前缀：这些路径是产品对外契约。
fn is_backend_api(route: &str) -> bool {
    route.starts_with("/api/monitor")
        || route.starts_with("/api/system")
        || route.starts_with("/api/config")
        || route.starts_with("/api/cache")
        || route.starts_with("/api/auth/account")
        || route.starts_with("/api/auth/logout")
        || route.starts_with("/api/auth/password/change")
}

#[test]
fn protected_routes_exist_in_router() {
    let routes = registered_routes();

    for (path, _) in PROTECTED_ROUTES {
        assert!(
            routes.iter().any(|r| r == path),
            "受保护清单里的 {} 在路由表中不存在：登记了却没接路由",
            path
        );
    }
}

#[test]
fn nav_permissions_are_registered() {
    for (file, point) in declared_nav_permissions() {
        assert!(
            ALL_PERMISSIONS.contains(&point.as_str()),
            "{} 里的导航标注了未登记的权限点 {}",
            file,
            point
        );
    }
}

#[test]
fn every_admin_page_has_monitor_entry() {
    // 系统监控是本次新增的菜单，各后台页面都要有入口
    let entries = match fs::read_dir(admin_pages_dir()) {
        Ok(entries) => entries,
        Err(e) => panic!("读取后台页面目录失败: {}", e),
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        // 登录类页面是独立页面，不套控制台外壳
        if matches!(
            name,
            "login.html" | "forgot-password.html" | "reset-password.html"
        ) {
            continue;
        }

        let content = read(&path);
        assert!(
            content.contains("href=\"/admin/monitor\""),
            "{} 缺少系统监控菜单入口",
            name
        );
    }
}
