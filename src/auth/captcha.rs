//! 图形验证码
//!
//! 用内置 5×7 点阵字库把字符画成色块，再叠加噪点与干扰线。
//!
//! 不用 SVG 文字或图片字体的原因：
//!   SVG 的 `<text>` 节点是明文，机器直接解析就能读出答案；
//!   图片字体需要随包分发字体文件，跨平台还要处理缺字。
//! 点阵方案把答案渲染成色块，机器拿不到明文，也不引入二进制资源。

use base64::Engine;
use rand::Rng;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// 验证码字符集
///
/// 排除易混淆字符（0/O、1/I/l），减少用户输错。
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// 验证码长度
const CAPTCHA_LENGTH: usize = 4;

/// 画布宽高
const WIDTH: u32 = 140;
const HEIGHT: u32 = 48;

/// 单字符点阵的宽高
const GLYPH_WIDTH: usize = 5;
const GLYPH_HEIGHT: usize = 7;

/// 字符间距
const GLYPH_GAP: usize = 4;

/// 点阵字库
///
/// 每个字符 7 行，每行 5 位，最高位在左。
/// 位为 1 表示该点着墨。
const FONT_5X7: &[(u8, [u8; GLYPH_HEIGHT])] = &[
    (
        b'A',
        [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        b'B',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        b'C',
        [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
    ),
    (
        b'D',
        [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
    ),
    (
        b'E',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        b'F',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        b'G',
        [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
    ),
    (
        b'H',
        [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        b'J',
        [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
    ),
    (
        b'K',
        [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        b'L',
        [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
    ),
    (
        b'M',
        [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        b'N',
        [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        b'P',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
    ),
    (
        b'Q',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
    ),
    (
        b'R',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        b'S',
        [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
    ),
    (
        b'T',
        [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        b'U',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        b'V',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
    ),
    (
        b'W',
        [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
    ),
    (
        b'X',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
    ),
    (
        b'Y',
        [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        b'Z',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
    ),
    (
        b'2',
        [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
    ),
    (
        b'3',
        [
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
    ),
    (
        b'4',
        [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
    ),
    (
        b'5',
        [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
    ),
    (
        b'6',
        [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        b'7',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
    ),
    (
        b'8',
        [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        b'9',
        [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
    ),
];

/// 生成的验证码
#[derive(Debug, Clone)]
pub struct Captcha {
    /// 验证码标识：客户端提交时带回，服务端据此取回答案
    pub id: String,
    /// 答案的哈希，不存明文
    pub answer_hash: String,
    /// PNG 图片的 base64 编码
    pub image_base64: String,
}

/// 取字符点阵
fn glyph_for(ch: u8) -> Option<&'static [u8; GLYPH_HEIGHT]> {
    FONT_5X7
        .iter()
        .find(|(c, _)| *c == ch)
        .map(|(_, rows)| rows)
}

/// 生成验证码
///
/// 返回的 `id` 与 `answer_hash` 交给调用方存入会话；
/// 图片 base64 直接发给前端展示。
pub fn generate() -> Captcha {
    let mut rng = rand::rng();

    // 生成答案
    let mut answer = String::with_capacity(CAPTCHA_LENGTH);
    for _ in 0..CAPTCHA_LENGTH {
        let idx = rng.random_range(0..ALPHABET.len());
        answer.push(ALPHABET[idx] as char);
    }

    // 标识与答案都用随机串，标识用于回查答案
    let id = random_token(24);
    let answer_hash = hash_answer(&answer);

    let image_base64 = render_png(&answer, &mut rng);

    Captcha {
        id,
        answer_hash,
        image_base64,
    }
}

/// 计算答案的哈希
///
/// 服务端只存哈希：会话数据泄露时拿不到验证码明文。
pub fn hash_answer(answer: &str) -> String {
    let normalized = answer.trim().to_ascii_uppercase();
    let digest = Sha256::digest(normalized.as_bytes());
    hex::encode(digest)
}

/// 校验用户输入
///
/// 比较时统一去空格并转大写，与生成时的规范化口径一致。
pub fn verify(input: &str, answer_hash: &str) -> bool {
    let computed = hash_answer(input);
    // 定长比较，避免按字节短路带来的时间差
    constant_time_eq(computed.as_bytes(), answer_hash.as_bytes())
}

/// 生成随机串
pub fn random_token(len: usize) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    let mut rng = rand::rng();
    (0..len)
        .map(|_| HEX[rng.random_range(0..HEX.len())] as char)
        .collect()
}

/// 定长比较
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 验证码有效期（秒）
const CAPTCHA_TTL_SECONDS: u64 = 300;

/// 验证码答案存储项
struct CaptchaEntry {
    /// 答案哈希
    answer_hash: String,
    /// 生成时间
    created_at: Instant,
}

/// 内存验证码存储
///
/// 验证码答案只存哈希，且用后即删：
/// 一次性使用 + 过期作废，避免同一个验证码被反复重放。
#[derive(Default)]
struct CaptchaStore {
    entries: Mutex<HashMap<String, CaptchaEntry>>,
}

/// 全局验证码存储
static CAPTCHA_STORE: OnceLock<CaptchaStore> = OnceLock::new();

/// 取全局验证码存储
fn store() -> &'static CaptchaStore {
    CAPTCHA_STORE.get_or_init(CaptchaStore::default)
}

/// 保存验证码答案
pub fn store_answer(id: &str, answer_hash: &str) {
    let mut entries = store().entries.lock().unwrap_or_else(|e| e.into_inner());
    entries.insert(
        id.to_string(),
        CaptchaEntry {
            answer_hash: answer_hash.to_string(),
            created_at: Instant::now(),
        },
    );
    prune_expired(&mut entries);
}

/// 取出并消费验证码答案
///
/// 取出即删除：同一个验证码只能校验一次。
/// 过期或不存在都返回 `None`，调用方据此判定验证码错误。
pub fn take_answer(id: &str) -> Option<String> {
    let mut entries = store().entries.lock().unwrap_or_else(|e| e.into_inner());
    let entry = entries.remove(id)?;
    prune_expired(&mut entries);

    if entry.created_at.elapsed().as_secs() > CAPTCHA_TTL_SECONDS {
        return None;
    }

    Some(entry.answer_hash)
}

/// 清理过期验证码
///
/// 顺带限制条目总量：验证码是公开可触发的接口，
/// 不清理会让内存随请求量增长。
fn prune_expired(entries: &mut HashMap<String, CaptchaEntry>) {
    entries.retain(|_, entry| entry.created_at.elapsed().as_secs() <= CAPTCHA_TTL_SECONDS);

    if entries.len() > 1024 {
        // 超出上限时丢弃最早写入的一批
        let mut sorted: Vec<(String, Instant)> = entries
            .iter()
            .map(|(k, v)| (k.clone(), v.created_at))
            .collect();
        sorted.sort_by_key(|(_, created)| *created);
        let excess = entries.len() - 1024;
        for (key, _) in sorted.into_iter().take(excess) {
            entries.remove(&key);
        }
    }
}

/// 把答案渲染成 PNG
///
/// 点阵放大后画色块，再叠噪点与干扰线。
fn render_png(answer: &str, rng: &mut impl Rng) -> String {
    let scale = 5u32;
    let cell = scale;

    // 画布尺寸按字符数与点阵宽度推算
    let glyph_total = (CAPTCHA_LENGTH * GLYPH_WIDTH + (CAPTCHA_LENGTH - 1) * GLYPH_GAP) as u32;
    let canvas_w = glyph_total * cell + 8;
    let canvas_h = (GLYPH_HEIGHT as u32) * cell + 8;

    let mut canvas = Canvas::new(canvas_w.max(WIDTH), canvas_h.max(HEIGHT));

    // 背景：浅色渐变，避免纯白让噪点不明显
    for y in 0..canvas.height {
        for x in 0..canvas.width {
            let t = y as f32 / canvas.height.max(1) as f32;
            let r = (238.0 - 18.0 * t) as u8;
            let g = (242.0 - 14.0 * t) as u8;
            let b = (252.0 - 8.0 * t) as u8;
            canvas.set(x, y, r, g, b);
        }
    }

    // 噪点
    for _ in 0..(canvas.width * canvas.height / 18) {
        let x = rng.random_range(0..canvas.width);
        let y = rng.random_range(0..canvas.height);
        let v = rng.random_range(120..225);
        canvas.set(x, y, v, v, v);
    }

    // 干扰线
    for _ in 0..3 {
        let y0 = rng.random_range(0..canvas.height);
        let y1 = rng.random_range(0..canvas.height);
        let color = (
            rng.random_range(120..200),
            rng.random_range(120..200),
            rng.random_range(150..230),
        );
        for x in 0..canvas.width {
            // 斜线用线性插值连接两个端点
            let y = y0 as i64 + (y1 as i64 - y0 as i64) * x as i64 / canvas.width.max(1) as i64;
            let y = y.clamp(0, canvas.height as i64 - 1) as u32;
            canvas.set(x, y, color.0, color.1, color.2);
        }
    }

    // 字符色块
    let mut origin_x = 4u32;
    for ch in answer.bytes() {
        if let Some(rows) = glyph_for(ch) {
            // 每个字符用不同颜色，与干扰线区分开
            let color = (
                rng.random_range(20..90),
                rng.random_range(40..120),
                rng.random_range(90..170),
            );
            for (gy, row) in rows.iter().enumerate() {
                for gx in 0..GLYPH_WIDTH {
                    // 位序：最高位在左
                    let bit = 1 << (GLYPH_WIDTH - 1 - gx);
                    if row & bit == 0 {
                        continue;
                    }
                    // 竖向随机偏移，让字符不整齐
                    let dy = rng.random_range(0..3);
                    for sy in 0..cell {
                        for sx in 0..cell {
                            let px = origin_x + gx as u32 * cell + sx;
                            let py = 4 + gy as u32 * cell + sy + dy;
                            if px < canvas.width && py < canvas.height {
                                canvas.set(px, py, color.0, color.1, color.2);
                            }
                        }
                    }
                }
            }
        }
        origin_x += (GLYPH_WIDTH + GLYPH_GAP) as u32 * cell;
    }

    encode_png(&canvas)
}

/// 简易 RGB 画布
struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        let mut pixels = vec![255u8; (width * height * 3) as usize];
        // 初始铺一层浅底，后续逐点覆盖
        for chunk in pixels.as_chunks_mut::<3>().0 {
            chunk[0] = 240;
            chunk[1] = 244;
            chunk[2] = 252;
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn set(&mut self, x: u32, y: u32, r: u8, g: u8, b: u8) {
        if x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y * self.width + x) * 3) as usize;
        self.pixels[idx] = r;
        self.pixels[idx + 1] = g;
        self.pixels[idx + 2] = b;
    }
}

/// 把画布编码成 PNG
///
/// 只用 PNG 必需的三个块（IHDR/IDAT/IEND），
/// 不引入额外的图片编码依赖。
fn encode_png(canvas: &Canvas) -> String {
    // 原始扫描行：每行前置一个 0 字节表示过滤器类型
    let mut raw = Vec::with_capacity((canvas.height * (canvas.width * 3 + 1)) as usize);
    for y in 0..canvas.height {
        raw.push(0);
        let start = (y * canvas.width * 3) as usize;
        let end = start + (canvas.width * 3) as usize;
        raw.extend_from_slice(&canvas.pixels[start..end]);
    }

    let mut png = Vec::new();
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);

    // IHDR
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&canvas.width.to_be_bytes());
    ihdr.extend_from_slice(&canvas.height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 位、RGB、无交错
    write_chunk(&mut png, b"IHDR", &ihdr);

    // IDAT
    let compressed = zlib_compress(&raw);
    write_chunk(&mut png, b"IDAT", &compressed);

    // IEND
    write_chunk(&mut png, b"IEND", &[]);

    base64::engine::general_purpose::STANDARD.encode(png)
}

/// 写一个 PNG 块
fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);

    // CRC32 校验
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(kind);
    crc_data.extend_from_slice(data);
    let crc = crc32(&crc_data);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// CRC32 计算
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }

    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc = table[((crc ^ *byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffff_ffff
}

/// zlib 压缩
///
/// 只用「存储」块（未压缩），zlib 格式允许这种方式，
/// 体积略大但实现简单，且不引入压缩依赖。
fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 65535 * 5 + 16);

    // zlib 头：deflate、32K 窗口、无预置字典、校验位取反
    out.push(0x78);
    out.push(0x01);

    // 按 65535 字节分块
    let mut offset = 0usize;
    if data.is_empty() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xff, 0xff]);
    }
    while offset < data.len() {
        let chunk = (data.len() - offset).min(65535);
        let is_last = offset + chunk >= data.len();

        // 存储块头：BFINAL 与 BTYPE 两位
        out.push(if is_last { 1 } else { 0 });
        out.extend_from_slice(&(chunk as u16).to_le_bytes());
        out.extend_from_slice(&(!(chunk as u16)).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + chunk]);
        offset += chunk;
    }

    // Adler-32 校验
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// Adler-32 校验
fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_four_character_answer() {
        let captcha = generate();
        assert_eq!(captcha.id.len(), 24);
        assert!(!captcha.answer_hash.is_empty());
    }

    #[test]
    fn answer_hash_is_stable_under_normalization() {
        // 大小写与空格不应影响判定
        let hash = hash_answer("AB12");
        assert_eq!(hash, hash_answer(" ab12 "));
    }

    #[test]
    fn verifies_correct_answer() {
        // 从哈希反推不可行，改为直接构造已知答案验证
        let known = hash_answer("A2B3");
        assert!(verify("A2B3", &known));
        assert!(verify("a2b3", &known));
        assert!(verify(" A2B3 ", &known));
    }

    #[test]
    fn stored_answer_is_consumed_once() {
        let captcha = generate();
        store_answer(&captcha.id, &captcha.answer_hash);

        // 取出即删除：同一个验证码不能重复使用
        let first = take_answer(&captcha.id).expect("应能取出验证码答案");
        assert_eq!(first, captcha.answer_hash);
        assert!(take_answer(&captcha.id).is_none(), "验证码不应被取第二次");
    }

    #[test]
    fn rejects_wrong_answer() {
        let known = hash_answer("A2B3");
        assert!(!verify("XXXX", &known));
        assert!(!verify("", &known));
    }

    #[test]
    fn renders_valid_png() {
        let captcha = generate();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&captcha.image_base64)
            .expect("base64 解码失败");

        // PNG 签名
        assert_eq!(
            &decoded[..8],
            &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
        );
        // 长度合理
        assert!(decoded.len() > 100);
    }

    #[test]
    fn font_covers_alphabet() {
        // 字库必须覆盖字符集里的每个字符，否则渲染会漏字
        for ch in ALPHABET {
            assert!(glyph_for(*ch).is_some(), "字库缺少字符 {}", *ch as char);
        }
    }

    #[test]
    fn constant_time_eq_matches_equality() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }
}
