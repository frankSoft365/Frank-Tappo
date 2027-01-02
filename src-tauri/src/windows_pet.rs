use tauri::{PhysicalPosition, PhysicalSize};

#[cfg(target_os = "windows")]
pub use native::{
    apply_canvas, begin_drag, dismiss_context_menu, finish_context_menu_activation, hide_overlay,
    install, is_region_hidden, place_overlay, right_button_down, show_overlay, PetFrame,
};

/// The clip the overlay must carry right now. While the pet is hidden that is an
/// empty region whatever the canvas asked for: the window stays visible so its
/// taskbar button survives, so hiding has to be expressed as a clip. Otherwise the
/// desired rect stands, and `None` means the whole window (during drags).
fn effective_region(
    hidden: bool,
    desired: Option<(i32, i32, i32, i32)>,
) -> Option<(i32, i32, i32, i32)> {
    if hidden {
        Some((0, 0, 0, 0))
    } else {
        desired
    }
}

/// Integer window-relative region that fully encloses the fractional pet rect.
fn region_for(
    position: PhysicalPosition<f64>,
    size: PhysicalSize<f64>,
    origin: PhysicalPosition<i32>,
) -> (i32, i32, i32, i32) {
    let left = (position.x + 1e-9).floor() as i32 - origin.x;
    let top = (position.y + 1e-9).floor() as i32 - origin.y;
    let right = (position.x + size.width - 1e-9).ceil() as i32 - origin.x;
    let bottom = (position.y + size.height - 1e-9).ceil() as i32 - origin.y;
    let width = (right - left).max(1);
    let height = (bottom - top).max(1);
    (left, top, left + width, top + height)
}

#[cfg(target_os = "windows")]
mod native {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize, WebviewWindow};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, DeleteObject, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME,
            RDW_INVALIDATE, RDW_UPDATENOW, RGN_OR, RedrawWindow, SetWindowRgn,
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                EVENT_SYSTEM_FOREGROUND, EndMenu, GWL_EXSTYLE, GWL_STYLE, GetClassNameW,
                GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
                GetWindowThreadProcessId, IsWindow, IsWindowVisible, KillTimer, MA_ACTIVATE,
                MA_NOACTIVATE, PostMessageW, SC_MINIMIZE, SW_HIDE, SetForegroundWindow,
                SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, STYLESTRUCT,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                SWP_SHOWWINDOW, WINEVENT_OUTOFCONTEXT, WM_ACTIVATE, WM_APP, WM_MOUSEACTIVATE,
                WM_NCACTIVATE, WM_NCDESTROY, WM_NCPAINT, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN,
                WM_SHOWWINDOW, WM_STYLECHANGING, WM_SYSCOMMAND, WM_TIMER, WS_CAPTION,
                WS_EX_NOACTIVATE,
            },
        },
    };

    use super::{effective_region, region_for};

    const SUBCLASS_ID: usize = 0x46545044;
    const PET_SUBCLASS_DATA: usize = 1;
    const REFRESH_FRAME: u32 = WM_APP + 1;
    const RESTORE_FOCUS: u32 = WM_APP + 2;
    const DISMISS_CONTEXT_MENU: u32 = WM_APP + 3;
    const FINISH_CONTEXT_MENU: u32 = WM_APP + 4;
    const MENU_FOCUS_TIMER: usize = 0x46544D31;
    static REGION: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);
    /// Set while "hide pet" clips the overlay away. The window keeps WS_VISIBLE so
    /// its taskbar button survives, and `REGION` keeps the sprite rect untouched so
    /// unhide can put it back.
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    static PET_HWND: AtomicIsize = AtomicIsize::new(0);
    static LAST_FOREGROUND: AtomicIsize = AtomicIsize::new(0);
    static FG_HOOK: AtomicIsize = AtomicIsize::new(0);
    static RIGHT_CLICK_ACTIVATION: AtomicBool = AtomicBool::new(false);
    static DEFERRED_RIGHT_BOUNCE: AtomicBool = AtomicBool::new(false);

    /// The pet's painted rectangle in physical screen coordinates. The overlay
    /// window itself never moves; only the clip region defined by this rect
    /// changes.
    pub struct PetFrame {
        pub position: PhysicalPosition<f64>,
        pub size: PhysicalSize<f64>,
    }

    pub fn place_overlay(
        window: &WebviewWindow,
        area: PhysicalRect<i32, u32>,
    ) -> Result<(), String> {
        let hwnd = window.hwnd().map_err(|error| error.to_string())?.0;
        if unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                area.position.x,
                area.position.y,
                area.size.width as i32,
                area.size.height as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }

    /// Hiding clips the overlay away rather than calling `SW_HIDE`: that clears
    /// WS_VISIBLE, and the shell drops the taskbar button along with it, so the
    /// button the user asked for would vanish every time the pet is hidden. An
    /// empty region paints nothing and hit-tests nothing, and the window stays
    /// visible so its button stays.
    pub fn hide_overlay(window: &WebviewWindow) -> Result<(), String> {
        let Some(hwnd) = guarded_region_window(window) else {
            unsafe { ShowWindow(window.hwnd().map_err(|error| error.to_string())?.0, SW_HIDE) };
            return Ok(());
        };
        // A never-shown overlay has no button to keep, so hide means visible-and-
        // clipped here: the non-activating show first, then the empty clip.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
        HIDDEN.store(true, Ordering::Relaxed);
        crate::log_line(&format!(
            "[region] pet hidden: clip=empty window_stays_visible=true sprite_rect={:?}",
            *REGION.lock().unwrap()
        ));
        sync_region(hwnd, *REGION.lock().unwrap())
    }

    /// Show the overlay without activating it. tao's `show()` maps to SW_SHOW,
    /// which activates even a WS_EX_NOACTIVATE window and would yank foreground
    /// away from the user's app at startup and on every unhide.
    pub fn show_overlay(window: &WebviewWindow) -> Result<(), String> {
        let Some(hwnd) = guarded_region_window(window) else {
            if unsafe {
                SetWindowPos(
                    window.hwnd().map_err(|error| error.to_string())?.0,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error().to_string());
            }
            return Ok(());
        };
        HIDDEN.store(false, Ordering::Relaxed);
        if unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        // The overlay never lost WS_VISIBLE, so Windows sends no WM_SHOWWINDOW and
        // the frame refresh that path used to trigger never runs: re-open the clip
        // and repaint here, or the pet stays clipped away behind an empty region.
        crate::log_line("[region] pet shown: restoring the sprite clip");
        sync_region(hwnd, *REGION.lock().unwrap())?;
        unsafe {
            RedrawWindow(
                hwnd,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
        Ok(())
    }

    /// The shell calls SetForegroundWindow when a forced taskbar button is
    /// clicked, and programmatic activation ignores WS_EX_NOACTIVATE. Track the
    /// last real foreground window so WM_ACTIVATE can hand the foreground back.
    fn install_focus_guard() {
        if FG_HOOK.load(Ordering::Relaxed) != 0 {
            return;
        }
        // Seed with the window that owns the foreground right now: startup can
        // precede the first delivered event, and hidden windows (our own
        // pre-created settings window) must never become the bounce target.
        let current = unsafe { GetForegroundWindow() };
        if !current.is_null()
            && unsafe { IsWindowVisible(current) } != 0
            && !unsafe { is_shell_surface(current) }
        {
            LAST_FOREGROUND.store(current as isize, Ordering::Relaxed);
        }
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(focus_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        FG_HOOK.store(hook as isize, Ordering::Relaxed);
    }

    unsafe extern "system" fn focus_event(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if !hwnd.is_null()
            && hwnd as isize != PET_HWND.load(Ordering::Relaxed)
            && unsafe { IsWindowVisible(hwnd) } != 0
            && !unsafe { is_shell_surface(hwnd) }
        {
            LAST_FOREGROUND.store(hwnd as isize, Ordering::Relaxed);
        }
    }

    /// True when the current foreground window lives on this very thread, i.e.
    /// our own settings window. Windows cannot satisfy a same-queue activation
    /// request for a non-activatable overlay and would swallow the press.
    fn foreground_shares_our_thread() -> bool {
        let fg = unsafe { GetForegroundWindow() };
        !fg.is_null()
            && fg as isize != PET_HWND.load(Ordering::Relaxed)
            && unsafe { GetWindowThreadProcessId(fg, std::ptr::null_mut()) }
                == unsafe { GetCurrentThreadId() }
    }

    /// The taskbar and desktop are never sensible bounce targets: a taskbar
    /// click can foreground the shell itself before the switch, and bouncing
    /// there would drop the user's app instead of restoring it.
    unsafe fn is_shell_surface(hwnd: HWND) -> bool {
        let mut class = [0u16; 32];
        let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
        if len <= 0 {
            return false;
        }
        matches!(
            String::from_utf16_lossy(&class[..len as usize]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
        )
    }

    fn bounce_foreground(hwnd: HWND) {
        let previous = LAST_FOREGROUND.load(Ordering::Relaxed);
        let target = previous as HWND;
        if previous == 0
            || previous == hwnd as isize
            || unsafe { IsWindow(target) } == 0
            || unsafe { IsWindowVisible(target) } == 0
            || unsafe { is_shell_surface(target) }
        {
            crate::log_line(&format!(
                "[focus] activate prev={previous:#x} no-valid-target"
            ));
            return;
        }
        let bounced = unsafe { SetForegroundWindow(target) } != 0;
        crate::log_line(&format!("[focus] activate prev={previous:#x} bounced={bounced}"));
    }

    fn bounce_if_pet_foreground(hwnd: HWND) {
        if unsafe { GetForegroundWindow() } == hwnd {
            bounce_foreground(hwnd);
        }
    }

    pub fn dismiss_context_menu() {
        let hwnd = PET_HWND.load(Ordering::Acquire) as HWND;
        if !hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0 {
            unsafe { PostMessageW(hwnd, DISMISS_CONTEXT_MENU, 0, 0) };
        }
    }

    pub fn finish_context_menu_activation() {
        let hwnd = PET_HWND.load(Ordering::Acquire) as HWND;
        if !hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0 {
            unsafe { PostMessageW(hwnd, FINISH_CONTEXT_MENU, 0, 0) };
        }
    }

    pub fn right_button_down() -> bool {
        unsafe { (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0 }
    }

    /// Only the installed pet overlay is region-managed: the settings webview (and
    /// a webview in a unit test) has no sprite to reveal, so hiding it must stay on
    /// the plain `SW_HIDE` path instead of leaving a live, click-catching window.
    fn guarded_region_window(window: &WebviewWindow) -> Option<HWND> {
        let hwnd = window.hwnd().ok()?.0;
        let pet = PET_HWND.load(Ordering::Relaxed);
        (pet != 0 && hwnd as isize == pet && unsafe { IsWindow(hwnd) } != 0).then_some(hwnd)
    }

    /// Push the clip the overlay should carry: the sprite rect while the pet is
    /// shown, an empty one while it is hidden.
    fn sync_region(hwnd: HWND, clip: Option<(i32, i32, i32, i32)>) -> Result<(), String> {
        set_occlusion_safe_region(hwnd, effective_region(HIDDEN.load(Ordering::Relaxed), clip))
    }

    /// True while "hide pet" clips the overlay away instead of hiding the window, so
    /// the taskbar button survives. The window is WS_VISIBLE in that state, which
    /// makes `is_visible()` unusable as the pet's visibility.
    pub fn is_region_hidden() -> bool {
        HIDDEN.load(Ordering::Relaxed)
    }

    /// Chromium's native window occlusion tracker (NativeWindowOcclusionTrackerWin)
    /// counts a visible window as an opaque occluder whenever its clip region is a
    /// plain rectangle, per-pixel transparency notwithstanding; a fully covered
    /// Chromium window (Qoder, Chrome, Electron apps) then stops compositing while
    /// its process stays responsive. The tracker skips windows whose region is
    /// complex, so every clip is combined with two 2x2 markers just outside the
    /// window bounds: never painted, never hit-tested, but together they keep
    /// GetWindowRgnBox reporting COMPLEXREGION even while the pet is hidden and
    /// the clip itself is empty (an empty clip plus a single marker unions down to
    /// one plain rect, which the tracker treats as a full occluder again).
    /// `clip` None means the full window (during drags).
    fn set_occlusion_safe_region(
        hwnd: HWND,
        clip: Option<(i32, i32, i32, i32)>,
    ) -> Result<(), String> {
        let mut client = RECT::default();
        if unsafe { GetClientRect(hwnd, &mut client) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let (left, top, right, bottom) = clip.unwrap_or((0, 0, client.right, client.bottom));
        let region = unsafe { CreateRectRgn(left, top, right, bottom) };
        if region.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let marker_a = unsafe { CreateRectRgn(client.right + 2, 2, client.right + 4, 4) };
        let marker_b = unsafe { CreateRectRgn(client.right + 2, 6, client.right + 4, 8) };
        if marker_a.is_null() || marker_b.is_null() {
            unsafe {
                DeleteObject(region);
                if !marker_a.is_null() {
                    DeleteObject(marker_a);
                }
                if !marker_b.is_null() {
                    DeleteObject(marker_b);
                }
            }
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut combined = unsafe { CombineRgn(region, region, marker_a, RGN_OR) };
        if combined != 0 {
            combined = unsafe { CombineRgn(region, region, marker_b, RGN_OR) };
        }
        unsafe {
            DeleteObject(marker_a);
            DeleteObject(marker_b);
        }
        if combined == 0 {
            unsafe { DeleteObject(region) };
            return Err(std::io::Error::last_os_error().to_string());
        }
        // SetWindowRgn transfers ownership on success and clips painting as well
        // as hit testing.
        if unsafe { SetWindowRgn(hwnd, region, 1) } == 0 {
            unsafe { DeleteObject(region) };
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }

    /// Lift the clip region while the pet travels under pointer capture and the
    /// window is not moving; the full frame keeps painting so the sprite is
    /// never cut off mid-drag. The region is re-applied on drag end.
    pub fn begin_drag(window: &WebviewWindow) -> Result<(), String> {
        let Some(hwnd) = guarded_region_window(window) else {
            return Ok(());
        };
        *REGION.lock().unwrap() = None;
        sync_region(hwnd, None)
    }

    pub fn apply_canvas(window: &WebviewWindow, frame: PetFrame) -> Result<(), String> {
        let Some(hwnd) = guarded_region_window(window) else {
            return Ok(());
        };
        let mut current = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut current) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let origin = PhysicalPosition::new(current.left, current.top);
        let (left, top, right, bottom) = region_for(frame.position, frame.size, origin);
        let mut region = REGION.lock().unwrap();
        if *region != Some((left, top, right, bottom)) {
            *region = Some((left, top, right, bottom));
            crate::log_line(&format!(
                "[region] clip=({left},{top})-({right},{bottom}) frame=({},{},{},{}) hidden={}",
                frame.position.x,
                frame.position.y,
                frame.size.width,
                frame.size.height,
                HIDDEN.load(Ordering::Relaxed)
            ));
            sync_region(hwnd, Some((left, top, right, bottom)))?;
        }
        Ok(())
    }

    pub fn install(window: &WebviewWindow, pet: bool) -> tauri::Result<()> {
        let hwnd = window.hwnd()?.0;
        let data = if pet { PET_SUBCLASS_DATA } else { 0 };
        if unsafe { SetWindowSubclass(hwnd, Some(window_proc), SUBCLASS_ID, data) } == 0 {
            return Err(std::io::Error::other("failed to install native window subclass").into());
        }
        suppress_native_caption(window)?;
        if pet {
            PET_HWND.store(hwnd as isize, Ordering::Relaxed);
            install_focus_guard();
            // The overlay is a canvas, not an app window: it must never take
            // foreground, so taskbar clicks and pet clicks leave the user's
            // focused window (and the taskbar's active indicator) untouched.
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE as isize);
            }
            // The subclass is what turns this HWND into the overlay, so the clip it
            // should carry is asserted here: an overlay that appears while the pet is
            // hidden starts clipped away rather than live across the whole screen.
            if let Err(error) = sync_region(hwnd, *REGION.lock().unwrap()) {
                crate::log_line(&format!("[region] install clip failed: {error}"));
            }
        }
        Ok(())
    }

    /// tao keeps WS_CAPTION on undecorated windows, and Windows paints the full
    /// native title bar into the window surface whenever the non-client state is
    /// refreshed. With a transparent webview that title bar shows through as a
    /// stray menu strip. The style is rewritten (caption included) on every tao
    /// window-flag change, so it is stripped both here and in WM_STYLECHANGING.
    pub fn suppress_native_caption(window: &WebviewWindow) -> tauri::Result<()> {
        let hwnd = window.hwnd()?.0;
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            if style & (WS_CAPTION as isize) != 0 {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_CAPTION as isize));
            }
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            // Creation may paint the caption before the subclass exists; the
            // pixels stay baked in the surface below the transparent webview, so
            // force a full frame erase once the style is clean.
            RedrawWindow(
                hwnd,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
        Ok(())
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        subclass_id: usize,
        data: usize,
    ) -> LRESULT {
        if message == WM_NCDESTROY {
            *REGION.lock().unwrap() = None;
            HIDDEN.store(false, Ordering::Relaxed);
            PET_HWND.store(0, Ordering::Relaxed);
            RIGHT_CLICK_ACTIVATION.store(false, Ordering::Relaxed);
            DEFERRED_RIGHT_BOUNCE.store(false, Ordering::Relaxed);
            unsafe { KillTimer(hwnd, MENU_FOCUS_TIMER) };
            let hook = FG_HOOK.swap(0, Ordering::Relaxed);
            if hook != 0 {
                unsafe { UnhookWinEvent(hook as HWINEVENTHOOK) };
            }
            unsafe { RemoveWindowSubclass(hwnd, Some(window_proc), subclass_id) };
        }
        // The OBS taskbar option gives the pet a taskbar button purely so window
        // pickers can list it; swallow the minimize command so clicking the
        // button never hides the pet.
        if data == PET_SUBCLASS_DATA
            && message == WM_SYSCOMMAND
            && (wparam & 0xFFF0) == SC_MINIMIZE as usize
        {
            return 0;
        }
        if message == WM_NCPAINT {
            return 0;
        }
        // DefWindowProc repaints the native title bar on every non-client
        // activation because tao keeps WS_CAPTION in the window style; swallow
        // the message (TRUE = non-client area handled) without chaining. tao
        // only tracks active state from this message, which nothing uses here.
        if message == WM_NCACTIVATE {
            return 1;
        }
        // The DWM caches the native frame built before WS_CAPTION was stripped,
        // and only rebuilds it once the window is visible. Redraw the frame right
        // after every show; posting defers the redraw past ShowWindow so the
        // window is visible when it runs.
        if message == WM_SHOWWINDOW && wparam != 0 {
            unsafe { PostMessageW(hwnd, REFRESH_FRAME, 0, 0) };
        }
        if message == REFRESH_FRAME {
            unsafe {
                RedrawWindow(
                    hwnd,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
                );
            }
            return 0;
        }
        // Clicks on the pet can still drag it, but never activate the overlay.
        // Exception: when the foreground window shares our thread (the settings
        // window is open), Windows cannot complete the no-activate path and
        // drops the press before the webview sees it; letting the overlay
        // activate for that one case keeps the pointerdown alive, and the
        // deferred WM_ACTIVATE bounce below hands the foreground straight back.
        // A right click opens the native tray menu, which needs the overlay to
        // stay foreground until the menu closes, so its bounce is deferred.
        if message == WM_MOUSEACTIVATE && data == PET_SUBCLASS_DATA {
            let click_message = ((lparam as usize >> 16) & 0xFFFF) as u32;
            let right_click = matches!(click_message, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK);
            if right_click {
                if unsafe { GetForegroundWindow() } != hwnd {
                    RIGHT_CLICK_ACTIVATION.store(true, Ordering::Release);
                }
            } else {
                RIGHT_CLICK_ACTIVATION.store(false, Ordering::Release);
            }
            return if foreground_shares_our_thread() {
                MA_ACTIVATE as LRESULT
            } else {
                MA_NOACTIVATE as LRESULT
            };
        }
        // A taskbar click activates through the shell's SetForegroundWindow,
        // which ignores WS_EX_NOACTIVATE; bounce the foreground straight back
        // so the pet never stays focused instead of the user's app. Same-thread
        // clicks activate the overlay too (see above) and are bounced the same
        // way. The bounce is posted, never synchronous: SetForegroundWindow
        // inside WM_ACTIVATE cancels the mouse press that asked for the
        // activation. Right-click menu activation keeps the foreground until
        // the menu closes so outside clicks dismiss it normally.
        if message == WM_ACTIVATE && data == PET_SUBCLASS_DATA && (wparam & 0xFFFF) != 0 {
            let right_click = RIGHT_CLICK_ACTIVATION.swap(false, Ordering::AcqRel);
            if right_click
                || DEFERRED_RIGHT_BOUNCE.load(Ordering::Acquire)
                || crate::pet_context_menu_is_open()
            {
                DEFERRED_RIGHT_BOUNCE.store(true, Ordering::Release);
                unsafe { SetTimer(hwnd, MENU_FOCUS_TIMER, 1500, None) };
            } else {
                DEFERRED_RIGHT_BOUNCE.store(false, Ordering::Release);
                unsafe { KillTimer(hwnd, MENU_FOCUS_TIMER) };
                unsafe { PostMessageW(hwnd, RESTORE_FOCUS, 0, 0) };
            }
        }
        if message == RESTORE_FOCUS && data == PET_SUBCLASS_DATA {
            bounce_foreground(hwnd);
            return 0;
        }
        if message == FINISH_CONTEXT_MENU && data == PET_SUBCLASS_DATA {
            RIGHT_CLICK_ACTIVATION.store(false, Ordering::Release);
            unsafe { KillTimer(hwnd, MENU_FOCUS_TIMER) };
            if DEFERRED_RIGHT_BOUNCE.swap(false, Ordering::AcqRel) {
                bounce_if_pet_foreground(hwnd);
            }
            return 0;
        }
        if message == DISMISS_CONTEXT_MENU && data == PET_SUBCLASS_DATA {
            unsafe { EndMenu() };
            return 0;
        }
        if message == WM_TIMER && wparam == MENU_FOCUS_TIMER && data == PET_SUBCLASS_DATA {
            if DEFERRED_RIGHT_BOUNCE.load(Ordering::Acquire)
                && !crate::pet_context_menu_is_open()
            {
                DEFERRED_RIGHT_BOUNCE.store(false, Ordering::Release);
                unsafe { KillTimer(hwnd, MENU_FOCUS_TIMER) };
                bounce_if_pet_foreground(hwnd);
            }
            return 0;
        }
        if message == WM_STYLECHANGING && lparam != 0 {
            let change = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
            if wparam as i32 == GWL_STYLE {
                change.styleNew &= !(WS_CAPTION as u32);
            } else if wparam as i32 == GWL_EXSTYLE && data == PET_SUBCLASS_DATA {
                // tao rewrites the extended style on flag changes; re-assert.
                change.styleNew |= WS_EX_NOACTIVATE;
            }
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_the_pet_empties_the_clip_without_dropping_the_sprite_rect() {
        let sprite = Some((120, 90, 420, 490));
        assert_eq!(
            effective_region(true, sprite),
            Some((0, 0, 0, 0)),
            "a hidden pet clips away every pixel instead of hiding the window"
        );
        assert_eq!(
            effective_region(false, sprite),
            sprite,
            "unhiding restores the sprite clip the canvas last asked for"
        );
        assert_eq!(
            effective_region(true, None),
            Some((0, 0, 0, 0)),
            "a drag lifted while hidden must not reopen the full window"
        );
        assert_eq!(
            effective_region(false, None),
            None,
            "a drag lifted while shown keeps the whole window painting"
        );
    }

    #[test]
    fn region_encloses_fractional_pet_rects_within_one_pixel() {
        for factor in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            for origin in [(0, 0), (-2560, -1440), (3840, 240)] {
                let origin = PhysicalPosition::from(origin);
                for percent in 60..=150 {
                    let side = 392.0 * percent as f64 / 250.0 * factor;
                    for sub in [0.0, 0.111, 0.267, 0.5, 0.733, 0.999] {
                        let position = PhysicalPosition::new(
                            origin.x as f64 + 412.3 + sub,
                            origin.y as f64 + 611.7 + sub,
                        );
                        let (left, top, right, bottom) =
                            region_for(position, PhysicalSize::new(side, side), origin);
                        let rel_x = position.x - origin.x as f64;
                        let rel_y = position.y - origin.y as f64;
                        assert!(left as f64 <= rel_x + 1e-9);
                        assert!(top as f64 <= rel_y + 1e-9);
                        assert!(right as f64 >= rel_x + side - 1e-9);
                        assert!(bottom as f64 >= rel_y + side - 1e-9);
                        assert!((right - left) as f64 <= side + 2.0 + 1e-9);
                        assert!((bottom - top) as f64 <= side + 2.0 + 1e-9);
                        assert!(right - left >= 1 && bottom - top >= 1);
                    }
                }
            }
        }
    }

    #[test]
    fn region_stays_inside_the_window_for_interior_pets() {
        let origin = PhysicalPosition::new(1920, 40);
        for percent in 60..=150 {
            for sub in [0.0, 0.333, 0.999] {
                let side = 392.0 * percent as f64 / 250.0 * 1.5;
                let position = PhysicalPosition::new(
                    origin.x as f64 + 300.0 + sub,
                    origin.y as f64 + 200.0 + sub,
                );
                let (left, top, right, bottom) =
                    region_for(position, PhysicalSize::new(side, side), origin);
                assert!(left >= 0 && top >= 0);
                assert!(left <= 301 && top <= 201);
                assert!(right as f64 >= 300.0 + side - 1e-9);
                assert!(bottom as f64 >= 200.0 + side - 1e-9);
            }
        }
    }
}
