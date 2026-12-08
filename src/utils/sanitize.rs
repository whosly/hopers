/// 清洗用户可控文本，使其可安全地写入日志或响应头
///
/// 外部输入可能包含换行、制表符等控制字符。直接写入日志会造成日志注入
/// （伪造日志行），写入 HTTP 响应头则会导致请求失败。
/// 这里将控制字符统一替换为转义形式，同时保留可读性。
pub fn sanitize_log_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len());

    for ch in text.chars() {
        match ch {
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if c.is_control() => result.push_str(&format!("\\u{{{:04x}}}", c as u32)),
            c => result.push(c),
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::sanitize_log_text;

    #[test]
    fn escapes_control_characters() {
        assert_eq!(sanitize_log_text("a\nb"), "a\\nb");
        assert_eq!(sanitize_log_text("a\r\nb"), "a\\r\\nb");
        assert_eq!(sanitize_log_text("a\tb"), "a\\tb");
        assert_eq!(sanitize_log_text("a\u{0}b"), "a\\u{0000}b");
    }

    #[test]
    fn keeps_normal_text_intact() {
        assert_eq!(sanitize_log_text("w800_jpeg_q90"), "w800_jpeg_q90");
        assert_eq!(sanitize_log_text("中文参数"), "中文参数");
    }
}
