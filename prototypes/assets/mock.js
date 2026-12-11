/* ==========================================================================
   HOPERS 原型 —— 静态数据源
   ==========================================================================
   原型页面不连后端，所有数据来自本文件的静态样本。
   页面里的渲染逻辑与实现完全一致（同一套 admin.js），
   差异只在数据来源：实现读接口，原型读这里的样本。

   样本字段与后端接口返回结构保持一致（字段名取自 Rust 侧的响应结构体），
   页面无需为原型做特殊分支。
   ========================================================================== */

/* --------------------------------------------------------------------------
   样本数据
   -------------------------------------------------------------------------- */

/** 站点开关（对应实现里的 {{SITE_DOCS}} / {{SITE_ADMIN}}） */
const SITE = { docs: "1", admin: "1" };

/** 系统统计（对应 GET /api/system/stats） */
const SYSTEM_STATS = {
    health: { overall: "healthy", database: "healthy" },
    database_pool: {
        active_connections: 3,
        idle_connections: 1,
        max_connections: 20,
        min_connections: 4,
        utilization_rate: 0.15,
    },
    config: {
        server: {
            host: "0.0.0.0",
            port: 3000,
            enable_cors: true,
            cors_allowed_origins: "https://example.com",
        },
        storage: {
            backend: "local",
            local: { upload_dir: "uploads" },
            s3: {
                endpoint: "",
                region: "",
                bucket: "",
                prefix: "",
                force_path_style: false,
            },
            max_file_size: 10485760,
            max_file_size_hard_cap: 104857600,
        },
        cache: {
            enable_transform_cache: true,
            max_cache_entries: 10000,
            max_cache_size: 104857600,
        },
        // 运行时配置能否写回文件：以环境变量方式启动时为 false
        writable: true,
        overridden: [],
        site: { enable_docs: true, enable_admin: true },
    },
    timestamp: 1735660800,
};

/** 图片统计（对应 GET /api/stats，对应 ImageStats） */
const STATS = {
    total_count: 128,
    total_size: 486539264,
    average_size: 3801088,
    by_type: [
        { mime_type: "image/jpeg", count: 62, total_size: 241172480 },
        { mime_type: "image/png", count: 41, total_size: 159383552 },
        { mime_type: "image/webp", count: 19, total_size: 68157440 },
        { mime_type: "image/gif", count: 6, total_size: 17825792 },
    ],
    by_time: [
        { date: "2026-01-15", count: 12, total_size: 4194304 },
        { date: "2026-01-14", count: 9, total_size: 3145728 },
        { date: "2026-01-13", count: 7, total_size: 6291456 },
        { date: "2026-01-12", count: 5, total_size: 2097152 },
    ],
};

/** 缓存统计（对应 GET /api/cache/stats，对应 CacheStats） */
const CACHE_STATS = {
    total_count: 42,
    total_size: 12582912,
    average_size: 299593,
    hit_rate: 0.8758,
    top_cached: [
        {
            cache_key: "a1b2c3d4e5f60718293a4b5c6d7e8f90@w800",
            original_hash: "a1b2c3d4e5f60718293a4b5c6d7e8f90",
            transform_params: "w800",
            file_path: "cache/a1/b2/a1b2c3d4e5f60718293a4b5c6d7e8f90@w800.webp",
            file_size: 524288,
            mime_type: "image/webp",
            created_at: "2026-01-15T09:33:02Z",
            access_count: 42,
        },
        {
            cache_key: "b2c3d4e5f60718293a4b5c6d7e8f9001@h600",
            original_hash: "b2c3d4e5f60718293a4b5c6d7e8f9001",
            transform_params: "h600",
            file_path: "cache/b2/c3/b2c3d4e5f60718293a4b5c6d7e8f9001@h600.webp",
            file_size: 262144,
            mime_type: "image/webp",
            created_at: "2026-01-15T10:13:11Z",
            access_count: 17,
        },
    ],
    last_cleanup: "2026-01-15T08:00:00Z",
};

/** 文件夹树（对应 GET /api/folders，对应 FolderNode 递归结构） */
const FOLDERS = [
    {
        id: 1,
        name: "产品截图",
        parent_id: null,
        created_at: "2026-01-10T08:12:00Z",
        image_count: 36,
        children: [
            {
                id: 3,
                name: "活动横幅",
                parent_id: 1,
                created_at: "2026-01-12T03:40:00Z",
                image_count: 12,
                children: [],
            },
        ],
    },
    {
        id: 2,
        name: "营销素材",
        parent_id: null,
        created_at: "2026-01-11T02:05:00Z",
        image_count: 24,
        children: [],
    },
];

/** 文件夹平铺列表（对应 GET /api/folders/list） */
const FOLDER_LIST = [
    { id: 1, name: "产品截图", parent_id: null, created_at: "2026-01-10T08:12:00Z", image_count: 36 },
    { id: 2, name: "营销素材", parent_id: null, created_at: "2026-01-11T02:05:00Z", image_count: 24 },
    { id: 3, name: "活动横幅", parent_id: 1, created_at: "2026-01-12T03:40:00Z", image_count: 12 },
];

/** 图片列表（对应 GET /api/images/query 的 items 项，对应 ImageInfo） */
const IMAGES = [
    {
        hash: "a1b2c3d4e5f60718293a4b5c6d7e8f90",
        size: 2480123,
        mime_type: "image/jpeg",
        extension: "jpg",
        created_at: "2026-01-15T09:32:11Z",
        last_accessed: "2026-01-18T14:05:22Z",
        access_count: 42,
        original_name: "首页首屏-2026春季.png",
    },
    {
        hash: "b2c3d4e5f60718293a4b5c6d7e8f9001",
        size: 1048576,
        mime_type: "image/png",
        extension: "png",
        created_at: "2026-01-15T10:12:03Z",
        last_accessed: "2026-01-17T08:41:09Z",
        access_count: 17,
        original_name: "产品架构图.png",
    },
    {
        hash: "c3d4e5f60718293a4b5c6d7e8f900112",
        size: 524288,
        mime_type: "image/webp",
        extension: "webp",
        created_at: "2026-01-14T16:48:37Z",
        last_accessed: "2026-01-16T11:22:58Z",
        access_count: 8,
        original_name: "活动横幅-新春.webp",
    },
    {
        hash: "d4e5f60718293a4b5c6d7e8f90011223",
        size: 3145728,
        mime_type: "image/jpeg",
        extension: "jpg",
        created_at: "2026-01-13T09:05:44Z",
        last_accessed: null,
        access_count: 0,
        original_name: "团队合影.jpg",
    },
    {
        hash: "e5f60718293a4b5c6d7e8f9001122334",
        size: 131072,
        mime_type: "image/png",
        extension: "png",
        created_at: "2026-01-12T20:31:15Z",
        last_accessed: "2026-01-15T17:03:52Z",
        access_count: 5,
        original_name: "图标集.png",
    },
];

/** 账号信息（对应 GET /api/auth/account，对应 AccountInfo） */
const ACCOUNT = {
    id: 1,
    username: "admin",
    email: "admin@example.com",
    role: "admin",
    status: "active",
    last_login_at: "2026-01-18T14:05:22Z",
    created_at: "2026-01-10T08:12:00Z",
    // 权限点与模块：与实现的权限点目录保持一致
    permissions: [
        "dashboard:view",
        "image:manage",
        "cache:manage",
        "settings:manage",
        "monitor:view",
        "account:view",
        "account:password",
    ],
    modules: ["dashboard", "image", "cache", "settings", "monitor", "account"],
};

/** 系统监控 · 系统信息（对应 GET /api/monitor/system） */
const MONITOR_SYSTEM = {
    memory: {
        process_rss: 62914560,
        process_virtual: 1073741824,
        limit: 536870912,
        limit_source: "cgroup",
        usage_ratio: 0.1172,
        available: 473956352,
    },
    cpu: { process_usage: 1.8, cores: 8, threads: 12 },
    runtime: {
        system_uptime_seconds: 864000,
        process_uptime_seconds: 7200,
        os_name: "Debian GNU/Linux 12 (bookworm)",
    },
};

/** 系统监控 · 服务状态（对应 GET /api/monitor/services） */
const MONITOR_SERVICES = {
    database: { status: "up", detail: "SQLite 连接正常" },
    storage: { status: "up", detail: "本地文件系统" },
    cache: { status: "up", detail: "转换缓存已启用" },
    mail: { status: "disabled", detail: "SMTP 未配置" },
};

/** 系统监控 · 请求统计（对应 GET /api/monitor/requests） */
const MONITOR_REQUESTS = {
    total: 18426,
    success: 17902,
    client_error: 421,
    server_error: 103,
    total_latency_ms: 96421,
    avg_latency_ms: 5.23,
    uptime_seconds: 7200,
    by_class: [
        { class: "图片读取", total: 12048, success: 12048, client_error: 0, server_error: 0 },
        { class: "后台页面", total: 3126, success: 3118, client_error: 6, server_error: 2 },
        { class: "系统接口", total: 1284, success: 1279, client_error: 4, server_error: 1 },
        { class: "缓存接口", total: 962, success: 941, client_error: 18, server_error: 3 },
        { class: "认证接口", total: 486, success: 451, client_error: 33, server_error: 2 },
        { class: "上传接口", total: 312, success: 298, client_error: 11, server_error: 3 },
    ],
};

/** 系统监控 · 数据统计（对应 GET /api/monitor/data） */
const MONITOR_DATA = {
    image_count: 128,
    image_size: 486539264,
    cache_count: 42,
    cache_size: 12582912,
    folder_count: 3,
    user_count: 1,
    session_count: 2,
};

/* --------------------------------------------------------------------------
   假数据服务
   -------------------------------------------------------------------------- */

/**
 * 按接口路径返回样本数据
 *
 * 路径只做前缀匹配，忽略查询串与具体 ID，
 * 原型阶段不校验参数合法性。
 */
/** 原型中的体积字符串解析，仅用于让保存后的样本数据可回显 */
function parseByteSize(value, fallback) {
    const match = String(value || "").trim().match(/^([\d.]+)\s*([KMGTP]?)(?:I?B)?$/i);
    if (!match) return fallback;
    const power = { "": 0, K: 1, M: 2, G: 3, T: 4, P: 5 }[match[2].toUpperCase()];
    return Math.round(Number(match[1]) * 1024 ** power);
}

function mockResponse(url, options) {
    const path = String(url).split("?")[0];

    if (path.startsWith("/api/system/stats")) return SYSTEM_STATS;
    if (path.startsWith("/api/stats")) return STATS;
    if (path.startsWith("/api/cache/stats")) return CACHE_STATS;
    if (path.startsWith("/api/folders/list")) return FOLDER_LIST;
    if (path.startsWith("/api/folders")) return FOLDERS;

    // 认证接口
    if (path.startsWith("/api/auth/captcha")) {
        return { captcha_id: "prototype-captcha-id", image: "" };
    }
    if (path.startsWith("/api/auth/account")) return ACCOUNT;

    // 监控接口
    if (path.startsWith("/api/monitor/system")) return MONITOR_SYSTEM;
    if (path.startsWith("/api/monitor/services")) return MONITOR_SERVICES;
    if (path.startsWith("/api/monitor/requests")) return MONITOR_REQUESTS;
    if (path.startsWith("/api/monitor/data")) return MONITOR_DATA;

    if (path.startsWith("/api/images/query")) {
        return { items: IMAGES, total: IMAGES.length, limit: 20, offset: 0 };
    }
    if (path.startsWith("/api/images/move")) return { moved: IMAGES.length };
    if (path.includes("/info")) {
        return {
            ...IMAGES[0],
            size: IMAGES[0].size,
            formats: ["jpeg", "png", "webp"],
        };
    }
    if (path.startsWith("/api/cache/cleanup/auto")) {
        return { cleaned_count: 12, freed_space: 5242880, duration_ms: 86 };
    }
    if (path.startsWith("/api/cache/decay")) return { decayed: 42 };
    if (path.startsWith("/api/cache/clear")) return { cleared: 42 };
    if (path.startsWith("/api/config/site")) {
        return { enable_docs: true, enable_admin: true };
    }
    if (path.startsWith("/api/config/runtime") && options?.method === "PATCH") {
        const body = JSON.parse(options.body || "{}");
        const cfg = SYSTEM_STATS.config;
        const origins = String(body.cors_allowed_origins || "")
            .split(/[,\n]/)
            .map((item) => item.trim())
            .filter(Boolean);

        cfg.server.cors_allowed_origins = origins.join("\n");
        cfg.server.enable_cors = origins.length > 0;
        if (body.max_file_size) {
            cfg.storage.max_file_size = parseByteSize(
                body.max_file_size,
                cfg.storage.max_file_size,
            );
        }
        if (body.max_cache_entries) {
            cfg.cache.max_cache_entries = Number(body.max_cache_entries);
        }
        if (body.max_cache_size) {
            cfg.cache.max_cache_size = parseByteSize(body.max_cache_size, cfg.cache.max_cache_size);
        }

        return {
            enable_cors: cfg.server.enable_cors,
            allowed_origins: origins,
            max_file_size: cfg.storage.max_file_size,
            max_file_size_hard_cap: cfg.storage.max_file_size_hard_cap,
            max_cache_entries: cfg.cache.max_cache_entries,
            max_cache_size: cfg.cache.max_cache_size,
            warnings: [],
        };
    }
    if (path.startsWith("/upload")) {
        return {
            hash: "f60718293a4b5c6d7e8f9001122334455",
            size: 245760,
            mime_type: "image/png",
            extension: "png",
            created_at: "2026-01-18T03:24:00Z",
            last_accessed: null,
            access_count: 0,
            original_name: "上传的图片.png",
        };
    }

    return null;
}

/**
 * 替换全局 fetch
 *
 * 原型不发起真实网络请求，统一返回样本数据；
 * 未覆盖的路径返回空对象，避免页面因 undefined 取属性而报错。
 */
window.fetch = function (url, options) {
    const data = mockResponse(url, options);
    const body = data === null ? {} : data;

    return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ success: true, data: body }),
        text: () => Promise.resolve(JSON.stringify({ success: true, data: body })),
    });
};

/* --------------------------------------------------------------------------
   假图片资源
   --------------------------------------------------------------------------
   实现里的缩略图指向后端 /images/<hash>，离线原型没有真实图片。
   这里接管 <img> 的 src 赋值，把这类地址换成内置占位图，
   页面渲染逻辑与实现保持一致，页面里不出现原型专用分支。
   -------------------------------------------------------------------------- */

/** 品牌色令牌：占位图按哈希轮流取一种，视觉上有区分度 */
const BRAND_TOKENS = ["--brand-cyan", "--brand-blue", "--brand-purple"];

/**
 * 读取 CSS 变量里的颜色
 *
 * 颜色只从 theme.css 的设计令牌取，不在代码里另写色值。
 */
function tokenColor(name) {
    return getComputedStyle(document.documentElement)
        .getPropertyValue(name)
        .trim();
}

/**
 * 生成占位图
 *
 * 图形是简化的风景示意（圆日、山形、方格三种）加哈希前缀，
 * 评审时能分辨不同样本，又不引入真实图片素材。
 */
function mockImage(hash) {
    const label = (hash || "000000").slice(0, 6);
    const variant = label.charCodeAt(0) % 3;
    const bg = tokenColor("--bg-raised") || "none";
    const fg = tokenColor("--text-muted") || "currentColor";
    const brand = tokenColor(BRAND_TOKENS[variant]) || "currentColor";

    const shapes = [
        // 圆日与山脊
        `<circle cx='232' cy='62' r='20' fill='${brand}' fill-opacity='0.5'/>
         <path d='M24 176l64-70 48 52 40-42 56 60z' fill='${brand}' fill-opacity='0.28'
               stroke='${brand}' stroke-width='3'/>`,
        // 方格阵列
        `<g fill='${brand}' fill-opacity='0.22' stroke='${brand}' stroke-width='3'>
             <rect x='40' y='52' width='64' height='64'/>
             <rect x='128' y='52' width='64' height='64'/>
             <rect x='216' y='52' width='64' height='64'/>
             <rect x='84' y='140' width='64' height='64'/>
             <rect x='172' y='140' width='64' height='64'/>
         </g>`,
        // 双峰山形
        `<path d='M20 190l70-96 46 58 34-40 90 78z' fill='${brand}' fill-opacity='0.28'
               stroke='${brand}' stroke-width='3'/>
         <circle cx='262' cy='58' r='16' fill='${brand}' fill-opacity='0.45'/>`,
    ];

    const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 320 240'>
<rect width='320' height='240' fill='${bg}'/>
${shapes[variant]}
<text x='160' y='214' text-anchor='middle' font-family='monospace' font-size='15'
      fill='${fg}'>${label}</text>
</svg>`;

    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

/**
 * 判断地址是否指向后端图片
 *
 * 只拦截 /images/ 开头且没有路径后缀的地址，
 * 带 @转换参数 的地址同样按原哈希取占位图。
 */
function mockImageUrl(value) {
    const raw = String(value);
    if (!raw.startsWith("/images/")) return raw;

    const hash = raw.slice("/images/".length).split("@")[0].split("/")[0];
    return mockImage(hash);
}

/* 接管 <img> 的 src 赋值：命中 /images/ 时替换为占位图 */
const imgSrcDescriptor = Object.getOwnPropertyDescriptor(
    HTMLImageElement.prototype,
    "src"
);

Object.defineProperty(HTMLImageElement.prototype, "src", {
    get() {
        return imgSrcDescriptor.get.call(this);
    },
    set(value) {
        imgSrcDescriptor.set.call(this, mockImageUrl(value));
    },
});

/* --------------------------------------------------------------------------
   离线提示
   -------------------------------------------------------------------------- */

/**
 * 标注当前处于原型模式
 *
 * 页面顶部横幅说明这是静态原型、数据为样本，
 * 避免评审时把样本内容误当作真实数据。
 */
function markPrototypeMode() {
    if (document.querySelector(".prototype-banner")) return;

    const banner = document.createElement("div");
    banner.className = "prototype-banner";

    const label = document.createElement("strong");
    label.textContent = "原型预览";

    const text = document.createElement("span");
    text.textContent =
        "本页为静态原型，双击即可离线打开，页面内数据均为样本，不代表真实运行结果。";

    banner.append(label, text);

    const style = document.createElement("style");
    style.textContent = `
        .prototype-banner {
            display: flex;
            align-items: center;
            gap: 10px;
            padding: 8px 20px;
            background: var(--bg-overlay);
            border-bottom: 1px solid var(--color-warning);
            color: var(--text-primary);
            font-size: 13px;
            line-height: 1.5;
        }
        .prototype-banner strong {
            flex: none;
            padding: 1px 8px;
            border-radius: 4px;
            background: var(--color-warning);
            color: var(--text-inverse);
            font-weight: 600;
        }
    `;

    document.head.appendChild(style);
    document.body.insertBefore(banner, document.body.firstChild);
}

document.addEventListener("DOMContentLoaded", markPrototypeMode);
