//! Windows UI Automation (UIA) foreground window control perception.
//!
//! Reads a cached subtree of the foreground window (or the next visible
//! non-self top-level window when Freefall itself is focused) in an isolated
//! MTA COM worker thread with a hard timeout.
//!
//! Privacy rule: any element whose `IsPassword` property is `true` — or cannot
//! be read — is skipped along with its entire subtree, and `ValuePattern` is
//! never queried.

use std::collections::HashSet;
#[cfg(windows)]
use std::time::Duration;

/// Default maximum number of UI elements retained in a snapshot.
pub const DEFAULT_MAX_ELEMENTS: usize = 80;

/// Maximum UTF-8 byte length of [`format_for_prompt`] output.
pub const MAX_PROMPT_BYTES: usize = 4000;

/// Hard timeout for a single UIA foreground snapshot so slow apps never stall the agent.
#[cfg(windows)]
const SNAPSHOT_TIMEOUT: Duration = Duration::from_millis(1500);

/// Upper bounds for traversing the cached UIA tree in one snapshot.
#[cfg(windows)]
const MAX_WALK_NODES: usize = 2500;
#[cfg(windows)]
const MAX_WALK_DEPTH: usize = 32;

/// Summary of a single visible UI control mapped to capture screen coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiElementSummary {
    pub index: usize,
    pub control_type: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub center_x: i32,
    pub center_y: i32,
    pub enabled: bool,
}

/// Snapshot of the foreground window and its key visible UI controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForegroundUiSnapshot {
    pub window_title: String,
    pub process_name: String,
    pub elements: Vec<UiElementSummary>,
}

/// Capture a foreground UI Automation snapshot mapped to capture screen coordinates.
///
/// Returns `None` on non-Windows platforms, on timeout, when no non-self visible
/// window exists, or if UI Automation fails to read the window.
#[cfg(windows)]
pub async fn snapshot_foreground(
    screen_width: u32,
    screen_height: u32,
    origin_x: i32,
    origin_y: i32,
    max_elements: usize,
) -> Option<ForegroundUiSnapshot> {
    if screen_width == 0 || screen_height == 0 {
        return None;
    }
    let handle = tokio::task::spawn_blocking(move || {
        win_impl::snapshot_blocking(
            screen_width,
            screen_height,
            origin_x,
            origin_y,
            max_elements,
        )
    });
    match tokio::time::timeout(SNAPSHOT_TIMEOUT, handle).await {
        Ok(Ok(snapshot)) => snapshot,
        Ok(Err(_)) | Err(_) => None,
    }
}

/// Non-Windows stub: UI Automation is only available on Windows.
#[cfg(not(windows))]
pub async fn snapshot_foreground(
    _screen_width: u32,
    _screen_height: u32,
    _origin_x: i32,
    _origin_y: i32,
    _max_elements: usize,
) -> Option<ForegroundUiSnapshot> {
    None
}

/// Format a [`ForegroundUiSnapshot`] into a compact prompt section strictly bounded
/// to at most [`MAX_PROMPT_BYTES`] (4000) UTF-8 bytes.
pub fn format_for_prompt(snapshot: &ForegroundUiSnapshot) -> String {
    let mut out = String::new();
    let title = sanitize_inline(&snapshot.window_title, 120);
    let proc_name = sanitize_inline(&snapshot.process_name, 64);

    let header = if proc_name.is_empty() {
        format!("Foreground Window: \"{title}\"\n")
    } else {
        format!("Foreground Window: \"{title}\" ({proc_name})\n")
    };
    push_bounded(&mut out, &header, MAX_PROMPT_BYTES);

    if snapshot.elements.is_empty() {
        push_bounded(&mut out, "Visible UI Elements: (none)\n", MAX_PROMPT_BYTES);
        return out;
    }

    push_bounded(
        &mut out,
        "Visible UI Elements (screen px, center @ (x,y)):\n",
        MAX_PROMPT_BYTES,
    );

    // Reserve enough room for a truncation notice if we run out of budget.
    const RESERVE_FOR_NOTICE: usize = 48;
    let total = snapshot.elements.len();

    for (pos, el) in snapshot.elements.iter().enumerate() {
        let name = sanitize_inline(&el.name, 72);
        let state = if el.enabled { "" } else { " [disabled]" };
        let line = if name.is_empty() {
            format!(
                "[{}] {} @ ({},{}) rect=({},{},{}x{}){}\n",
                el.index, el.control_type, el.center_x, el.center_y, el.x, el.y, el.w, el.h, state
            )
        } else {
            format!(
                "[{}] {} \"{}\" @ ({},{}) rect=({},{},{}x{}){}\n",
                el.index,
                el.control_type,
                name,
                el.center_x,
                el.center_y,
                el.x,
                el.y,
                el.w,
                el.h,
                state
            )
        };

        let remaining = total - pos;
        let limit = if remaining > 1 {
            MAX_PROMPT_BYTES.saturating_sub(RESERVE_FOR_NOTICE)
        } else {
            MAX_PROMPT_BYTES
        };

        if out.len() + line.len() > limit {
            let notice = format!("... ({remaining} more elements omitted)\n");
            push_bounded(&mut out, &notice, MAX_PROMPT_BYTES);
            break;
        }
        out.push_str(&line);
    }

    out
}

/// Append `segment` into `buf` without exceeding `max_bytes` and never splitting a UTF-8 char.
fn push_bounded(buf: &mut String, segment: &str, max_bytes: usize) {
    let avail = max_bytes.saturating_sub(buf.len());
    if avail == 0 {
        return;
    }
    if segment.len() <= avail {
        buf.push_str(segment);
        return;
    }
    let mut end = avail;
    while end > 0 && !segment.is_char_boundary(end) {
        end -= 1;
    }
    buf.push_str(&segment[..end]);
}

/// Collapse whitespace, strip quotes/control chars, and cap length by char count.
fn sanitize_inline(raw: &str, max_chars: usize) -> String {
    let mut cleaned = String::new();
    let mut prev_space = true;
    let mut count = 0usize;
    for ch in raw.chars() {
        let mapped = if ch.is_control() || ch.is_whitespace() {
            ' '
        } else if ch == '"' {
            '\''
        } else {
            ch
        };
        if mapped == ' ' {
            if !prev_space {
                if count >= max_chars {
                    break;
                }
                cleaned.push(' ');
                count += 1;
                prev_space = true;
            }
        } else {
            if count >= max_chars {
                break;
            }
            cleaned.push(mapped);
            count += 1;
            prev_space = false;
        }
    }
    cleaned.trim_end().to_owned()
}

/// Pure representation of a cached UIA node so filtering, privacy, and coordinate
/// projection can be tested deterministically on any OS.
#[derive(Clone, Debug)]
struct RawUiaNode {
    control_type_id: i32,
    name: String,
    automation_id: String,
    enabled: bool,
    is_password: bool,
    /// Bounding rectangle in physical virtual-desktop pixels: `(left, top, right, bottom)`.
    rect: (i32, i32, i32, i32),
    children: Vec<RawUiaNode>,
}

/// Map UIA `ControlTypeId` to `(label, is_interactive, allow_unnamed)`.
/// Returns `None` for structural containers whose children should still be traversed.
fn classify_control_type(id: i32) -> Option<(&'static str, bool, bool)> {
    match id {
        50000 => Some(("Button", true, false)),
        50031 => Some(("SplitButton", true, false)),
        50004 => Some(("Edit", true, true)),
        50011 => Some(("MenuItem", true, false)),
        50019 => Some(("TabItem", true, false)),
        50005 => Some(("Hyperlink", true, false)),
        50007 => Some(("ListItem", true, false)),
        50024 => Some(("TreeItem", true, false)),
        50002 => Some(("CheckBox", true, true)),
        50013 => Some(("RadioButton", true, true)),
        50003 => Some(("ComboBox", true, true)),
        50015 => Some(("Slider", true, true)),
        50029 => Some(("DataItem", true, false)),
        50020 => Some(("Text", false, false)),
        _ => None,
    }
}

/// Capture coordinate space mapping physical virtual-desktop coordinates onto stream pixels.
#[derive(Clone, Copy, Debug)]
struct CaptureViewport {
    origin_x: i32,
    origin_y: i32,
    capture_w: u32,
    capture_h: u32,
    screen_w: u32,
    screen_h: u32,
}

/// Project a physical desktop rect `(left, top, right, bottom)` onto capture screen pixels.
/// Returns `None` when outside the capture region or when visible width/height <= 2px.
fn map_rect_to_screen(
    rect: (i32, i32, i32, i32),
    vp: CaptureViewport,
) -> Option<(i32, i32, i32, i32, i32, i32)> {
    if vp.capture_w == 0 || vp.capture_h == 0 || vp.screen_w == 0 || vp.screen_h == 0 {
        return None;
    }
    let (left, top, right, bottom) = rect;
    let raw_w = i64::from(right) - i64::from(left);
    let raw_h = i64::from(bottom) - i64::from(top);
    if raw_w <= 2 || raw_h <= 2 {
        return None;
    }

    let rel_l = (i64::from(left) - i64::from(vp.origin_x)) as f64;
    let rel_t = (i64::from(top) - i64::from(vp.origin_y)) as f64;
    let rel_r = (i64::from(right) - i64::from(vp.origin_x)) as f64;
    let rel_b = (i64::from(bottom) - i64::from(vp.origin_y)) as f64;

    let sx = f64::from(vp.screen_w) / f64::from(vp.capture_w);
    let sy = f64::from(vp.screen_h) / f64::from(vp.capture_h);

    let max_x = vp.screen_w as i32;
    let max_y = vp.screen_h as i32;

    let x0 = (rel_l * sx).round() as i32;
    let y0 = (rel_t * sy).round() as i32;
    let x1 = (rel_r * sx).round() as i32;
    let y1 = (rel_b * sy).round() as i32;

    // Reject elements wholly outside the captured screen.
    if x1 <= 0 || y1 <= 0 || x0 >= max_x || y0 >= max_y {
        return None;
    }

    let cx0 = x0.clamp(0, max_x);
    let cy0 = y0.clamp(0, max_y);
    let cx1 = x1.clamp(0, max_x);
    let cy1 = y1.clamp(0, max_y);

    let w = cx1 - cx0;
    let h = cy1 - cy0;
    if w <= 2 || h <= 2 {
        return None;
    }

    let center_x = (cx0 + w / 2).clamp(0, max_x.saturating_sub(1));
    let center_y = (cy0 + h / 2).clamp(0, max_y.saturating_sub(1));
    Some((cx0, cy0, w, h, center_x, center_y))
}

/// Filter, deduplicate, and project a raw UIA tree into prompt-ready elements.
///
/// Any password node (and its entire subtree) is discarded unconditionally.
fn collect_elements(
    root: &RawUiaNode,
    viewport: CaptureViewport,
    max_elements: usize,
) -> Vec<UiElementSummary> {
    if max_elements == 0 {
        return Vec::new();
    }

    struct Collector {
        viewport: CaptureViewport,
        seen: HashSet<(String, String, i32, i32)>,
        interactive: Vec<UiElementSummary>,
        passive_text: Vec<UiElementSummary>,
    }

    impl Collector {
        fn visit(&mut self, node: &RawUiaNode) {
            // Strict privacy: never expose a password control or anything inside its subtree.
            if node.is_password {
                return;
            }

            if let Some((label, is_interactive, allow_unnamed)) =
                classify_control_type(node.control_type_id)
                && let Some((x, y, w, h, center_x, center_y)) =
                    map_rect_to_screen(node.rect, self.viewport)
            {
                let mut name = sanitize_inline(&node.name, 80);
                if name.is_empty() && is_interactive {
                    name = sanitize_inline(&node.automation_id, 60);
                }
                if !name.is_empty() || allow_unnamed {
                    let dedup_key = (
                        label.to_owned(),
                        name.clone(),
                        center_x / 4,
                        center_y / 4,
                    );
                    if self.seen.insert(dedup_key) {
                        let summary = UiElementSummary {
                            index: 0,
                            control_type: label.to_owned(),
                            name,
                            x,
                            y,
                            w,
                            h,
                            center_x,
                            center_y,
                            enabled: node.enabled,
                        };
                        if is_interactive {
                            self.interactive.push(summary);
                        } else {
                            self.passive_text.push(summary);
                        }
                    }
                }
            }

            for child in &node.children {
                self.visit(child);
            }
        }
    }

    let mut collector = Collector {
        viewport,
        seen: HashSet::new(),
        interactive: Vec::new(),
        passive_text: Vec::new(),
    };
    collector.visit(root);

    // Prioritize interactive controls first, then fill remaining slots with visible Text nodes.
    let mut result = Vec::with_capacity(max_elements.min(
        collector.interactive.len() + collector.passive_text.len(),
    ));
    for el in collector.interactive.into_iter().take(max_elements) {
        result.push(el);
    }
    if result.len() < max_elements {
        let remaining = max_elements - result.len();
        for el in collector.passive_text.into_iter().take(remaining) {
            result.push(el);
        }
    }
    for (idx, el) in result.iter_mut().enumerate() {
        el.index = idx + 1;
    }
    result
}

#[cfg(windows)]
mod win_impl {
    use std::{ffi::c_void, mem::size_of, path::Path};

    use windows::{
        Win32::{
            Foundation::{
                CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, RPC_E_CHANGED_MODE, S_FALSE, S_OK,
            },
            Graphics::{
                Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
                Gdi::{
                    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
                },
            },
            System::{
                Com::{
                    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                    CoUninitialize,
                },
                Threading::{
                    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                    QueryFullProcessImageNameW,
                },
            },
            UI::{
                Accessibility::{
                    CUIAutomation, IUIAutomation, IUIAutomationElement, TreeScope_Subtree,
                    UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId,
                    UIA_ControlTypePropertyId, UIA_IsEnabledPropertyId, UIA_IsPasswordPropertyId,
                    UIA_NamePropertyId, UIA_ProcessIdPropertyId,
                },
                WindowsAndMessaging::{
                    EnumChildWindows, EnumWindows, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow,
                    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
                    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SM_CXVIRTUALSCREEN,
                    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WS_EX_APPWINDOW,
                    WS_EX_TOOLWINDOW,
                },
            },
        },
        core::{BOOL, PWSTR},
    };

    use super::{
        CaptureViewport, ForegroundUiSnapshot, MAX_WALK_DEPTH, MAX_WALK_NODES, RawUiaNode,
        collect_elements,
    };

    struct ComGuard(bool);

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances CoInitializeEx on this blocking worker thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn init_com_mta() -> Option<ComGuard> {
        // SAFETY: called on a dedicated spawn_blocking thread.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Some(ComGuard(true))
        } else if hr == RPC_E_CHANGED_MODE {
            // Thread already initialized with another apartment model; do not uninitialize.
            Some(ComGuard(false))
        } else {
            None
        }
    }

    struct ProcessHandle(HANDLE);

    impl Drop for ProcessHandle {
        fn drop(&mut self) {
            // SAFETY: handle returned by OpenProcess and owned uniquely here.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn pid_of(hwnd: HWND) -> u32 {
        let mut pid = 0u32;
        // SAFETY: valid out pointer; stale hwnd leaves pid == 0.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid
    }

    fn window_title(hwnd: HWND) -> String {
        let mut buf = [0u16; 512];
        // SAFETY: valid writable buffer for GetWindowTextW.
        let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
            .trim()
            .to_owned()
    }

    fn class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: valid writable buffer.
        let len = unsafe { GetClassNameW(hwnd, &mut buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    fn process_name_of(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        // SAFETY: limited query permission only, wrapped in RAII ProcessHandle.
        let Ok(handle) =
            (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            return String::new();
        };
        let proc = ProcessHandle(handle);
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: buf holds `len` u16 elements and `len` receives written code units.
        let ok = unsafe {
            QueryFullProcessImageNameW(
                proc.0,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        }
        .is_ok();
        if !ok || len == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(full)
    }

    fn is_cloaked(hwnd: HWND) -> bool {
        let mut cloaked: u32 = 0;
        // SAFETY: `cloaked` is a valid u32 out buffer of size 4 bytes.
        let ok = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as u32,
            )
        }
        .is_ok();
        ok && cloaked != 0
    }

    fn window_rect(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        // SAFETY: valid out pointer.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some(rect)
    }

    fn rects_intersect(a: RECT, b: (i32, i32, i32, i32)) -> bool {
        let (bl, bt, br, bb) = b;
        a.right > bl && a.left < br && a.bottom > bt && a.top < bb
    }

    fn is_usable_window(hwnd: HWND, self_pid: u32) -> bool {
        if hwnd.0.is_null() {
            return false;
        }
        let pid = pid_of(hwnd);
        if pid == 0 || pid == self_pid {
            return false;
        }
        // SAFETY: read-only window state queries on a candidate HWND.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return false;
            }
            if is_cloaked(hwnd) {
                return false;
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
                return false;
            }
        }
        let Some(rect) = window_rect(hwnd) else {
            return false;
        };
        if rect.right - rect.left <= 2 || rect.bottom - rect.top <= 2 {
            return false;
        }
        let class = class_name(hwnd);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        true
    }

    /// For Store/UWP windows hosted by `ApplicationFrameWindow`, find the hosted
    /// child window's PID so `process_name` reflects the real app rather than the host.
    fn resolve_effective_pid(hwnd: HWND, host_pid: u32) -> u32 {
        if class_name(hwnd) != "ApplicationFrameWindow" {
            return host_pid;
        }
        unsafe extern "system" fn find_child_pid(child: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: lparam points to `(host_pid, found_pid)` alive during EnumChildWindows.
            let state = unsafe { &mut *(lparam.0 as *mut (u32, Option<u32>)) };
            let child_pid = pid_of(child);
            if child_pid != 0 && child_pid != state.0 {
                state.1 = Some(child_pid);
                return BOOL(0);
            }
            BOOL(1)
        }
        let mut state: (u32, Option<u32>) = (host_pid, None);
        // SAFETY: callback only reads/writes `state`, which lives on this stack frame.
        let _ = unsafe {
            EnumChildWindows(
                Some(hwnd),
                Some(find_child_pid),
                LPARAM(&mut state as *mut (u32, Option<u32>) as isize),
            )
        };
        state.1.unwrap_or(host_pid)
    }

    fn pick_target_window(self_pid: u32, capture_bounds: (i32, i32, i32, i32)) -> Option<HWND> {
        // SAFETY: Win32 query returning the current foreground window handle.
        let fg = unsafe { GetForegroundWindow() };
        if is_usable_window(fg, self_pid) {
            return Some(fg);
        }

        // Foreground window belongs to Freefall (or is unusable): walk top-level windows
        // in Z-order and pick the topmost non-self visible window.
        unsafe extern "system" fn collect_hwnds(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: lparam points to `Vec<HWND>` alive for the duration of EnumWindows.
            let list = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
            list.push(hwnd);
            BOOL(1)
        }

        let mut hwnds: Vec<HWND> = Vec::new();
        // SAFETY: callback pushes into local `hwnds`.
        if unsafe {
            EnumWindows(
                Some(collect_hwnds),
                LPARAM(&mut hwnds as *mut Vec<HWND> as isize),
            )
        }
        .is_err()
        {
            return None;
        }

        let mut fallback: Option<HWND> = None;
        for hwnd in hwnds {
            if !is_usable_window(hwnd, self_pid) {
                continue;
            }
            let title = window_title(hwnd);
            if title.is_empty() {
                continue;
            }
            if let Some(rect) = window_rect(hwnd)
                && rects_intersect(rect, capture_bounds)
            {
                return Some(hwnd);
            }
            if fallback.is_none() {
                fallback = Some(hwnd);
            }
        }
        fallback
    }

    /// Infer the physical pixel dimensions of the captured monitor/desktop matching
    /// `(origin_x, origin_y)` and aspect ratio of `(screen_width, screen_height)`.
    ///
    /// Freefall scales captured frames to `height = 720` (`Monitor::screen`), while UIA
    /// reports physical pixels. Matching the monitor or virtual desktop preserves exact
    /// coordinate alignment on 1080p/1440p/4K/HiDPI displays without changing the API.
    fn resolve_capture_dimensions(
        origin_x: i32,
        origin_y: i32,
        screen_width: u32,
        screen_height: u32,
    ) -> (u32, u32) {
        let aspect_matches = |w: i32, h: i32| -> bool {
            if w <= 0 || h <= 0 {
                return false;
            }
            let phys = f64::from(w) / f64::from(h);
            let stream = f64::from(screen_width) / f64::from(screen_height);
            ((phys - stream).abs() / stream.max(0.01)) < 0.025
        };

        // 1. Check the monitor covering (origin_x, origin_y).
        // SAFETY: GDI queries with valid stack-allocated structs.
        unsafe {
            let hmon = MonitorFromPoint(
                POINT {
                    x: origin_x.saturating_add(1),
                    y: origin_y.saturating_add(1),
                },
                MONITOR_DEFAULTTONEAREST,
            );
            if !hmon.0.is_null() {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut info).as_bool() {
                    let rc = info.rcMonitor;
                    let mw = rc.right - rc.left;
                    let mh = rc.bottom - rc.top;
                    if rc.left == origin_x && rc.top == origin_y && aspect_matches(mw, mh) {
                        return (mw as u32, mh as u32);
                    }
                }
            }

            // 2. Check the full virtual desktop (e.g. `--monitors all`).
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if vx == origin_x && vy == origin_y && aspect_matches(vw, vh) {
                return (vw as u32, vh as u32);
            }
        }

        // 3. Fallback: assume 1:1 with caller-provided dimensions.
        (screen_width, screen_height)
    }

    fn read_cached_tree(
        el: &IUIAutomationElement,
        depth: usize,
        visited: &mut usize,
    ) -> Option<RawUiaNode> {
        if *visited >= MAX_WALK_NODES {
            return None;
        }
        *visited += 1;

        // SAFETY: reads only cached properties prepared by ElementFromHandleBuildCache.
        unsafe {
            // Strict privacy: if IsPassword is true OR unreadable, skip node & entire subtree.
            let is_password = el
                .CachedIsPassword()
                .map(|b| b.as_bool())
                .unwrap_or(true);
            if is_password {
                return None;
            }

            let control_type_id = el.CachedControlType().map(|c| c.0).unwrap_or(0);
            let name = el.CachedName().map(|s| s.to_string()).unwrap_or_default();
            let automation_id = el
                .CachedAutomationId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let enabled = el
                .CachedIsEnabled()
                .map(|b| b.as_bool())
                .unwrap_or(false);
            let r = el.CachedBoundingRectangle().unwrap_or_default();
            // Touch CachedProcessId to confirm the cached property is available if needed.
            let _pid = el.CachedProcessId().unwrap_or(0);

            let mut children = Vec::new();
            if depth < MAX_WALK_DEPTH
                && *visited < MAX_WALK_NODES
                && let Ok(arr) = el.GetCachedChildren()
            {
                let count = arr.Length().unwrap_or(0).max(0);
                for i in 0..count {
                    if *visited >= MAX_WALK_NODES {
                        break;
                    }
                    if let Ok(child_el) = arr.GetElement(i)
                        && let Some(child_node) = read_cached_tree(&child_el, depth + 1, visited)
                    {
                        children.push(child_node);
                    }
                }
            }

            Some(RawUiaNode {
                control_type_id,
                name,
                automation_id,
                enabled,
                is_password: false,
                rect: (r.left, r.top, r.right, r.bottom),
                children,
            })
        }
    }

    pub(super) fn snapshot_blocking(
        screen_width: u32,
        screen_height: u32,
        origin_x: i32,
        origin_y: i32,
        max_elements: usize,
    ) -> Option<ForegroundUiSnapshot> {
        let _com = init_com_mta()?;
        let (capture_w, capture_h) =
            resolve_capture_dimensions(origin_x, origin_y, screen_width, screen_height);
        let capture_bounds = (
            origin_x,
            origin_y,
            origin_x.saturating_add(capture_w as i32),
            origin_y.saturating_add(capture_h as i32),
        );

        let self_pid = std::process::id();
        let hwnd = pick_target_window(self_pid, capture_bounds)?;
        let host_pid = pid_of(hwnd);
        let effective_pid = resolve_effective_pid(hwnd, host_pid);
        let title = window_title(hwnd);
        let proc_name = process_name_of(effective_pid);

        // SAFETY: COM is initialized on this thread; all UIA objects stay confined to it.
        let root_node = unsafe {
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let cache = uia.CreateCacheRequest().ok()?;
            for prop in [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsPasswordPropertyId,
                UIA_AutomationIdPropertyId,
                UIA_ProcessIdPropertyId,
            ] {
                cache.AddProperty(prop).ok()?;
            }
            cache.SetTreeScope(TreeScope_Subtree).ok()?;
            let filter = uia.ControlViewCondition().ok()?;
            cache.SetTreeFilter(&filter).ok()?;

            let root = uia.ElementFromHandleBuildCache(hwnd, &cache).ok()?;
            let mut visited = 0usize;
            read_cached_tree(&root, 0, &mut visited)?
        };

        let viewport = CaptureViewport {
            origin_x,
            origin_y,
            capture_w,
            capture_h,
            screen_w: screen_width,
            screen_h: screen_height,
        };
        let elements = collect_elements(&root_node, viewport, max_elements);

        Some(ForegroundUiSnapshot {
            window_title: title,
            process_name: proc_name,
            elements,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(
        control_type_id: i32,
        name: &str,
        rect: (i32, i32, i32, i32),
        is_password: bool,
        children: Vec<RawUiaNode>,
    ) -> RawUiaNode {
        RawUiaNode {
            control_type_id,
            name: name.to_owned(),
            automation_id: String::new(),
            enabled: true,
            is_password,
            rect,
            children,
        }
    }

    #[test]
    fn password_node_and_entire_subtree_are_strictly_excluded() {
        let secret_child = node(50000, "Reveal Secret", (100, 100, 220, 140), false, vec![]);
        let password_box = node(
            50004,
            "Master Password",
            (100, 100, 400, 140),
            true,
            vec![secret_child],
        );
        let submit_btn = node(50000, "Sign In", (100, 160, 220, 200), false, vec![]);
        let root = node(
            50032,
            "Login Window",
            (0, 0, 800, 600),
            false,
            vec![password_box, submit_btn],
        );

        let viewport = CaptureViewport {
            origin_x: 0,
            origin_y: 0,
            capture_w: 1280,
            capture_h: 720,
            screen_w: 1280,
            screen_h: 720,
        };
        let elements = collect_elements(&root, viewport, 80);
        assert_eq!(elements.len(), 1);
        assert_eq!(elements[0].control_type, "Button");
        assert_eq!(elements[0].name, "Sign In");
        assert_eq!(elements[0].index, 1);
    }

    #[test]
    fn maps_negative_monitor_origin_and_scales_physical_pixels_to_screen() {
        // 4K physical monitor at negative X offset (-1920, 540), size 1920x1080 -> stream 1280x720.
        let btn = node(
            50000,
            "确认",
            (-1920 + 960, 540 + 540, -1920 + 1140, 540 + 600),
            false,
            vec![],
        );
        let tiny = node(
            50000,
            "Tiny",
            (-1920 + 10, 540 + 10, -1920 + 12, 540 + 12),
            false,
            vec![],
        );
        let offscreen = node(50000, "Outside", (500, 100, 600, 140), false, vec![]);
        let root = node(
            50032,
            "Dialog",
            (-1920, 540, 0, 1620),
            false,
            vec![btn, tiny, offscreen],
        );

        let viewport = CaptureViewport {
            origin_x: -1920,
            origin_y: 540,
            capture_w: 1920,
            capture_h: 1080,
            screen_w: 1280,
            screen_h: 720,
        };
        let elements = collect_elements(&root, viewport, 80);
        assert_eq!(elements.len(), 1);
        let el = &elements[0];
        assert_eq!(el.name, "确认");
        assert_eq!((el.x, el.y, el.w, el.h), (640, 360, 120, 40));
        assert_eq!((el.center_x, el.center_y), (700, 380));
    }

    #[test]
    fn prioritizes_interactive_controls_and_respects_max_elements() {
        let mut children = Vec::new();
        for i in 0..5 {
            children.push(node(
                50020,
                &format!("Label {i}"),
                (10, 20 + i * 30, 200, 44 + i * 30),
                false,
                vec![],
            ));
        }
        for i in 0..3 {
            children.push(node(
                50000,
                &format!("Btn {i}"),
                (220, 20 + i * 30, 320, 44 + i * 30),
                false,
                vec![],
            ));
        }
        let root = node(50032, "App", (0, 0, 800, 600), false, children);

        let viewport = CaptureViewport {
            origin_x: 0,
            origin_y: 0,
            capture_w: 800,
            capture_h: 600,
            screen_w: 800,
            screen_h: 600,
        };
        let elements = collect_elements(&root, viewport, 4);
        assert_eq!(elements.len(), 4);
        assert_eq!(elements[0].control_type, "Button");
        assert_eq!(elements[1].control_type, "Button");
        assert_eq!(elements[2].control_type, "Button");
        assert_eq!(elements[3].control_type, "Text");
        assert_eq!(elements[3].index, 4);
    }

    #[test]
    fn format_for_prompt_respects_4000_byte_limit_with_multibyte_chinese() {
        let elements: Vec<UiElementSummary> = (1..=150)
            .map(|i| UiElementSummary {
                index: i,
                control_type: "Button".into(),
                name: format!("中文按钮名称测试项目编号_{i}_非常长的控件描述文本"),
                x: 10,
                y: (i as i32) * 5,
                w: 120,
                h: 32,
                center_x: 70,
                center_y: (i as i32) * 5 + 16,
                enabled: i % 2 == 0,
            })
            .collect();
        let snapshot = ForegroundUiSnapshot {
            window_title: "无标题 - 记事本".into(),
            process_name: "notepad.exe".into(),
            elements,
        };

        let formatted = format_for_prompt(&snapshot);
        assert!(
            formatted.len() <= MAX_PROMPT_BYTES,
            "formatted len {} exceeded {}",
            formatted.len(),
            MAX_PROMPT_BYTES
        );
        assert!(formatted.contains("无标题 - 记事本"));
        assert!(formatted.contains("notepad.exe"));
        assert!(formatted.contains("more elements omitted"));
    }

    #[tokio::test]
    async fn snapshot_foreground_completes_within_timeout_and_respects_bounds() {
        if let Some(snap) = snapshot_foreground(1280, 720, 0, 0, 40).await {
            assert!(snap.elements.len() <= 40);
            for el in &snap.elements {
                assert!(el.w > 2 && el.h > 2);
                assert!((0..1280).contains(&el.center_x));
                assert!((0..720).contains(&el.center_y));
            }
            let prompt = format_for_prompt(&snap);
            assert!(prompt.len() <= MAX_PROMPT_BYTES);
        }
    }
}
