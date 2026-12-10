//! 客户端 IP 解析
//!
//! 限频、账号锁定与审计都用这里的口径取客户端 IP。
//!
//! 直接读 `X-Forwarded-For` 是错的：任何客户端都能伪造这个头，
//! 伪造后限频会被绕过、审计会指向假地址。
//!
//! 这里的规则：
//!   直连地址属于可信代理网段时，才采信转发头；
//!   否则用直连地址。
//!
//! 可信代理网段走配置，默认只信任本机与私有网段——
//! 私有网段是内部代理（负载均衡、网关）的常见位置。

use std::net::{IpAddr, Ipv4Addr};

use axum::http::HeaderMap;

/// 可信代理配置
#[derive(Debug, Clone)]
pub struct TrustedProxies {
    /// 精确匹配的地址
    exact: Vec<IpAddr>,
    /// 允许的网段（只支持 IPv4，够用且不易写错）
    networks: Vec<(Ipv4Addr, u8)>,
}

/// 默认可信代理地址列表
///
/// 信任回环与私有网段：私有网段是内部代理（负载均衡、网关）的常见位置，
/// 回环是本机 nginx。公网地址不在其中，直连公网客户端的转发头一律不采信。
pub const DEFAULT_TRUSTED_SPEC: &str = "127.0.0.1,::1,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";

impl TrustedProxies {
    /// 不信任任何代理
    pub fn none() -> Self {
        Self {
            exact: Vec::new(),
            networks: Vec::new(),
        }
    }

    /// 按配置构造可信代理集合
    ///
    /// 配置项是逗号分隔的地址列表，支持单个地址与 CIDR 网段：
    /// `127.0.0.1,10.0.0.0/8,192.168.0.0/16`
    ///
    /// 解析不了的条目直接跳过，不让一条写错的配置让服务起不来：
    /// 可信代理配错的后果是取不到真实客户端 IP（限频更严），
    /// 而服务启动失败的后果是整个站点不可用，后者更糟。
    ///
    /// 空配置表示不信任任何代理：转发头一律不采信。
    pub fn from_spec(spec: &str) -> Self {
        let mut proxies = Self::none();

        for item in spec.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }

            match item.split_once('/') {
                Some((addr, prefix)) => {
                    let (Ok(addr), Ok(prefix)) =
                        (addr.trim().parse::<Ipv4Addr>(), prefix.trim().parse::<u8>())
                    else {
                        continue;
                    };
                    if prefix <= 32 {
                        proxies.networks.push((addr, prefix));
                    }
                }
                None => {
                    if let Ok(addr) = item.parse::<IpAddr>() {
                        proxies.exact.push(addr);
                    }
                }
            }
        }

        proxies
    }

    /// 判断地址是否属于可信代理
    pub fn is_trusted(&self, addr: &IpAddr) -> bool {
        if self.exact.contains(addr) {
            return true;
        }

        match addr {
            IpAddr::V4(ip) => self.networks.iter().any(|(base, prefix)| {
                let mask = prefix_mask(*prefix);
                (u32::from(*ip) & mask) == (u32::from(*base) & mask)
            }),
            IpAddr::V6(_) => false,
        }
    }
}

/// CIDR 前缀对应的掩码
///
/// `/8` 对应 `0xFF000000`：保留高 8 位，其余清零。
/// 前缀为 0 时掩码是全 0，表示匹配所有地址。
fn prefix_mask(prefix: u8) -> u32 {
    match prefix {
        0 => 0,
        p => u32::MAX << (32 - u32::from(p)),
    }
}

/// 解析客户端 IP
///
/// `direct` 是连接的直连地址（来自 `ConnectInfo`），
/// `headers` 是请求头。
///
/// 返回值优先取转发头中的第一个地址，但那只在直连地址可信时生效。
pub fn client_ip(direct: IpAddr, headers: &HeaderMap, trusted: &TrustedProxies) -> IpAddr {
    if !trusted.is_trusted(&direct) {
        return direct;
    }

    for header in ["x-forwarded-for", "x-real-ip"] {
        if let Some(value) = headers.get(header)
            && let Ok(text) = value.to_str()
            && let Some(ip) = first_valid_ip(text)
        {
            return ip;
        }
    }

    direct
}

/// 取文本里的第一个合法 IP
///
/// `X-Forwarded-For` 的格式是 `客户端, 代理1, 代理2`，
/// 最左边是最初的客户端。
fn first_valid_ip(text: &str) -> Option<IpAddr> {
    for part in text.split(',') {
        let candidate = part.trim();
        if candidate.is_empty() {
            continue;
        }
        if let Ok(ip) = candidate.parse::<IpAddr>() {
            return Some(ip);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderName, HeaderValue};

    fn headers_with(name: &str, value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
        headers.insert(name, HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn uses_direct_ip_when_proxy_is_untrusted() {
        let headers = headers_with("x-forwarded-for", "1.2.3.4");
        let direct: IpAddr = "203.0.113.5".parse().unwrap();
        let trusted = TrustedProxies::none();

        assert_eq!(client_ip(direct, &headers, &trusted), direct);
    }

    #[test]
    fn uses_forwarded_ip_when_proxy_is_trusted() {
        let headers = headers_with("x-forwarded-for", "1.2.3.4");
        let direct: IpAddr = "10.0.0.1".parse().unwrap();
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);

        assert_eq!(
            client_ip(direct, &headers, &trusted),
            "1.2.3.4".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn takes_leftmost_address_in_chain() {
        let headers = headers_with("x-forwarded-for", "1.2.3.4, 10.0.0.1, 10.0.0.2");
        let direct: IpAddr = "10.0.0.1".parse().unwrap();
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);

        assert_eq!(
            client_ip(direct, &headers, &trusted),
            "1.2.3.4".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn skips_invalid_entries() {
        let headers = headers_with("x-forwarded-for", "unknown, 1.2.3.4");
        let direct: IpAddr = "10.0.0.1".parse().unwrap();
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);

        assert_eq!(
            client_ip(direct, &headers, &trusted),
            "1.2.3.4".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn falls_back_to_direct_when_header_absent() {
        let headers = HeaderMap::new();
        let direct: IpAddr = "10.0.0.1".parse().unwrap();
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);

        assert_eq!(client_ip(direct, &headers, &trusted), direct);
    }

    #[test]
    fn falls_back_to_direct_when_header_garbage() {
        let headers = headers_with("x-forwarded-for", "not-an-ip");
        let direct: IpAddr = "10.0.0.1".parse().unwrap();
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);

        assert_eq!(client_ip(direct, &headers, &trusted), direct);
    }

    #[test]
    fn trusts_private_networks_by_default() {
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);
        assert!(trusted.is_trusted(&"10.1.2.3".parse().unwrap()));
        assert!(trusted.is_trusted(&"192.168.1.1".parse().unwrap()));
        assert!(trusted.is_trusted(&"172.16.0.1".parse().unwrap()));
        assert!(!trusted.is_trusted(&"8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn public_ip_is_not_trusted() {
        let trusted = TrustedProxies::from_spec(DEFAULT_TRUSTED_SPEC);
        assert!(!trusted.is_trusted(&"203.0.113.5".parse().unwrap()));
    }

    #[test]
    fn parses_spec_with_addresses_and_networks() {
        let trusted = TrustedProxies::from_spec("127.0.0.1,10.0.0.0/8");
        assert!(trusted.is_trusted(&"127.0.0.1".parse().unwrap()));
        assert!(trusted.is_trusted(&"10.1.2.3".parse().unwrap()));
        assert!(!trusted.is_trusted(&"11.1.2.3".parse().unwrap()));
    }

    #[test]
    fn empty_spec_trusts_nothing() {
        let trusted = TrustedProxies::from_spec("");
        assert!(!trusted.is_trusted(&"127.0.0.1".parse().unwrap()));
        assert!(!trusted.is_trusted(&"10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn skips_invalid_spec_entries() {
        // 写错的条目跳过，不影响其余条目，也不让服务起不来
        let trusted = TrustedProxies::from_spec("bogus,not-an-ip/8,127.0.0.1,10.0.0.0/99");
        assert!(trusted.is_trusted(&"127.0.0.1".parse().unwrap()));
        assert!(!trusted.is_trusted(&"10.0.0.1".parse().unwrap()));
    }
}
