#!/usr/bin/env python3
"""把 web/ 下的实现页面转换为 prototypes/ 下的离线原型页面。

转换点：
  1. 资源引用 /assets/x.css → 相对路径 ../assets/x.css，并去掉版本查询参数
  2. 服务端占位符 {{ASSET_VERSION}} → 去掉
  3. 站点开关占位符 {{SITE_DOCS}} / {{SITE_ADMIN}} → 常量 1
  4. 版本占位符 {{APP_VERSION}} → Cargo.toml 的 package.version
  5. 引入 mock.js，让接口调用返回静态样本数据
  6. 页面内跳转到其他页面的绝对路径 → 相对路径
  7. 样式表原样复制到原型目录

用法：python3 scripts/prototype_gen.py
"""

import re
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
WEB = ROOT / "web"
PROTO = ROOT / "prototypes"


def app_version() -> str:
    """读 Cargo.toml 的 package.version。

    版本号的单一来源是 Cargo.toml，页面占位符替换成同一个值，
    原型显示的版本不会与实现页脱节。
    """
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^\[package\]$(.*?)^\[', text, re.S | re.M)
    if match:
        version = re.search(r'^version\s*=\s*"([^"]+)"', match.group(1), re.M)
        if version:
            return version.group(1)
    raise SystemExit("未能从 Cargo.toml 的 [package] 段解析出版本号")


# 各页面在原型目录中的相对前缀（从页面所在目录到 assets/）
PAGES = {
    "index.html": "index.html",
    "docs/index.html": "docs/index.html",
    "admin/index.html": "admin/index.html",
    "admin/images.html": "admin/images.html",
    "admin/cache.html": "admin/cache.html",
    "admin/settings.html": "admin/settings.html",
    "admin/monitor.html": "admin/monitor.html",
    "admin/account.html": "admin/account.html",
    "admin/login.html": "admin/login.html",
    "admin/forgot-password.html": "admin/forgot-password.html",
    "admin/reset-password.html": "admin/reset-password.html",
}

# 页面跳转目标：服务端的绝对路径 → 原型里的相对路径
#
# 键是服务端路径，值是原型页面在原型目录中的位置。
# 不在表里的目标保持原样（原型页面与实现同构时无需转换）。
PAGE_LINKS = {
    "/": "index.html",
    "/docs": "docs/index.html",
    "/admin": "admin/index.html",
    "/admin/images": "admin/images.html",
    "/admin/cache": "admin/cache.html",
    "/admin/settings": "admin/settings.html",
    "/admin/monitor": "admin/monitor.html",
    "/admin/account": "admin/account.html",
    "/admin/login": "admin/login.html",
    "/admin/forgot-password": "admin/forgot-password.html",
    "/admin/reset-password": "admin/reset-password.html",
}


def depth(rel_path: str) -> str:
    """页面所在目录到原型根的相对前缀。"""
    depth_count = rel_path.count("/")
    return "../" * depth_count if depth_count else "./"


# 版本号在生成全部页面时共用同一个值
VERSION = app_version()


def convert(rel_path: str) -> None:
    src = WEB / rel_path
    dst = PROTO / rel_path
    text = src.read_text(encoding="utf-8")

    prefix = depth(rel_path)

    # 资源引用：绝对路径改相对路径，并去掉服务端版本占位符
    text = re.sub(
        r'href="/assets/([^"?]+)\?v=\{\{ASSET_VERSION\}\}"',
        lambda m: f'href="{prefix}assets/{m.group(1)}"',
        text,
    )
    text = re.sub(
        r'src="/assets/([^"?]+)\?v=\{\{ASSET_VERSION\}\}"',
        lambda m: f'src="{prefix}assets/{m.group(1)}"',
        text,
    )

    # 站点开关占位符：原型中固定为开启
    text = text.replace("{{SITE_DOCS}}", "1").replace("{{SITE_ADMIN}}", "1")
    text = text.replace("{{ASSET_VERSION}}", "")
    # 版本占位符：填入 Cargo.toml 的版本号，与实现页显示一致
    text = text.replace("{{APP_VERSION}}", VERSION)

    # 页面间跳转：绝对路径改相对路径
    # 目标页在原型目录中的位置决定引用写法：
    #   同目录 → 文件名（如 images.html）
    #   跨目录 → 相对前缀 + 路径（如 ../docs/index.html）
    def rel_link(target: str) -> str:
        target_path = PAGE_LINKS.get(target)
        if target_path is None:
            # 未登记的目标保持原样
            return target

        current_dir = rel_path.rsplit("/", 1)[0] if "/" in rel_path else ""
        target_dir = target_path.rsplit("/", 1)[0] if "/" in target_path else ""
        if current_dir == target_dir:
            # 同目录，只留文件名
            return target_path.rsplit("/", 1)[-1]
        if current_dir:
            return f"../{target_path}"
        return f"./{target_path}"

    # CSS 选择器里的绝对路径同样要覆盖相对路径写法，
    # 否则「关闭文档入口」这类按选择器隐藏链接的交互在原型中失效。
    # 必须先改选择器：href 的替换会改变选择器里的原始文本。
    text = text.replace(
        """document.querySelectorAll('a[href="/docs"]')""",
        """document.querySelectorAll('a[href="/docs"], a[href$="docs/index.html"]')""",
    )
    text = text.replace(
        """document.querySelectorAll('a[href="/admin"], a[href^="/admin/"]')""",
        """document.querySelectorAll('a[href="/admin"], a[href^="/admin/"], a[href$="admin/index.html"], a[href^="../admin/"]')""",
    )

    for target in PAGE_LINKS:
        text = text.replace(f'href="{target}"', f'href="{rel_link(target)}"')

    # 全局搜索的回车跳转同样是页面跳转，原型里要指向对应原型页
    text = text.replace(
        "location.href = `/admin/images?q=",
        "location.href = `images.html?q=",
    )

    # 首页与文档页没有 admin.js，需要单独引入 mock.js
    if "assets/admin.js" not in text:
        text = text.replace(
            "</body>",
            f'<script src="{prefix}assets/mock.js"></script>\n</body>',
            1,
        )
    else:
        # 后台页面：mock.js 必须在 admin.js 之前加载
        text = text.replace(
            f'<script src="{prefix}assets/admin.js"></script>',
            f'<script src="{prefix}assets/mock.js"></script>\n'
            f'<script src="{prefix}assets/admin.js"></script>',
            1,
        )

    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text(text, encoding="utf-8")
    print(f"生成 {dst.relative_to(ROOT)}")


def convert_admin_js() -> None:
    """生成原型版 admin.js。

    与实现版的差异只有一处：选择器要同时匹配绝对路径与相对路径，
    否则按 href 隐藏链接的交互在原型中失效。
    """
    src = WEB / "assets/admin.js"
    dst = PROTO / "assets/admin.js"
    text = src.read_text(encoding="utf-8")

    text = text.replace(
        """document.querySelectorAll('a[href="/docs"]')""",
        """document.querySelectorAll('a[href="/docs"], a[href$="docs/index.html"]')""",
    )

    dst.write_text(text, encoding="utf-8")
    print(f"生成 {dst.relative_to(ROOT)}")


def copy_stylesheets() -> None:
    """复制样式表到原型目录。

    样式表内没有服务端占位符，原样复制即可；
    原型与实现共用同一套设计令牌，样式改动不需要分头维护。
    """
    for src in sorted((WEB / "assets").glob("*.css")):
        dst = PROTO / "assets" / src.name
        dst.write_text(src.read_text(encoding="utf-8"), encoding="utf-8")
        print(f"生成 {dst.relative_to(ROOT)}")


for page in PAGES:
    convert(page)

convert_admin_js()
copy_stylesheets()