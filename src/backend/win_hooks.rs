//! Global Windows low-level keyboard hook for emergency double-Esc stop.
//!
//! Never swallows user keystrokes (`CallNextHookEx` is always called) and
//! ignores injected keyboard events (`LLKHF_INJECTED`).

use std::time::{Duration, Instant};

use anyhow::Result;
use tokio::sync::watch;

/// Win32 virtual-key code for the Escape key (`VK_ESCAPE`).
pub const VK_ESCAPE: u32 = 0x1B;

/// Default window within which two consecutive physical Esc presses trigger a stop.
pub const DEFAULT_DOUBLE_ESC_WINDOW: Duration = Duration::from_millis(750);

/// Pure state machine detecting two consecutive physical `VK_ESCAPE` presses
/// within a configurable window (default 750ms).
#[derive(Clone, Debug)]
pub struct DoubleEscDetector {
    window: Duration,
    last_esc: Option<Instant>,
}

impl Default for DoubleEscDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl DoubleEscDetector {
    /// Create a detector using the default 750ms window.
    pub fn new() -> Self {
        Self::with_window(DEFAULT_DOUBLE_ESC_WINDOW)
    }

    /// Create a detector using a custom double-press window.
    pub fn with_window(window: Duration) -> Self {
        Self {
            window,
            last_esc: None,
        }
    }

    /// Clear any pending first-Esc timestamp.
    pub fn reset(&mut self) {
        self.last_esc = None;
    }

    /// Record a key-down event. Returns `true` when two consecutive non-injected
    /// `VK_ESCAPE` presses occur within `self.window`.
    pub fn record_key(&mut self, vk_code: u32, injected: bool, now: Instant) -> bool {
        if injected {
            return false;
        }
        if vk_code != VK_ESCAPE {
            self.last_esc = None;
            return false;
        }
        if let Some(prev) = self.last_esc
            && now.saturating_duration_since(prev) <= self.window
        {
            self.last_esc = None;
            return true;
        }
        self.last_esc = Some(now);
        false
    }

    /// Convenience helper for recording a real `VK_ESCAPE` press at `now`.
    pub fn record_esc(&mut self, now: Instant) -> bool {
        self.record_key(VK_ESCAPE, false, now)
    }
}

/// Active global double-Esc emergency stop listener.
///
/// Dropping this handle cleanly unhooks `WH_KEYBOARD_LL` and stops the hook thread.
pub struct GlobalEscStop {
    #[cfg(windows)]
    thread_id: u32,
    #[cfg(windows)]
    join: Option<std::thread::JoinHandle<()>>,
    #[cfg(not(windows))]
    _tx: watch::Sender<bool>,
}

impl GlobalEscStop {
    /// Start listening globally for double-Esc.
    ///
    /// The returned `watch::Receiver<bool>` starts at `false` and transitions to
    /// `true` when the user double-presses physical Escape within 750ms.
    pub fn start() -> Result<(Self, watch::Receiver<bool>)> {
        #[cfg(windows)]
        {
            win_impl::start()
        }
        #[cfg(not(windows))]
        {
            let (tx, rx) = watch::channel(false);
            Ok((Self { _tx: tx }, rx))
        }
    }
}

#[cfg(windows)]
impl Drop for GlobalEscStop {
    fn drop(&mut self) {
        win_impl::stop(self.thread_id, self.join.take());
    }
}

#[cfg(windows)]
mod win_impl {
    use std::{
        cell::RefCell,
        ptr,
        sync::mpsc,
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    use anyhow::{Context, Result, anyhow};
    use tokio::sync::watch;
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
            LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, MSG, PM_NOREMOVE, PeekMessageW,
            PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
            WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    };

    use super::{DoubleEscDetector, GlobalEscStop, VK_ESCAPE};

    struct HookState {
        detector: DoubleEscDetector,
        esc_is_down: bool,
        tx: watch::Sender<bool>,
    }

    thread_local! {
        // WH_KEYBOARD_LL callbacks always execute on the thread that installed the hook.
        static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn keyboard_proc(
        ncode: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if ncode == HC_ACTION as i32 && lparam != 0 {
            let msg = wparam as u32;
            // SAFETY: Windows guarantees `lparam` points to a valid `KBDLLHOOKSTRUCT`
            // when `ncode == HC_ACTION` for `WH_KEYBOARD_LL`.
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let injected = (kb.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED)) != 0;

            if !injected {
                HOOK_STATE.with(|slot| {
                    if let Ok(mut guard) = slot.try_borrow_mut()
                        && let Some(state) = guard.as_mut()
                    {
                        match msg {
                            WM_KEYUP | WM_SYSKEYUP => {
                                if kb.vkCode == VK_ESCAPE {
                                    state.esc_is_down = false;
                                }
                            }
                            WM_KEYDOWN | WM_SYSKEYDOWN => {
                                if kb.vkCode == VK_ESCAPE {
                                    // Ignore OS key-repeat while Escape is held down.
                                    if !state.esc_is_down {
                                        state.esc_is_down = true;
                                        if state.detector.record_key(
                                            kb.vkCode,
                                            false,
                                            Instant::now(),
                                        ) {
                                            let _ = state.tx.send(true);
                                        }
                                    }
                                } else {
                                    state.detector.reset();
                                }
                            }
                            _ => {}
                        }
                    }
                });
            }
        }
        // Always forward the event; never block or consume user input.
        unsafe { CallNextHookEx(ptr::null_mut(), ncode, wparam, lparam) }
    }

    pub(super) fn start() -> Result<(GlobalEscStop, watch::Receiver<bool>)> {
        let (watch_tx, watch_rx) = watch::channel(false);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32>>(1);

        let join = thread::Builder::new()
            .name("freefall-esc-hook".into())
            .spawn(move || {
                // SAFETY: Win32 thread-local message queue and low-level hook lifecycle.
                unsafe {
                    let tid = GetCurrentThreadId();
                    // Force Windows to create the thread's message queue before signalling ready
                    // so PostThreadMessageW(WM_QUIT) from an immediate Drop cannot race.
                    let mut msg = std::mem::zeroed::<MSG>();
                    PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);

                    HOOK_STATE.with(|slot| {
                        *slot.borrow_mut() = Some(HookState {
                            detector: DoubleEscDetector::new(),
                            esc_is_down: false,
                            tx: watch_tx,
                        });
                    });

                    let hook: HHOOK =
                        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), ptr::null_mut(), 0);
                    if hook.is_null() {
                        let err = std::io::Error::last_os_error();
                        HOOK_STATE.with(|slot| *slot.borrow_mut() = None);
                        let _ = ready_tx
                            .send(Err(anyhow!("SetWindowsHookExW(WH_KEYBOARD_LL) failed: {err}")));
                        return;
                    }

                    let _ = ready_tx.send(Ok(tid));

                    // Pump messages until WM_QUIT (returns 0) or error (returns -1).
                    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    let _ = UnhookWindowsHookEx(hook);
                    HOOK_STATE.with(|slot| *slot.borrow_mut() = None);
                }
            })
            .context("Failed to spawn Windows Esc hook thread")?;

        let thread_id = ready_rx
            .recv_timeout(Duration::from_secs(3))
            .context("Timed out waiting for Windows Esc hook startup")??;

        Ok((
            GlobalEscStop {
                thread_id,
                join: Some(join),
            },
            watch_rx,
        ))
    }

    pub(super) fn stop(thread_id: u32, join: Option<JoinHandle<()>>) {
        if thread_id != 0 {
            // SAFETY: posts WM_QUIT to our dedicated hook thread's message queue.
            unsafe {
                for _ in 0..5 {
                    if PostThreadMessageW(thread_id, WM_QUIT, 0, 0) != 0 {
                        break;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
        }
        if let Some(handle) = join
            && handle.thread().id() != thread::current().id()
        {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_on_two_physical_escapes_within_750ms_and_resets() {
        let mut detector = DoubleEscDetector::new();
        let t0 = Instant::now();

        assert!(!detector.record_esc(t0));
        assert!(detector.record_esc(t0 + Duration::from_millis(300)));
        // Third press starts a fresh sequence rather than double-firing immediately.
        assert!(!detector.record_esc(t0 + Duration::from_millis(450)));
        assert!(detector.record_esc(t0 + Duration::from_millis(750)));
    }

    #[test]
    fn exact_boundary_and_timeout_window() {
        let mut detector = DoubleEscDetector::new();
        let t0 = Instant::now();

        assert!(!detector.record_esc(t0));
        // 751ms exceeds the 750ms window -> does not trigger, becomes the new first press.
        assert!(!detector.record_esc(t0 + Duration::from_millis(751)));
        // Exactly 750ms after the second press -> triggers.
        assert!(detector.record_esc(t0 + Duration::from_millis(1501)));
    }

    #[test]
    fn ignores_injected_keys_and_resets_on_other_physical_keys() {
        let mut detector = DoubleEscDetector::new();
        let t0 = Instant::now();

        // Injected Esc never counts or triggers.
        assert!(!detector.record_key(VK_ESCAPE, true, t0));
        assert!(!detector.record_key(VK_ESCAPE, true, t0 + Duration::from_millis(100)));

        // Physical Esc followed by injected Esc does not trigger, nor clear the physical Esc.
        assert!(!detector.record_key(VK_ESCAPE, false, t0 + Duration::from_millis(200)));
        assert!(!detector.record_key(VK_ESCAPE, true, t0 + Duration::from_millis(300)));
        assert!(detector.record_key(VK_ESCAPE, false, t0 + Duration::from_millis(400)));

        // Intervening physical non-Esc key resets the sequence.
        assert!(!detector.record_key(VK_ESCAPE, false, t0 + Duration::from_millis(1000)));
        assert!(!detector.record_key(0x41 /* 'A' */, false, t0 + Duration::from_millis(1100)));
        assert!(!detector.record_key(VK_ESCAPE, false, t0 + Duration::from_millis(1200)));
    }

    #[test]
    fn global_esc_stop_starts_and_drops_cleanly() -> Result<()> {
        for _ in 0..3 {
            let (guard, rx) = GlobalEscStop::start()?;
            assert!(!*rx.borrow());
            drop(guard);
        }
        Ok(())
    }
}
