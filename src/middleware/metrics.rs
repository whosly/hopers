//! 请求计数
//!
//! 监控页的「请求统计」需要服务运行期的请求数据，
//! 数据来自请求计数中间件。
//!
//! 计数只保留路径模板（如 `/images/:filename`），不记录原始 URL：
//! 原始 URL 里的文件名是用户数据，留着没有价值还会撑爆内存。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use axum::middleware::Next;
use axum::response::Response;

/// 路径类别
///
/// 按前缀归类，避免为每个文件名建一个条目。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RouteClass {
    /// 首页
    Home,
    /// 文档页
    Docs,
    /// 后台页面
    Admin,
    /// 静态资源
    Asset,
    /// 上传接口
    Upload,
    /// 图片读取
    Image,
    /// 认证接口
    Auth,
    /// 系统接口
    System,
    /// 缓存接口
    Cache,
    /// 文件夹接口
    Folder,
    /// 图片查询接口
    ImageQuery,
    /// 健康检查
    Health,
    /// 其它
    Other,
}

impl RouteClass {
    /// 按路径前缀判定类别
    pub fn of(path: &str) -> Self {
        if path == "/" {
            return Self::Home;
        }
        if path.starts_with("/docs") {
            return Self::Docs;
        }
        if path.starts_with("/admin") {
            return Self::Admin;
        }
        if path.starts_with("/assets/") {
            return Self::Asset;
        }
        if path == "/upload" {
            return Self::Upload;
        }
        if path.starts_with("/api/auth") {
            return Self::Auth;
        }
        if path.starts_with("/api/cache") {
            return Self::Cache;
        }
        if path.starts_with("/api/folders") {
            return Self::Folder;
        }
        if path.starts_with("/api/images/query") {
            return Self::ImageQuery;
        }
        if path.starts_with("/api/system") || path.starts_with("/api/monitor") {
            return Self::System;
        }
        if path.starts_with("/images/") {
            return Self::Image;
        }
        if path.starts_with("/health") {
            return Self::Health;
        }
        Self::Other
    }

    /// 展示用名称
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "首页",
            Self::Docs => "文档页",
            Self::Admin => "后台页面",
            Self::Asset => "静态资源",
            Self::Upload => "上传接口",
            Self::Image => "图片读取",
            Self::Auth => "认证接口",
            Self::System => "系统接口",
            Self::Cache => "缓存接口",
            Self::Folder => "文件夹接口",
            Self::ImageQuery => "图片查询",
            Self::Health => "健康检查",
            Self::Other => "其它",
        }
    }
}

/// 单个类别的计数
#[derive(Debug, Default, Clone)]
pub struct ClassCounter {
    /// 请求总数
    pub total: u64,
    /// 成功（2xx/3xx）计数
    pub success: u64,
    /// 客户端错误（4xx）计数
    pub client_error: u64,
    /// 服务端错误（5xx）计数
    pub server_error: u64,
}

/// 请求统计快照
#[derive(Debug, Clone)]
pub struct RequestStats {
    /// 服务启动至今的总请求数
    pub total: u64,
    /// 成功计数
    pub success: u64,
    /// 客户端错误计数
    pub client_error: u64,
    /// 服务端错误计数
    pub server_error: u64,
    /// 累计处理耗时（毫秒）
    pub total_latency_ms: u64,
    /// 按类别分类的计数
    pub by_class: Vec<(RouteClass, ClassCounter)>,
    /// 服务运行时长（秒）
    pub uptime_seconds: u64,
}

/// 请求计数器
#[derive(Debug, Default)]
struct Counters {
    total: AtomicU64,
    success: AtomicU64,
    client_error: AtomicU64,
    server_error: AtomicU64,
    total_latency_ms: AtomicU64,
    by_class: Mutex<Vec<(RouteClass, ClassCounter)>>,
}

/// 全局计数器
static COUNTERS: OnceLock<Counters> = OnceLock::new();

/// 取全局计数器
fn counters() -> &'static Counters {
    COUNTERS.get_or_init(Counters::default)
}

/// 服务启动时刻
fn started_at() -> Instant {
    static STARTED: OnceLock<Instant> = OnceLock::new();
    *STARTED.get_or_init(Instant::now)
}

/// 锚定服务启动时刻
///
/// 必须在服务开始接收请求前调用：启动时刻用 `OnceLock` 惰性初始化的话，
/// 首次求值会落在第一个请求身上，运行时长会从那一刻起算，
/// 监控页的「运行时长」就成了从 0 开始。
pub fn init() {
    let _ = started_at();
}

/// 记录一次请求
fn record(class: RouteClass, status: u16, latency_ms: u64) {
    let counters = counters();

    counters.total.fetch_add(1, Ordering::Relaxed);
    counters
        .total_latency_ms
        .fetch_add(latency_ms, Ordering::Relaxed);

    if (200..400).contains(&status) {
        counters.success.fetch_add(1, Ordering::Relaxed);
    } else if (400..500).contains(&status) {
        counters.client_error.fetch_add(1, Ordering::Relaxed);
    } else if status >= 500 {
        counters.server_error.fetch_add(1, Ordering::Relaxed);
    }

    let mut classes = counters.by_class.lock().unwrap_or_else(|e| e.into_inner());
    match classes.iter_mut().find(|(c, _)| *c == class) {
        Some((_, counter)) => {
            counter.total += 1;
            if (200..400).contains(&status) {
                counter.success += 1;
            } else if (400..500).contains(&status) {
                counter.client_error += 1;
            } else if status >= 500 {
                counter.server_error += 1;
            }
        }
        None => {
            let mut counter = ClassCounter {
                total: 1,
                ..Default::default()
            };
            if (200..400).contains(&status) {
                counter.success = 1;
            } else if (400..500).contains(&status) {
                counter.client_error = 1;
            } else if status >= 500 {
                counter.server_error = 1;
            }
            classes.push((class, counter));
        }
    }
}

/// 请求计数中间件
///
/// 挂在路由最外层，统计所有请求。
pub async fn count_requests(
    request: axum::http::Request<axum::body::Body>,
    next: Next,
) -> Response {
    let class = RouteClass::of(request.uri().path());
    let start = Instant::now();

    let response = next.run(request).await;

    record(
        class,
        response.status().as_u16(),
        start.elapsed().as_millis() as u64,
    );

    response
}

/// 取请求统计快照
pub fn snapshot() -> RequestStats {
    let counters = counters();

    let classes = counters
        .by_class
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    RequestStats {
        total: counters.total.load(Ordering::Relaxed),
        success: counters.success.load(Ordering::Relaxed),
        client_error: counters.client_error.load(Ordering::Relaxed),
        server_error: counters.server_error.load(Ordering::Relaxed),
        total_latency_ms: counters.total_latency_ms.load(Ordering::Relaxed),
        by_class: classes,
        uptime_seconds: started_at().elapsed().as_secs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_routes() {
        assert_eq!(RouteClass::of("/"), RouteClass::Home);
        assert_eq!(RouteClass::of("/docs"), RouteClass::Docs);
        assert_eq!(RouteClass::of("/admin/images"), RouteClass::Admin);
        assert_eq!(RouteClass::of("/assets/theme.css"), RouteClass::Asset);
        assert_eq!(RouteClass::of("/upload"), RouteClass::Upload);
        assert_eq!(RouteClass::of("/api/auth/login"), RouteClass::Auth);
        assert_eq!(RouteClass::of("/api/cache/stats"), RouteClass::Cache);
        assert_eq!(RouteClass::of("/api/folders/list"), RouteClass::Folder);
        assert_eq!(RouteClass::of("/api/system/stats"), RouteClass::System);
        assert_eq!(RouteClass::of("/images/abc.png"), RouteClass::Image);
        assert_eq!(RouteClass::of("/health"), RouteClass::Health);
        assert_eq!(RouteClass::of("/api/unknown"), RouteClass::Other);
    }

    #[test]
    fn every_class_has_label() {
        let classes = [
            RouteClass::Home,
            RouteClass::Docs,
            RouteClass::Admin,
            RouteClass::Asset,
            RouteClass::Upload,
            RouteClass::Image,
            RouteClass::Auth,
            RouteClass::System,
            RouteClass::Cache,
            RouteClass::Folder,
            RouteClass::ImageQuery,
            RouteClass::Health,
            RouteClass::Other,
        ];
        for class in classes {
            assert!(!class.label().is_empty());
        }
    }
}
