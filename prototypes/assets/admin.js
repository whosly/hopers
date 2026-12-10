/* ==========================================================================
   HOPERS 控制台 —— 公共脚本
   统一封装 API 调用、格式化、通知与后台通用交互。
   ========================================================================== */

/* --------------------------------------------------------------------------
   公开页面
   -------------------------------------------------------------------------- */

/**
 * 不需要登录的后台页面
 *
 * 这些页面的表单由各自的内联脚本处理，不依赖会话态初始化。
 * 会话失效时也不能从这些页面跳登录：找回页会请求需要登录的统计接口，
 * 未登录拿到 401 后被弹回登录页，用户就进不了找回流程。
 */
const PUBLIC_ADMIN_PAGES = [
    "/admin/login",
    "/admin/forgot-password",
    "/admin/reset-password",
];

function isPublicAdminPage() {
    return PUBLIC_ADMIN_PAGES.includes(location.pathname);
}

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
            // 会话失效：跳登录页，避免在失效状态下继续操作
            if (res.status === 401) {
                redirectToLogin();
            }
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
   登录态处理
   -------------------------------------------------------------------------- */

/**
 * 跳登录页
 *
 * 公开页面不跳：这些页面在未登录状态下也会拿到 401，
 * 跳回登录页会让找回密码流程无法进行。
 */
function redirectToLogin() {
    if (isPublicAdminPage()) return;
    location.href = "/admin/login";
}

/* --------------------------------------------------------------------------
   权限点与菜单显隐
   -------------------------------------------------------------------------- */

/** 当前账号持有的权限点 */
let grantedPermissions = [];

/** 当前账号持有的模块 */
let grantedModules = [];

/**
 * 是否拥有某个权限点
 *
 * 前端显隐只是展示层，真正的拦截在服务端守卫：
 * 这里隐藏了按钮，服务端也会拒绝越权的请求。
 */
function can(point) {
    return grantedPermissions.includes(point);
}

/**
 * 是否拥有某个模块的任意权限点
 *
 * 菜单按模块绑定：拥有该模块任意一个权限点即显示该菜单。
 */
function canModule(module) {
    return grantedModules.includes(module);
}

/**
 * 按权限点过滤导航项
 *
 * 导航项用 `data-perm` 标注权限点（格式 `模块:动作`），
 * 没有标注的始终显示。
 */
function applyPermissionToNav() {
    document.querySelectorAll(".nav-item[data-perm]").forEach((el) => {
        const point = el.dataset.perm;
        if (!can(point)) el.remove();
    });
}

/**
 * 按权限点过滤操作按钮
 *
 * 写操作按钮用 `data-perm` 标注权限点。
 */
function applyPermissionToButtons() {
    document.querySelectorAll("[data-perm-action]").forEach((el) => {
        const point = el.dataset.permAction;
        if (!can(point)) el.remove();
    });
}

/**
 * 退出登录
 *
 * 先调后端注销会话，再跳登录页：
 * 只跳页面不注销的话，服务端的会话仍然有效。
 */
async function initLogout() {
    const el = document.getElementById("nav-logout");
    if (!el) return;

    el.addEventListener("click", async (event) => {
        event.preventDefault();
        try {
            await API.post("/api/auth/logout");
        } catch {
            /* 会话可能已失效，忽略 */
        }
        location.href = "/admin/login";
    });
}

/**
 * 顶栏账号菜单
 *
 * 点击触发按钮展开菜单，点击菜单外部或按 Esc 收起。
 * 菜单项在顶栏右侧，账号信息与退出登录不再占用侧边栏位置。
 */
function initUserMenu() {
    const menu = document.getElementById("user-menu");
    const trigger = document.getElementById("user-menu-trigger");
    const panel = document.getElementById("user-menu-panel");
    if (!menu || !trigger || !panel) return;

    const setOpen = (open) => {
        panel.classList.toggle("open", open);
        trigger.setAttribute("aria-expanded", open ? "true" : "false");
    };

    trigger.addEventListener("click", (event) => {
        event.stopPropagation();
        setOpen(!panel.classList.contains("open"));
    });

    // 点击菜单外部收起
    document.addEventListener("click", (event) => {
        if (!menu.contains(event.target)) setOpen(false);
    });

    document.addEventListener("keydown", (event) => {
        if (event.key === "Escape") setOpen(false);
    });
}

/**
 * 角色的展示名
 *
 * 后端返回的是角色标识（admin），界面显示中文名更易读。
 */
const ROLE_LABELS = {
    admin: "管理员",
};

/**
 * 用账号信息填充顶栏菜单
 *
 * 拉不到账号信息时保留占位文案：
 * 菜单本身是入口，隐藏会让用户以为功能不存在。
 */
async function initUserMenuProfile() {
    const nameEl = document.getElementById("user-menu-name");
    const headName = document.getElementById("user-menu-head-name");
    const roleEl = document.getElementById("user-menu-role");
    const avatarEl = document.getElementById("user-menu-avatar");
    if (!nameEl && !headName) return;

    try {
        const data = await API.get("/api/auth/account");
        const username = data.username || "账号";
        const role = data.role || "";

        if (nameEl) nameEl.textContent = username;
        if (headName) headName.textContent = username;
        if (roleEl) roleEl.textContent = ROLE_LABELS[role] || role;
        // 头像用用户名首字母，中文取首字
        if (avatarEl) avatarEl.textContent = username.slice(0, 1).toUpperCase();
    } catch {
        /* 拉不到就保留占位文案 */
    }
}

/**
 * 加载账号信息并按权限点调整界面
 *
 * 拉不到账号信息时不隐藏任何东西：
 * 隐藏逻辑只是展示层，误隐藏会让用户以为功能不存在。
 */
async function initPermissions() {
    try {
        const data = await API.get("/api/auth/account");
        grantedPermissions = data.permissions || [];
        grantedModules = data.modules || [];
    } catch {
        return;
    }

    applyPermissionToNav();
    applyPermissionToButtons();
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

/**
 * 密码框明文切换
 *
 * 统一绑定到所有带 data-password-toggle 的按钮：
 * 登录、改密、重置密码页共用同一套结构，新增密码框时照着写即可生效。
 */
function initPasswordToggles() {
    document.querySelectorAll("[data-password-toggle]").forEach((button) => {
        button.addEventListener("click", () => {
            const input = button.parentElement.querySelector("input");
            if (!input) return;

            const visible = input.type === "password";
            input.type = visible ? "text" : "password";
            button.setAttribute("aria-pressed", String(visible));
            // 无障碍标签与图标同步：读屏软件也要知道当前是显示还是隐藏
            const label = visible ? "隐藏密码" : "显示密码";
            button.setAttribute("aria-label", label);
            button.title = label;
        });
    });
}

document.addEventListener("DOMContentLoaded", () => {
    // 密码框切换属于纯前端交互，公开页面也要执行
    initPasswordToggles();

    // 公开页面的表单由内联脚本处理，跳过依赖会话的初始化：
    // 否则未登录状态下会请求统计与账号接口，产生无意义的 401
    if (isPublicAdminPage()) return;

    markActiveNav();
    initHealth();
    initSidebar();
    initNavCollapse();
    initSiteEntries();
    refreshNavCounts();
    initUserMenu();
    initUserMenuProfile();
    initPermissions();
    initLogout();
});
