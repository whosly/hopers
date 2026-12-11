//! 权限点目录
//!
//! 权限点格式为「模块:动作」，由接口鉴权、菜单显隐、路由守卫、按钮显隐共用同一份标识。
//!
//! 当前只有一个管理员角色，持有全部权限点：
//! 目录先立起来，后续加角色时只改角色到权限点的映射，不动各处调用点。
//!
//! 受保护路由集中登记在这里：守卫按路径查权限点，
//! 守卫测试核对「登记的路由都有权限点」「权限点都被路由消费」。

/// 控制台总览
pub const DASHBOARD_VIEW: &str = "dashboard:view";

/// 图片管理
pub const IMAGE_MANAGE: &str = "image:manage";

/// 缓存管理
pub const CACHE_MANAGE: &str = "cache:manage";

/// 系统设置
pub const SETTINGS_MANAGE: &str = "settings:manage";

/// 系统监控
pub const MONITOR_VIEW: &str = "monitor:view";

/// 查看账号信息
pub const ACCOUNT_VIEW: &str = "account:view";

/// 修改自己的密码
pub const ACCOUNT_PASSWORD: &str = "account:password";

/// 全部权限点
///
/// 新增权限点先登记到这里，守卫测试会核对没有遗漏的孤点。
pub const ALL_PERMISSIONS: &[&str] = &[
    DASHBOARD_VIEW,
    IMAGE_MANAGE,
    CACHE_MANAGE,
    SETTINGS_MANAGE,
    MONITOR_VIEW,
    ACCOUNT_VIEW,
    ACCOUNT_PASSWORD,
];

/// 管理员角色标识
pub const ROLE_ADMIN: &str = "admin";

/// 角色拥有的权限点
///
/// 当前只有管理员角色，持有全部权限点。
/// 未知角色不持有任何权限点：默认拒绝，不默认放行。
pub fn points_for_role(role: &str) -> Vec<&'static str> {
    match role {
        ROLE_ADMIN => ALL_PERMISSIONS.to_vec(),
        _ => Vec::new(),
    }
}

/// 受保护路由与权限点的对应关系
///
/// 路径写全量，不写前缀：
/// 前缀匹配容易把公开接口一起拦进来（比如 `/api/images/query` 与 `/api/images/query-cache`），
/// 出错时表现为「接口莫名 401」，排查成本高。
pub const PROTECTED_ROUTES: &[(&str, &str)] = &[
    // 后台页面
    ("/admin", DASHBOARD_VIEW),
    ("/admin/images", IMAGE_MANAGE),
    ("/admin/cache", CACHE_MANAGE),
    ("/admin/settings", SETTINGS_MANAGE),
    ("/admin/monitor", MONITOR_VIEW),
    ("/admin/account", ACCOUNT_VIEW),
    // 账号接口
    ("/api/auth/account", ACCOUNT_VIEW),
    ("/api/auth/logout", ACCOUNT_VIEW),
    ("/api/auth/password/change", ACCOUNT_PASSWORD),
    // 运维接口
    ("/api/system/stats", SETTINGS_MANAGE),
    ("/api/config/site", SETTINGS_MANAGE),
    ("/api/config/runtime", SETTINGS_MANAGE),
    ("/api/cache/stats", CACHE_MANAGE),
    ("/api/cache/cleanup/auto", CACHE_MANAGE),
    ("/api/cache/decay", CACHE_MANAGE),
    ("/api/cache/clear", CACHE_MANAGE),
    // 监控接口
    ("/api/monitor/system", MONITOR_VIEW),
    ("/api/monitor/services", MONITOR_VIEW),
    ("/api/monitor/requests", MONITOR_VIEW),
    ("/api/monitor/data", MONITOR_VIEW),
];

/// 查路径需要的权限点
///
/// 不在受保护目录里的路径返回 `None`：这类路径是公开接口，守卫直接放行。
pub fn required_point(path: &str) -> Option<&'static str> {
    PROTECTED_ROUTES
        .iter()
        .find(|(route, _)| *route == path)
        .map(|(_, point)| *point)
}

/// 权限点所属模块
///
/// 取「模块:动作」中冒号前的部分，用于菜单按模块绑定：
/// 拥有该模块任意一个权限点即显示该菜单。
pub fn module_of(point: &str) -> &str {
    point.split(':').next().unwrap_or(point)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_owns_every_permission() {
        let points = points_for_role(ROLE_ADMIN);
        assert_eq!(points.len(), ALL_PERMISSIONS.len());
        for point in ALL_PERMISSIONS {
            assert!(points.contains(point), "管理员应持有权限点 {}", point);
        }
    }

    #[test]
    fn unknown_role_owns_nothing() {
        assert!(points_for_role("unknown").is_empty());
        assert!(points_for_role("").is_empty());
    }

    #[test]
    fn protected_routes_reference_registered_points() {
        for (route, point) in PROTECTED_ROUTES {
            assert!(
                ALL_PERMISSIONS.contains(point),
                "路由 {} 引用了未登记的权限点 {}",
                route,
                point
            );
        }
    }

    #[test]
    fn every_permission_is_consumed_by_a_route() {
        for point in ALL_PERMISSIONS {
            assert!(
                PROTECTED_ROUTES.iter().any(|(_, p)| p == point),
                "权限点 {} 没有被任何路由消费",
                point
            );
        }
    }

    #[test]
    fn lookup_matches_exact_path_only() {
        assert_eq!(required_point("/admin/monitor"), Some(MONITOR_VIEW));
        assert_eq!(required_point("/api/cache/clear"), Some(CACHE_MANAGE));
        // 前缀相同但不在目录里的路径不受保护
        assert_eq!(required_point("/api/cache/clear-all"), None);
        assert_eq!(required_point("/api/images/query"), None);
        assert_eq!(required_point("/"), None);
    }

    #[test]
    fn module_is_the_part_before_colon() {
        assert_eq!(module_of(MONITOR_VIEW), "monitor");
        assert_eq!(module_of(DASHBOARD_VIEW), "dashboard");
    }
}
