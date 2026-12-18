//! Safe Windows application, folder, and URL launcher for `computer.open`.

use std::{
    env,
    path::{Path, PathBuf},
};

use anyhow::{Result, bail, ensure};

/// Dangerous URI schemes that must never be passed to `ShellExecuteW`.
const BLOCKED_SCHEMES: &[&str] = &[
    "file:",
    "javascript:",
    "vbscript:",
    "jscript:",
    "data:",
    "ms-msdt:",
    "search-ms:",
    "shell:",
    "ms-officecmd:",
];

/// High-risk script and installer extensions blocked from direct execution.
const BLOCKED_EXTENSIONS: &[&str] = &[
    "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "scr",
    "msi", "msp", "pif", "com", "reg", "inf",
];

/// Resolve common Chinese and English Windows app and user-folder aliases into
/// concrete executables, `ms-settings:` URIs, or `%USERPROFILE%\...` paths.
pub fn resolve_alias(target: &str) -> String {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "记事本" | "notepad" => "notepad.exe".to_owned(),
        "计算器" | "calc" | "calculator" => "calc.exe".to_owned(),
        "画图" | "mspaint" | "paint" => "mspaint.exe".to_owned(),
        "资源管理器" | "文件管理器" | "explorer" | "file explorer" => "explorer.exe".to_owned(),
        "设置" | "系统设置" | "settings" | "windows settings" => "ms-settings:".to_owned(),
        "任务管理器" | "taskmgr" | "task manager" => "taskmgr.exe".to_owned(),
        "终端" | "terminal" | "wt" | "windows terminal" => "wt.exe".to_owned(),
        "edge" | "微软浏览器" | "msedge" | "microsoft edge" => "msedge.exe".to_owned(),
        "chrome" | "谷歌浏览器" | "google chrome" => "chrome.exe".to_owned(),
        "vscode" | "vs code" | "code" => "code".to_owned(),
        "桌面" | "desktop" => user_folder("Desktop"),
        "文档" | "我的文档" | "documents" => user_folder("Documents"),
        "下载" | "downloads" => user_folder("Downloads"),
        "图片" | "pictures" => user_folder("Pictures"),
        _ => discover_installed_app(trimmed).unwrap_or_else(|| trimmed.to_owned()),
    }
}

/// Returns `true` when `target` matches a built-in Windows alias or a discoverable local
/// Start Menu / Desktop shortcut (`.lnk`), allowing zero-model 1ms launch for apps like QQ/WeChat.
pub fn can_resolve_app(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() || validate_target(trimmed).is_err() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let is_builtin = matches!(
        lower.as_str(),
        "记事本"
            | "notepad"
            | "计算器"
            | "calc"
            | "calculator"
            | "画图"
            | "mspaint"
            | "paint"
            | "资源管理器"
            | "文件管理器"
            | "explorer"
            | "file explorer"
            | "设置"
            | "系统设置"
            | "settings"
            | "windows settings"
            | "任务管理器"
            | "taskmgr"
            | "task manager"
            | "终端"
            | "terminal"
            | "wt"
            | "windows terminal"
            | "edge"
            | "微软浏览器"
            | "msedge"
            | "microsoft edge"
            | "chrome"
            | "谷歌浏览器"
            | "google chrome"
            | "vscode"
            | "vs code"
            | "code"
            | "桌面"
            | "desktop"
            | "文档"
            | "我的文档"
            | "documents"
            | "下载"
            | "downloads"
            | "图片"
            | "pictures"
    );
    is_builtin || discover_installed_app(trimmed).is_some()
}

/// Search standard Windows Start Menu and Desktop folders for a matching `.lnk` shortcut.
pub fn discover_installed_app(query: &str) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.contains(['\\', '/', ':']) {
        return None;
    }
    let dirs = shortcut_search_dirs();
    search_shortcuts_in(&dirs, trimmed).map(|p| p.to_string_lossy().into_owned())
}

fn shortcut_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(pd) = env::var_os("ProgramData") {
        dirs.push(
            PathBuf::from(pd)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(ad) = env::var_os("APPDATA") {
        dirs.push(
            PathBuf::from(ad)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(up) = env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(up).join("Desktop"));
    }
    if let Some(pub_dir) = env::var_os("PUBLIC") {
        dirs.push(PathBuf::from(pub_dir).join("Desktop"));
    }
    dirs
}

fn app_query_variants(query: &str) -> Vec<String> {
    let q = query.trim().to_ascii_lowercase();
    let mut variants = vec![q.clone()];
    let extras: &[&str] = match q.as_str() {
        "qq" | "腾讯qq" | "qqnt" => &["qq", "腾讯qq", "qqnt"],
        "微信" | "wechat" | "weixin" => &["微信", "wechat", "weixin"],
        "企业微信" | "wecom" | "wxwork" => &["企业微信", "wecom", "wxwork"],
        "钉钉" | "dingtalk" => &["钉钉", "dingtalk"],
        "飞书" | "feishu" | "lark" => &["飞书", "feishu", "lark"],
        "wps" | "wps office" => &["wps office", "wps"],
        "网易云" | "网易云音乐" | "cloudmusic" => &["网易云音乐", "网易云", "cloudmusic"],
        "剪映" | "剪映专业版" | "jianying" => &["剪映专业版", "剪映", "jianyingpro"],
        "steam" => &["steam"],
        "金铲铲" | "金铲铲之战" => &["金铲铲之战", "金铲铲"],
        "英雄联盟" | "lol" => &["英雄联盟", "wegame", "lol"],
        "wegame" => &["wegame"],
        "chrome" | "谷歌浏览器" => &["google chrome", "chrome"],
        "edge" | "微软浏览器" => &["microsoft edge", "edge"],
        _ => &[],
    };
    for &e in extras {
        if !variants.iter().any(|v| v == e) {
            variants.push(e.to_owned());
        }
    }
    variants
}

fn is_uninstaller_name(lower_stem: &str) -> bool {
    lower_stem.contains("卸载")
        || lower_stem.contains("uninstall")
        || lower_stem.contains("uninst")
        || lower_stem.contains("修复")
        || lower_stem.contains("repair")
}

/// Pure shortcut discovery over caller-supplied directories (unit-testable on any OS).
pub fn search_shortcuts_in(dirs: &[PathBuf], query: &str) -> Option<PathBuf> {
    let variants = app_query_variants(query);
    let mut best: Option<(u8, usize, PathBuf)> = None;

    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        collect_shortcut_matches(dir, 0, &variants, &mut best);
    }

    best.map(|(_, _, path)| path)
}

fn collect_shortcut_matches(
    dir: &Path,
    depth: usize,
    variants: &[String],
    best: &mut Option<(u8, usize, PathBuf)>,
) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            collect_shortcut_matches(&path, depth + 1, variants, best);
            continue;
        }
        let is_lnk = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
        if !is_lnk {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower_stem = stem.trim().to_ascii_lowercase();
        if lower_stem.is_empty() || is_uninstaller_name(&lower_stem) {
            continue;
        }
        let mut rank: Option<u8> = None;
        for v in variants {
            if lower_stem == *v {
                rank = Some(0);
                break;
            }
            if lower_stem.starts_with(v) {
                rank = Some(rank.map_or(1, |r| r.min(1)));
            } else if v.chars().count() >= 2 && lower_stem.contains(v) {
                rank = Some(rank.map_or(2, |r| r.min(2)));
            }
        }
        if let Some(r) = rank {
            let stem_len = lower_stem.chars().count();
            let better = match best {
                None => true,
                Some((br, blen, _)) => (r, stem_len) < (*br, *blen),
            };
            if better {
                *best = Some((r, stem_len, path));
            }
        }
    }
}

fn user_folder(sub: &str) -> String {
    let base = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(sub).to_string_lossy().into_owned()
}

/// Validate a `computer.open` target before launching it.
///
/// Rejects empty values, control characters, dangerous URI schemes (`file://`,
/// `javascript:`, `ms-msdt:`, `search-ms:`, etc.), and direct execution of
/// high-risk script/installer extensions (`.bat`, `.cmd`, `.ps1`, `.vbs`,
/// `.js`, `.jse`, `.wsf`, `.hta`, `.scr`, `.msi`, etc.).
pub fn validate_target(target: &str) -> Result<()> {
    let trimmed = target.trim();
    ensure!(!trimmed.is_empty(), "Empty open target");
    ensure!(trimmed.len() <= 2048, "Open target is too long");
    ensure!(
        !target.chars().any(char::is_control),
        "Open target contains control characters"
    );

    let unquoted = trimmed
        .trim_matches(|c| c == '"' || c == '\'')
        .trim();
    ensure!(!unquoted.is_empty(), "Empty open target");
    ensure!(
        !unquoted.starts_with(r"\\") && !unquoted.starts_with("//"),
        "Blocked UNC/network share path in open target"
    );

    let lower = unquoted.to_ascii_lowercase();
    for scheme in BLOCKED_SCHEMES {
        ensure!(
            !lower.starts_with(scheme),
            "Blocked dangerous protocol in open target: {scheme}"
        );
    }

    // Allow normal web URLs (`http://` / `https://`) without rejecting URL paths ending in `.js`.
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(());
    }

    // Extract both the full string, the quoted leading executable path (handles spaces such as
    // `"C:\Program Files\evil.bat" arg`), and the first whitespace token so no quoting/argument
    // combination can bypass extension filtering.
    let quoted_first = extract_leading_token(trimmed);
    let ws_first = unquoted.split_whitespace().next().unwrap_or(unquoted);
    for candidate in [trimmed, unquoted, quoted_first, ws_first] {
        let stripped = candidate
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
        if let Some(ext) = extract_extension(stripped)
            && BLOCKED_EXTENSIONS.contains(&ext.as_str())
        {
            bail!("Blocked high-risk executable/script extension: .{ext}");
        }
    }

    Ok(())
}

fn extract_leading_token(input: &str) -> &str {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        return &rest[..end];
    }
    if let Some(rest) = trimmed.strip_prefix('\'')
        && let Some(end) = rest.find('\'')
    {
        return &rest[..end];
    }
    trimmed.split_whitespace().next().unwrap_or(trimmed)
}

fn extract_extension(path: &str) -> Option<String> {
    let file_name = path.rsplit(['\\', '/']).next()?;
    // Strip NTFS Alternate Data Streams (`evil.bat:$DATA` / `evil.ps1:hidden`) before extension lookup.
    let without_ads = file_name.split(':').next().unwrap_or(file_name);
    let clean_name = without_ads.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    let (_, ext) = clean_name.rsplit_once('.')?;
    let clean = ext.trim_end_matches('.');
    (!clean.is_empty()).then(|| clean.to_ascii_lowercase())
}

/// Resolve aliases, validate safety, and open the target via Win32 `ShellExecuteW`.
///
/// Returns the resolved target string on success.
pub fn open_target(target: &str) -> Result<String> {
    validate_target(target)?;
    let resolved = resolve_alias(target);
    validate_target(&resolved)?;

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::{
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
            core::{PCWSTR, w},
        };

        let wide: Vec<u16> = std::ffi::OsStr::new(&resolved)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: `wide` is NUL-terminated and outlives the ShellExecuteW call.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        let code = result.0 as isize;
        ensure!(
            code > 32,
            "Windows ShellExecuteW failed to open '{resolved}' (code {code})"
        );
        Ok(resolved)
    }

    #[cfg(not(windows))]
    {
        let _ = resolved;
        bail!("computer.open is only supported on Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_chinese_and_english_app_and_folder_aliases() {
        assert_eq!(resolve_alias("记事本"), "notepad.exe");
        assert_eq!(resolve_alias("  Notepad  "), "notepad.exe");
        assert_eq!(resolve_alias("计算器"), "calc.exe");
        assert_eq!(resolve_alias("calculator"), "calc.exe");
        assert_eq!(resolve_alias("画图"), "mspaint.exe");
        assert_eq!(resolve_alias("paint"), "mspaint.exe");
        assert_eq!(resolve_alias("资源管理器"), "explorer.exe");
        assert_eq!(resolve_alias("文件管理器"), "explorer.exe");
        assert_eq!(resolve_alias("设置"), "ms-settings:");
        assert_eq!(resolve_alias("系统设置"), "ms-settings:");
        assert_eq!(resolve_alias("settings"), "ms-settings:");
        assert_eq!(resolve_alias("任务管理器"), "taskmgr.exe");
        assert_eq!(resolve_alias("终端"), "wt.exe");
        assert_eq!(resolve_alias("微软浏览器"), "msedge.exe");
        assert_eq!(resolve_alias("chrome"), "chrome.exe");
        assert_eq!(resolve_alias("vscode"), "code");

        assert!(resolve_alias("桌面").ends_with("Desktop"));
        assert!(resolve_alias("documents").ends_with("Documents"));
        assert!(resolve_alias("下载").ends_with("Downloads"));
        assert!(resolve_alias("图片").ends_with("Pictures"));

        assert_eq!(
            resolve_alias("https://example.com"),
            "https://example.com"
        );
    }

    #[test]
    fn validates_safe_targets_and_blocks_dangerous_protocols_and_scripts() {
        for safe in [
            "notepad.exe",
            "ms-settings:",
            "ms-settings:display",
            "https://www.bing.com/search?q=rust",
            "https://cdn.example.com/app.js",
            r"C:\Users\demo\Documents",
            "记事本",
        ] {
            assert!(
                validate_target(safe).is_ok(),
                "expected safe target '{safe}' to pass"
            );
        }

        for blocked in [
            "",
            "   ",
            "notepad.exe\nwhoami",
            "notepad.exe\0",
            "file:///C:/Windows/System32/cmd.exe",
            "FILE://server/share/run.exe",
            "javascript:alert(1)",
            "ms-msdt:/id PCWDiagnostic",
            "search-ms:query=test",
            r"C:\temp\payload.bat",
            r"C:\temp\payload.CMD",
            "deploy.ps1",
            "evil.vbs",
            "dropper.js",
            "dropper.jse",
            "script.wsf",
            "shell.hta",
            "fake.scr",
            "installer.msi",
            "\"evil.bat\"",
            "evil.ps1 -NoProfile",
        ] {
            assert!(
                validate_target(blocked).is_err(),
                "expected dangerous target '{blocked}' to be blocked"
            );
        }
    }
}
