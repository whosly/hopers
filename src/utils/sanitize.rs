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

/// 清洗上传文件的原始文件名
///
/// 原始文件名由客户端提供，既可能带目录成分（`a/b/c.png`），
/// 也可能夹带控制字符或超长。这里只保留末段文件名并去掉控制字符，
/// 长度上限按数据库列的存储能力收敛，避免异常输入撑爆记录。
///
/// 返回 `None` 表示没有可用文件名，调用方应按"未记录"处理。
pub fn sanitize_original_name(name: &str) -> Option<String> {
    // 目录成分一律丢弃：原始名只用于展示与搜索，不参与任何路径拼接
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();

    let cleaned: String = base.chars().filter(|c| !c.is_control()).collect();

    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 截断按字符计数，避免切在多字节字符中间产生乱码
    Some(trimmed.chars().take(MAX_ORIGINAL_NAME_LENGTH).collect())
}

/// 原始文件名的最大保留长度
pub const MAX_ORIGINAL_NAME_LENGTH: usize = 255;

#[cfg(test)]
mod tests {
    use super::sanitize_log_text;
    use super::{MAX_ORIGINAL_NAME_LENGTH, sanitize_original_name};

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

    #[test]
    fn keeps_plain_filename() {
        assert_eq!(
            sanitize_original_name("photo.png"),
            Some("photo.png".to_owned())
        );
        assert_eq!(
            sanitize_original_name("  照片 原图 .jpg  "),
            Some("照片 原图 .jpg".to_owned())
        );
    }

    #[test]
    fn strips_directory_components() {
        assert_eq!(
            sanitize_original_name("../../etc/passwd"),
            Some("passwd".to_owned())
        );
        assert_eq!(
            sanitize_original_name("C:\\Users\\test\\pic.png"),
            Some("pic.png".to_owned())
        );
    }

    #[test]
    fn strips_control_characters() {
        assert_eq!(
            sanitize_original_name("a\nb.png"),
            Some("ab.png".to_owned())
        );
    }

    #[test]
    fn rejects_empty_names() {
        assert_eq!(sanitize_original_name(""), None);
        assert_eq!(sanitize_original_name("   "), None);
        assert_eq!(sanitize_original_name("/"), None);
    }

    #[test]
    fn truncates_overlong_names() {
        let long = "a".repeat(MAX_ORIGINAL_NAME_LENGTH + 50);
        let result = sanitize_original_name(&long).expect("长文件名应保留截断结果");
        assert_eq!(result.chars().count(), MAX_ORIGINAL_NAME_LENGTH);
    }
}
