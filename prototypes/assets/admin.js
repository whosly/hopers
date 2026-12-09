/* ==========================================================================
   HOPERS 控制台 —— 公共脚本
   统一封装 API 调用、格式化、通知与后台通用交互。
   ========================================================================== */

/* --------------------------------------------------------------------------
   API 封装
   -------------------------------------------------------------------------- */

const API = {
    /** 统一的响应解包：成功返回 data，失败抛出带 message 的错误 */
    async call(url, options = {}) {
        const res = await fetch(url, {
            headers: options.body ? { "Content-Type": "application/json" } : {},
            ...options,
        });

        let payload;
        try {
            payload = await res.json();
        } catch {
            throw new Error(`响应解析失败 (HTTP ${res.status})`);
        }

        if (!res.ok || payload.success === false) {
            throw new Error(payload.message || `请求失败 (HTTP ${res.status})`);
        }
        return payload.data ?? payload;
    },

    get(url) {
        return API.call(url);
    },

    post(url, body) {
        return API.call(url, {
            method: "POST",
            body: body ? JSON.stringify(body) : undefined,
        });
    },

    del(url, body) {
        return API.call(url, {
            method: "DELETE",
            body: body ? JSON.stringify(body) : undefined,
        });
    },

    /** 上传单张图片 */
    async upload(file) {
        const form = new FormData();
        form.append("file", file);
        const res = await fetch("/upload", { method: "POST", body: form });
        const payload = await res.json();
        if (!res.ok || payload.success === false) {
            throw new Error(payload.message || "上传失败");
        }
        return payload.data ?? payload;
    },
};

/* --------------------------------------------------------------------------
   格式化工具
   -------------------------------------------------------------------------- */

const fmt = {
    /** 字节数转可读体积 */
    bytes(n) {
        if (n === null || n === undefined || Number.isNaN(n)) return "—";
        if (n === 0) return "0 B";
        const units = ["B", "KB", "MB", "GB", "TB"];
        const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), units.length - 1);
        const v = n / Math.pow(1024, i);
        return `${v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
    },

    /** 数字千分位 */
    num(n) {
        if (n === null || n === undefined || Number.isNaN(n)) return "—";
        return Number(n).toLocaleString("zh-CN");
    },

    /** 百分比 */
    pct(v, digits = 1) {
        if (v === null || v === undefined || Number.isNaN(v)) return "—";
        return `${(Number(v) * 100).toFixed(digits)}%`;
    },

    /** 时间戳 → 本地时间字符串 */
    time(v) {
        if (!v) return "—";
        const d = new Date(v);
        if (Number.isNaN(d.getTime())) return "—";
        return d.toLocaleString("zh-CN", { hour12: false });
    },

    /** 相对时间 */
    ago(v) {
        if (!v) return "—";
        const d = new Date(v).getTime();
        if (Number.isNaN(d)) return "—";
        const diff = Math.floor((Date.now() - d) / 1000);
        if (diff < 60) return "刚刚";
        if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
        if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
        if (diff < 2592000) return `${Math.floor(diff / 86400)} 天前`;
        return fmt.time(v);
    },

    /** MIME → 展示用短标签 */
    mime(m) {
        if (!m) return "—";
        const map = {
            "image/jpeg": "JPEG",
            "image/jpg": "JPEG",
            "image/png": "PNG",
            "image/gif": "GIF",
            "image/webp": "WEBP",
            "image/avif": "AVIF",
            "image/x-icon": "ICO",
            "image/vnd.microsoft.icon": "ICO",
            "image/bmp": "BMP",
            "image/tiff": "TIFF",
        };
        return map[m] || m.split("/").pop().toUpperCase();
    },

    /** 短哈希 */
    hash(h, len = 12) {
        if (!h) return "—";
        return h.length > len ? `${h.slice(0, len)}…` : h;
    },
};

/* --------------------------------------------------------------------------
   轻量通知
   -------------------------------------------------------------------------- */

function toast(message, type = "info") {
    let host = document.querySelector(".toast-host");
    if (!host) {
        host = document.createElement("div");
        host.className = "toast-host";
        document.body.appendChild(host);
    }
    const el = document.createElement("div");
    el.className = `toast ${type}`;
    el.innerHTML = `<span>${type === "success" ? "✓" : type === "error" ? "✕" : "ℹ"}</span><span></span>`;
    el.lastElementChild.textContent = message;
    host.appendChild(el);
    setTimeout(() => {
        el.style.opacity = "0";
        el.style.transform = "translateY(8px)";
        setTimeout(() => el.remove(), 240);
    }, 2800);
}

/* --------------------------------------------------------------------------
   复制到剪贴板
   -------------------------------------------------------------------------- */

async function copyText(text, label = "已复制到剪贴板") {
    try {
        await navigator.clipboard.writeText(text);
        toast(label, "success");
    } catch {
        // 非安全上下文下的降级方案
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        try {
            document.execCommand("copy");
            toast(label, "success");
        } catch {
            toast("复制失败，请手动选择", "error");
        }
        ta.remove();
    }
}

/* --------------------------------------------------------------------------
   后台通用初始化
   -------------------------------------------------------------------------- */

function setHealthPill(ok, text) {
    const pill = document.querySelector(".health-pill");
    if (!pill) return;
    pill.classList.remove("ok", "bad");
    pill.classList.add(ok ? "ok" : "bad");
    const label = pill.querySelector("span:last-child");
    if (label) label.textContent = text;
}

/** 轮询健康状态 */
async function initHealth() {
    const refresh = async () => {
        try {
            const data = await API.get("/api/system/stats");
            const ok = data?.health?.overall === "healthy";
            setHealthPill(ok, ok ? "服务正常" : "服务异常");
        } catch {
            setHealthPill(false, "无法连接");
        }
    };
    await refresh();
    setInterval(refresh, 15000);
}

/** 当前激活导航项 */
function markActiveNav() {
    const path = location.pathname.replace(/\/$/, "") || "/admin";
    document.querySelectorAll(".nav-item").forEach((a) => {
        const href = a.getAttribute("href");
        if (!href) return;
        const target = href.replace(/\/$/, "") || "/admin";
        if (target === path) a.classList.add("active");
    });
}

/** 侧边栏折叠（窄屏） */
function initSidebar() {
    const toggle = document.querySelector(".sidebar-toggle");
    if (!toggle) return;
    toggle.addEventListener("click", () => {
        document.body.classList.toggle("sidebar-open");
    });
}

/**
 * 导航栏折叠切换
 *
 * 折叠后侧边栏收成图标条，悬停时浮出文字标签，
 * 把横向空间让给内容区。
 *
 * 图片管理页（双栏布局）默认就是窄图标栏，
 * 它把横向空间让给文件夹树，因此该页的折叠状态只在页内生效；
 * 其余页面的折叠状态记在 localStorage，跨页保持一致。
 */
function initNavCollapse() {
    const shell = document.querySelector(".admin-shell");
    const toggle = document.getElementById("nav-toggle");
    if (!shell) return;

    const isImagesPage = !!document.querySelector(".fm-layout");
    const KEY = "hopers.nav.collapsed";

    // 恢复上次状态（图片管理页除外，它默认就是折叠态）
    if (!isImagesPage) {
        try {
            const saved = localStorage.getItem(KEY);
            if (saved === "1") shell.classList.add("nav-collapsed");
            else if (saved === "0") shell.classList.remove("nav-collapsed");
        } catch {
            /* 隐私模式下 localStorage 可能不可用 */
        }
    }

    if (!toggle) return;
    toggle.addEventListener("click", () => {
        shell.classList.toggle("nav-collapsed");
        if (isImagesPage) return;
        try {
            localStorage.setItem(
                KEY,
                shell.classList.contains("nav-collapsed") ? "1" : "0"
            );
        } catch {
            /* 忽略写入失败 */
        }
    });
}

/**
 * 按服务端下发的站点开关隐藏入口
 *
 * 文档页关闭后，侧边栏里的「API 文档」入口一并隐藏，
 * 避免点到打不开的页面。
 */
function initSiteEntries() {
    if (document.body.dataset.siteDocs === "0") {
        document.querySelectorAll('a[href="/docs"], a[href$="docs/index.html"]').forEach((el) => el.remove());
    }
}

/**
 * 刷新侧边栏计数徽标
 *
 * 图片数与缓存条目数在所有后台页面共享，这里统一拉取一次，
 * 各页面自身的 load() 不再重复处理。
 */
async function refreshNavCounts() {
    const imgEl = document.getElementById("nav-img-count");
    const cacheEl = document.getElementById("nav-cache-count");

    if (imgEl) {
        API.get("/api/stats")
            .then((s) => {
                imgEl.textContent = fmt.num(s.total_count);
            })
            .catch(() => {
                imgEl.textContent = "—";
            });
    }

    if (cacheEl) {
        API.get("/api/cache/stats")
            .then((c) => {
                cacheEl.textContent = fmt.num(c.total_count);
            })
            .catch(() => {
                cacheEl.textContent = "—";
            });
    }
}

document.addEventListener("DOMContentLoaded", () => {
    markActiveNav();
    initHealth();
    initSidebar();
    initNavCollapse();
    initSiteEntries();
    refreshNavCounts();
});
