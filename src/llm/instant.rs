//! Zero-model instant local command router (~1ms, 0 tokens).
//!
//! Matches only unambiguous, single-intent short commands (app/URL launch, scrolling,
//! common Windows shortcuts, direct text typing, and ink overlay clearing). Any compound,
//! multi-step, or ambiguous request returns `None` so it falls through to the vision LLM.

use serde_json::{Value, json};

use crate::backend::win_open;

/// Maximum Unicode character length eligible for zero-model instant routing.
const MAX_INSTANT_GOAL_CHARS: usize = 60;

/// Single-intent instant routing match with human-readable description and protocol commands.
#[derive(Clone, Debug, PartialEq)]
pub struct InstantMatch {
    pub description: String,
    pub commands: Vec<Value>,
}

/// Attempt to route a short, single-intent user goal directly to Freefall protocol commands
/// without invoking any remote or local LLM.
///
/// Returns `None` whenever the goal is too long, multi-line, contains compound connectors
/// (such as "然后", "并且", "再", "帮我写", "帮我查", "并", "then", "and then"), or does not
/// unambiguously match a known single action.
pub fn try_match(goal: &str) -> Option<InstantMatch> {
    let raw = goal.trim();
    if raw.is_empty()
        || raw.chars().count() > MAX_INSTANT_GOAL_CHARS
        || raw.contains(['\n', '\r'])
    {
        return None;
    }

    if has_compound_connector(raw) {
        return None;
    }

    // 1. Direct typing keeps the payload intact (including punctuation) while still being
    // filtered by `safety::check_dangerous` in the agent execution layer.
    if let Some(m) = match_direct_type(raw) {
        return Some(m);
    }

    // Strip mild single-intent polite prefixes ("请", "帮我", "麻烦") and trailing punctuation
    // for the remaining structured command categories.
    let cleaned = strip_polite_and_punctuation(raw);
    if cleaned.is_empty() {
        return None;
    }

    // Reject multi-clause punctuation for non-typing commands (e.g. "打开计算器，打开记事本").
    if cleaned.contains([',', '，', ';', '；', '、']) {
        return None;
    }

    if let Some(m) = match_clear_ink(cleaned) {
        return Some(m);
    }
    if let Some(m) = match_shortcut(cleaned) {
        return Some(m);
    }
    if let Some(m) = match_scroll(cleaned) {
        return Some(m);
    }
    if let Some(m) = match_open(cleaned) {
        return Some(m);
    }

    None
}

/// Returns `true` when `text` contains compound task connectors indicating multi-step intent.
fn has_compound_connector(text: &str) -> bool {
    const CN_CONNECTORS: &[&str] = &[
        "然后",
        "并且",
        "帮我写",
        "帮我查",
        "接着",
        "之后",
        "顺便",
        "同时",
        "再",
        "并",
    ];
    if CN_CONNECTORS.iter().any(|kw| text.contains(kw)) {
        return true;
    }

    if text.contains("&&") || text.contains("->") || text.contains('→') {
        return true;
    }

    let lower = text.to_ascii_lowercase();
    contains_ascii_word(&lower, "then") || contains_ascii_phrase(&lower, "and then")
}

fn contains_ascii_word(lower: &str, word: &str) -> bool {
    let bytes = lower.as_bytes();
    let wbytes = word.as_bytes();
    if wbytes.is_empty() || bytes.len() < wbytes.len() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = lower[start..].find(word) {
        let idx = start + rel;
        let end = idx + wbytes.len();
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn contains_ascii_phrase(lower: &str, phrase: &str) -> bool {
    let collapsed: String = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    contains_ascii_word(&collapsed, phrase)
}

fn strip_polite_and_punctuation(raw: &str) -> &str {
    let mut s = raw.trim();
    loop {
        let next = s
            .strip_prefix("请帮我")
            .or_else(|| s.strip_prefix("麻烦帮我"))
            .or_else(|| s.strip_prefix("帮我"))
            .or_else(|| s.strip_prefix("麻烦"))
            .or_else(|| s.strip_prefix("请"))
            .map(str::trim_start);
        match next {
            Some(rest) if rest.len() < s.len() => s = rest,
            _ => break,
        }
    }
    s.trim_end_matches(['。', '.', '！', '!', '?', '？', ' '])
        .trim()
}

fn match_direct_type(raw: &str) -> Option<InstantMatch> {
    let s = raw
        .strip_prefix("请帮我")
        .or_else(|| raw.strip_prefix("帮我"))
        .or_else(|| raw.strip_prefix("请"))
        .unwrap_or(raw)
        .trim_start();

    let payload = strip_type_prefix(s)?;
    let text = payload.trim();
    if text.is_empty() {
        return None;
    }

    let preview: String = text.chars().take(24).collect();
    Some(InstantMatch {
        description: format!("直接输入「{preview}」"),
        commands: vec![json!({
            "type": "computer.text",
            "text": text,
        })],
    })
}

fn strip_type_prefix(s: &str) -> Option<&str> {
    // Require an explicit separator (space or colon) after the verb so natural instructions
    // like "输入账号密码登录" are never misrouted as literal typing.
    for prefix in ["输入 ", "输入\t", "输入:", "输入：", "打字 ", "打字\t", "打字:", "打字："]
    {
        if let Some(rest) = s.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    let lower = s.to_ascii_lowercase();
    for prefix in ["type ", "type\t", "type:"] {
        if lower.starts_with(prefix) {
            return Some(&s[prefix.len()..]);
        }
    }
    None
}

fn match_clear_ink(cleaned: &str) -> Option<InstantMatch> {
    let lower = cleaned.to_ascii_lowercase();
    let matched = matches!(
        lower.as_str(),
        "清空画布"
            | "清除画布"
            | "清除标注"
            | "清空标注"
            | "清屏"
            | "clear ink"
            | "clear overlay"
            | "clear annotations"
    );
    if !matched {
        return None;
    }
    Some(InstantMatch {
        description: "清空画布标注".to_owned(),
        commands: vec![json!({ "type": "annotations.clear" })],
    })
}

fn match_shortcut(cleaned: &str) -> Option<InstantMatch> {
    let lower = cleaned.to_ascii_lowercase();
    let normalized: String = lower.split_whitespace().collect::<Vec<_>>().join(" ");

    let (desc, cmd) = match normalized.as_str() {
        "复制" | "copy" => ("复制 (Ctrl+C)", hotkey(&["ctrl", "c"])),
        "粘贴" | "paste" => ("粘贴 (Ctrl+V)", hotkey(&["ctrl", "v"])),
        "全选" | "select all" => ("全选 (Ctrl+A)", hotkey(&["ctrl", "a"])),
        "撤销" | "undo" => ("撤销 (Ctrl+Z)", hotkey(&["ctrl", "z"])),
        "重做" | "redo" => ("重做 (Ctrl+Y)", hotkey(&["ctrl", "y"])),
        "保存" | "save" => ("保存 (Ctrl+S)", hotkey(&["ctrl", "s"])),
        "切窗口" | "切换窗口" | "switch window" => ("切换窗口 (Alt+Tab)", hotkey(&["alt", "tab"])),
        "显示桌面" | "回到桌面" | "show desktop" => ("显示桌面 (Win+D)", hotkey(&["win", "d"])),
        "任务管理器" | "task manager" => (
            "打开任务管理器 (Ctrl+Shift+Esc)",
            hotkey(&["ctrl", "shift", "esc"]),
        ),
        "截图" | "screenshot" => ("系统截图 (Win+Shift+S)", hotkey(&["win", "shift", "s"])),
        "刷新" | "refresh" => ("刷新页面 (F5)", press("f5")),
        "回车" | "按回车" | "press enter" => ("按回车键 (Enter)", press("enter")),
        "新标签页" | "new tab" => ("新建标签页 (Ctrl+T)", hotkey(&["ctrl", "t"])),
        "关闭标签页" | "close tab" => ("关闭标签页 (Ctrl+W)", hotkey(&["ctrl", "w"])),
        _ => return None,
    };

    Some(InstantMatch {
        description: desc.to_owned(),
        commands: vec![cmd],
    })
}

fn match_scroll(cleaned: &str) -> Option<InstantMatch> {
    let lower = cleaned.to_ascii_lowercase();
    let normalized: String = lower.split_whitespace().collect::<Vec<_>>().join(" ");

    let (direction_sign, desc_dir, remainder) = if let Some(rem) = strip_scroll_down(&normalized) {
        (-1.0_f64, "向下滚动", rem)
    } else {
        let rem = strip_scroll_up(&normalized)?;
        (1.0_f64, "向上滚动", rem)
    };

    let (magnitude, desc_amp) = match remainder.trim() {
        "" | "一下" | "一页" => (360.0_f64, ""),
        "多滚一点" | "多滑一点" | "多翻一点" | "多一点" | "多一些" | "大幅" | "more"
        | "a lot" | "fast" => (720.0_f64, "（大幅）"),
        "一点" | "一点点" | "少一点" | "少滚一点" | "稍微" | "a little" | "slightly"
        | "less" => (180.0_f64, "（小幅）"),
        _ => return None,
    };

    let delta_y = direction_sign * magnitude;
    Some(InstantMatch {
        description: format!("{desc_dir}{desc_amp}"),
        commands: vec![json!({
            "type": "computer.scroll",
            "delta_x": 0.0,
            "delta_y": delta_y,
        })],
    })
}

fn strip_scroll_down(s: &str) -> Option<&str> {
    // Support prefix modifiers like "多往下滚一点" / "稍微向下滚".
    if let Some(rest) = s
        .strip_prefix("多向下滚")
        .or_else(|| s.strip_prefix("多往下滚"))
        .or_else(|| s.strip_prefix("多往下滑"))
        .or_else(|| s.strip_prefix("多向下滑"))
    {
        let r = rest.trim_start_matches('动').trim();
        if r.is_empty() || r == "一点" || r == "一些" {
            return Some("多一点");
        }
        return None;
    }
    if let Some(rest) = s
        .strip_prefix("稍微向下滚")
        .or_else(|| s.strip_prefix("稍微往下滚"))
        .or_else(|| s.strip_prefix("稍微往下滑"))
        .or_else(|| s.strip_prefix("少往下滚"))
    {
        let r = rest.trim_start_matches('动').trim();
        if r.is_empty() || r == "一点" || r == "一下" {
            return Some("一点");
        }
        return None;
    }

    for prefix in [
        "向下滚动",
        "往下滚动",
        "向下滚",
        "往下滚",
        "往下滑",
        "向下滑",
        "向下翻",
        "往下翻",
        "下翻",
        "scroll down",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if prefix == "scroll down" && !rest.is_empty() && !rest.starts_with(' ') {
                continue;
            }
            return Some(rest);
        }
    }
    None
}

fn strip_scroll_up(s: &str) -> Option<&str> {
    if let Some(rest) = s
        .strip_prefix("多向上滚")
        .or_else(|| s.strip_prefix("多往上滚"))
        .or_else(|| s.strip_prefix("多往上滑"))
        .or_else(|| s.strip_prefix("多向上滑"))
    {
        let r = rest.trim_start_matches('动').trim();
        if r.is_empty() || r == "一点" || r == "一些" {
            return Some("多一点");
        }
        return None;
    }
    if let Some(rest) = s
        .strip_prefix("稍微向上滚")
        .or_else(|| s.strip_prefix("稍微往上滚"))
        .or_else(|| s.strip_prefix("稍微往上滑"))
        .or_else(|| s.strip_prefix("少往上滚"))
    {
        let r = rest.trim_start_matches('动').trim();
        if r.is_empty() || r == "一点" || r == "一下" {
            return Some("一点");
        }
        return None;
    }

    for prefix in [
        "向上滚动",
        "往上滚动",
        "向上滚",
        "往上滚",
        "往上滑",
        "向上滑",
        "向上翻",
        "往上翻",
        "上翻",
        "scroll up",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            if prefix == "scroll up" && !rest.is_empty() && !rest.starts_with(' ') {
                continue;
            }
            return Some(rest);
        }
    }
    None
}

fn match_open(cleaned: &str) -> Option<InstantMatch> {
    let target_raw = if let Some(rest) = cleaned.strip_prefix("打开") {
        rest.trim()
    } else if let Some(rest) = cleaned.strip_prefix("启动") {
        rest.trim()
    } else {
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("open ") || lower.starts_with("open\t") {
            cleaned[5..].trim()
        } else {
            return None;
        }
    };

    let target = target_raw
        .trim_matches(['"', '\'', '「', '」', '《', '》'])
        .trim();
    if target.is_empty() {
        return None;
    }

    let lower = target.to_ascii_lowercase();
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && !target.chars().any(char::is_whitespace)
        && win_open::validate_target(target).is_ok()
    {
        return Some(InstantMatch {
            description: format!("打开网址 {target}"),
            commands: vec![json!({
                "type": "computer.open",
                "target": target,
            })],
        });
    }

    if let Some(canonical) = canonical_open_alias(&lower) {
        return Some(InstantMatch {
            description: format!("打开 {target}"),
            commands: vec![json!({
                "type": "computer.open",
                "target": canonical,
            })],
        });
    }

    // Dynamically match any installed Windows Start Menu / Desktop app (e.g. QQ, 微信, Steam, WPS)
    // as long as the target is a short, safe app name without paths or arguments.
    if target.chars().count() <= 24
        && !target.contains(['\\', '/', ':', '"', '\''])
        && win_open::can_resolve_app(target)
    {
        return Some(InstantMatch {
            description: format!("打开 {target}"),
            commands: vec![json!({
                "type": "computer.open",
                "target": target,
            })],
        });
    }

    None
}

/// Whitelist of unambiguous Windows app & user-folder aliases safe for zero-model launch.
fn canonical_open_alias(lower: &str) -> Option<&'static str> {
    match lower {
        "记事本" | "notepad" | "notepad.exe" => Some("notepad"),
        "计算器" | "calc" | "calc.exe" | "calculator" => Some("calc"),
        "画图" | "paint" | "mspaint" | "mspaint.exe" => Some("paint"),
        "设置" | "系统设置" | "settings" | "windows settings" => Some("settings"),
        "任务管理器" | "taskmgr" | "taskmgr.exe" | "task manager" => Some("taskmgr"),
        "资源管理器" | "文件管理器" | "explorer" | "explorer.exe" | "file explorer" => {
            Some("explorer")
        }
        "终端" | "terminal" | "wt" | "wt.exe" | "windows terminal" => Some("wt"),
        "edge" | "微软浏览器" | "msedge" | "msedge.exe" | "microsoft edge" => Some("edge"),
        "chrome" | "谷歌浏览器" | "google chrome" | "chrome.exe" => Some("chrome"),
        "vscode" | "vs code" | "code" => Some("code"),
        "桌面" | "desktop" => Some("desktop"),
        "文档" | "我的文档" | "documents" => Some("documents"),
        "下载" | "downloads" => Some("downloads"),
        "图片" | "pictures" => Some("pictures"),
        _ => None,
    }
}

fn hotkey(keys: &[&str]) -> Value {
    json!({
        "type": "computer.hotkey",
        "keys": keys,
    })
}

fn press(key: &str) -> Value {
    json!({
        "type": "computer.press",
        "key": key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::safety::check_dangerous;

    #[test]
    fn matches_known_open_aliases_and_urls_case_insensitively() {
        for (goal, expected_target) in [
            ("打开记事本", "notepad"),
            ("打开 Notepad", "notepad"),
            ("启动 计算器", "calc"),
            ("open CALC", "calc"),
            ("打开画图", "paint"),
            ("打开系统设置", "settings"),
            ("open settings", "settings"),
            ("打开任务管理器", "taskmgr"),
            ("打开资源管理器", "explorer"),
            ("打开文件管理器", "explorer"),
            ("打开终端", "wt"),
            ("open wt", "wt"),
            ("打开微软浏览器", "edge"),
            ("open edge", "edge"),
            ("打开chrome", "chrome"),
            ("open vscode", "code"),
            ("打开桌面", "desktop"),
            ("打开文档", "documents"),
            ("打开下载", "downloads"),
            ("open pictures", "pictures"),
            ("帮我打开记事本。", "notepad"),
            ("打开 https://example.com/docs", "https://example.com/docs"),
            ("open http://127.0.0.1:8080", "http://127.0.0.1:8080"),
        ] {
            let m = try_match(goal).unwrap_or_else(|| panic!("expected instant match for '{goal}'"));
            assert_eq!(m.commands.len(), 1);
            assert_eq!(m.commands[0]["type"], "computer.open");
            assert_eq!(m.commands[0]["target"], expected_target, "goal: {goal}");
        }

        // Unknown apps or unsafe schemes must NOT be intercepted.
        for non_match in [
            "打开不存在的软件XYZ999",
            "打开未知软件",
            "open nonexistent_app_xyz999",
            "open file:///C:/Windows/cmd.exe",
            "打开 javascript:alert(1)",
            "打开 https://example.com 查一下文档",
        ] {
            assert!(
                try_match(non_match).is_none(),
                "must not intercept '{non_match}'"
            );
        }
    }

    #[test]
    fn matches_scroll_directions_and_amplitudes() {
        let down = try_match("向下滚").unwrap();
        assert_eq!(down.commands[0]["type"], "computer.scroll");
        assert_eq!(down.commands[0]["delta_y"], -360.0);

        let down_more = try_match("往下滚多滚一点").unwrap();
        assert_eq!(down_more.commands[0]["delta_y"], -720.0);

        let down_more_prefix = try_match("多往下滚一点").unwrap();
        assert_eq!(down_more_prefix.commands[0]["delta_y"], -720.0);

        let down_little = try_match("往下滑一点").unwrap();
        assert_eq!(down_little.commands[0]["delta_y"], -180.0);

        let down_en = try_match("Scroll Down").unwrap();
        assert_eq!(down_en.commands[0]["delta_y"], -360.0);

        let up = try_match("向上滚").unwrap();
        assert_eq!(up.commands[0]["delta_y"], 360.0);

        let up_alt = try_match("上翻").unwrap();
        assert_eq!(up_alt.commands[0]["delta_y"], 360.0);

        let up_little = try_match("scroll up a little").unwrap();
        assert_eq!(up_little.commands[0]["delta_y"], 180.0);

        let up_more = try_match("scroll up more").unwrap();
        assert_eq!(up_more.commands[0]["delta_y"], 720.0);
    }

    #[test]
    fn matches_common_shortcuts_and_clear_ink() {
        let cases: &[(&str, &str, Value)] = &[
            ("复制", "computer.hotkey", json!(["ctrl", "c"])),
            ("COPY", "computer.hotkey", json!(["ctrl", "c"])),
            ("粘贴", "computer.hotkey", json!(["ctrl", "v"])),
            ("paste", "computer.hotkey", json!(["ctrl", "v"])),
            ("全选", "computer.hotkey", json!(["ctrl", "a"])),
            ("select all", "computer.hotkey", json!(["ctrl", "a"])),
            ("撤销", "computer.hotkey", json!(["ctrl", "z"])),
            ("undo", "computer.hotkey", json!(["ctrl", "z"])),
            ("重做", "computer.hotkey", json!(["ctrl", "y"])),
            ("redo", "computer.hotkey", json!(["ctrl", "y"])),
            ("保存", "computer.hotkey", json!(["ctrl", "s"])),
            ("save", "computer.hotkey", json!(["ctrl", "s"])),
            ("切窗口", "computer.hotkey", json!(["alt", "tab"])),
            ("切换窗口", "computer.hotkey", json!(["alt", "tab"])),
            ("switch window", "computer.hotkey", json!(["alt", "tab"])),
            ("显示桌面", "computer.hotkey", json!(["win", "d"])),
            ("回到桌面", "computer.hotkey", json!(["win", "d"])),
            ("show desktop", "computer.hotkey", json!(["win", "d"])),
            ("任务管理器", "computer.hotkey", json!(["ctrl", "shift", "esc"])),
            ("task manager", "computer.hotkey", json!(["ctrl", "shift", "esc"])),
            ("截图", "computer.hotkey", json!(["win", "shift", "s"])),
            ("screenshot", "computer.hotkey", json!(["win", "shift", "s"])),
            ("新标签页", "computer.hotkey", json!(["ctrl", "t"])),
            ("new tab", "computer.hotkey", json!(["ctrl", "t"])),
            ("关闭标签页", "computer.hotkey", json!(["ctrl", "w"])),
            ("close tab", "computer.hotkey", json!(["ctrl", "w"])),
        ];
        for (goal, kind, keys) in cases {
            let m = try_match(goal).unwrap_or_else(|| panic!("missed shortcut '{goal}'"));
            assert_eq!(m.commands[0]["type"], *kind);
            assert_eq!(m.commands[0]["keys"], *keys);
        }

        for (goal, key) in [
            ("刷新", "f5"),
            ("Refresh", "f5"),
            ("回车", "enter"),
            ("按回车", "enter"),
            ("press enter", "enter"),
        ] {
            let m = try_match(goal).unwrap_or_else(|| panic!("missed press '{goal}'"));
            assert_eq!(m.commands[0]["type"], "computer.press");
            assert_eq!(m.commands[0]["key"], key);
        }

        for goal in [
            "清空画布",
            "清除画布",
            "清除标注",
            "清屏",
            "clear ink",
            "Clear Overlay",
            "请清空画布。",
        ] {
            let m = try_match(goal).unwrap_or_else(|| panic!("missed clear '{goal}'"));
            assert_eq!(m.commands[0]["type"], "annotations.clear");
        }
    }

    #[test]
    fn matches_direct_type_and_preserves_safety_check_coverage() {
        let m1 = try_match("输入 hello world").unwrap();
        assert_eq!(m1.commands[0]["type"], "computer.text");
        assert_eq!(m1.commands[0]["text"], "hello world");

        let m2 = try_match("打字 你好世界").unwrap();
        assert_eq!(m2.commands[0]["text"], "你好世界");

        let m3 = try_match("TYPE Rust 2026").unwrap();
        assert_eq!(m3.commands[0]["text"], "Rust 2026");

        let m4 = try_match("输入：测试内容").unwrap();
        assert_eq!(m4.commands[0]["text"], "测试内容");

        // Dangerous shell text still triggers `safety::check_dangerous` in agent pipeline.
        let dangerous = try_match("输入 rm -rf /tmp/demo").unwrap();
        assert!(
            check_dangerous(&dangerous.commands[0], "输入 rm -rf /tmp/demo").is_some(),
            "dangerous instant text must still be caught by safety::check_dangerous"
        );

        // No separator after verb -> ambiguous instruction, must fall through to LLM.
        assert!(try_match("输入账号密码并登录").is_none());
        assert!(try_match("输入密码登录").is_none());
        assert!(try_match("type ").is_none());
    }

    #[test]
    fn refuses_compound_long_or_ambiguous_requests() {
        for compound in [
            "打开记事本然后输入你好",
            "打开记事本并且保存",
            "复制再粘贴",
            "打开记事本并写一段总结",
            "帮我写一封请假邮件",
            "帮我查一下今天北京天气",
            "open notepad then type hello",
            "open calc and then press enter",
            "打开计算器，打开记事本",
            "打开记事本；保存",
            "点击屏幕左上角的设置按钮",
            "把窗口拖到右边",
            "请帮我把当前网页里的第一张图片保存到桌面文件夹下面并重命名为封面图然后发给群里所有同事确认一下",
            "输入 hello\nworld",
        ] {
            assert!(
                try_match(compound).is_none(),
                "must NOT intercept compound/long/ambiguous goal: '{compound}'"
            );
        }
    }
}
