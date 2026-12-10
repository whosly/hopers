use axum::{extract::ConnectInfo, middleware::Next, response::Response};
use std::net::SocketAddr;
use tracing::info;

/// 简单的HTTP请求日志中间件
pub async fn log_requests(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: axum::http::Request<axum::body::Body>,
    next: Next,
) -> Response {
    let method = request.method().as_str().to_string();
    let uri = request.uri().clone();
    let client_ip = addr.ip();

    let start = std::time::Instant::now();
    let response = next.run(request).await;
    let latency = start.elapsed();

    // 根据延迟时间选择合适的单位
    let (time_value, time_unit) = if latency.as_millis() >= 1 {
        (latency.as_millis(), "ms")
    } else if latency.as_micros() >= 1 {
        (latency.as_micros(), "µs")
    } else {
        (latency.as_nanos(), "ns")
    };

    // 状态码只写纯文本，不在这里拼 ANSI 转义序列：
    // 转义序列写进消息正文后，控制台会把它原样打印成 `\x1b[...`，
    // JSON 日志文件里也会多出无意义的控制字符；
    // 颜色统一由 tracing 的 ANSI 开关控制（见 src/logging/mod.rs）。
    //
    // 各列的宽度对齐依赖格式化时的填充：`http::Method` 的 Display 走
    // `write_str`，会绕过宽度设置，所以方法列先转成字符串再格式化。
    let status_code = response.status().as_u16();

    info!(
        "{:>3} {:>4} | {:<15} | {:>4}{} | {}",
        status_code, method, client_ip, time_value, time_unit, uri
    );

    response
}
