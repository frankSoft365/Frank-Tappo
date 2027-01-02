mod autostart;
mod input;
mod permissions;
mod settings;
mod user_skins;
#[cfg(target_os = "windows")]
mod file_dialog;
#[cfg(target_os = "windows")]
mod elevation;
#[cfg(any(target_os = "windows", test))]
mod windows_pet;

use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition,
    PhysicalRect, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, ShortcutState};
use user_skins::{
    create_user_skin, delete_user_skin_dir, inspect_user_skin_package, list_user_skins,
    read_dropped_package, rename_user_skin,
};

static LISTENER_STARTED: AtomicBool = AtomicBool::new(false);
static PET_CONTEXT_MENU_OPEN: AtomicBool = AtomicBool::new(false);
static PET_CONTEXT_MENU_RIGHT_DOWNS: AtomicU64 = AtomicU64::new(0);
static PET_CONTEXT_MENU_SWALLOW_DOWNS: AtomicU64 = AtomicU64::new(0);

const PET_BASE_WIDTH: f64 = 392.0;
const PET_BASE_HEIGHT: f64 = 392.0;
const PET_MARGIN: f64 = 24.0;

#[derive(Default)]
struct AppState {
    drag: Mutex<Option<PetDrag>>,
    scale_anchor: Mutex<Option<ScaleAnchor>>,
    canvas: Mutex<Option<CanvasGeometry>>,
    windows_canvas: Mutex<Option<WindowsCanvasView>>,
}

#[derive(Clone, Copy, Serialize)]
struct WindowsCanvasView {
    scale: f64,
    offset: LogicalPosition<f64>,
    revision: u64,
}

#[derive(Clone, Copy)]
struct CanvasGeometry {
    scale: f64,
    // Read by the Windows drag anchoring only; macOS positions come from `scale` alone.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    offset: LogicalPosition<f64>,
}

#[derive(Clone, Copy)]
struct PetDrag {
    offset: LogicalPosition<f64>,
}

impl PetDrag {
    fn target(
        self,
        cursor: LogicalPosition<f64>,
        factor: f64,
    ) -> (PhysicalPosition<i32>, PhysicalPosition<f64>) {
        let cursor = cursor.to_physical::<f64>(factor);
        let position = PhysicalPosition::new(
            (cursor.x - self.offset.x * factor).round() as i32,
            (cursor.y - self.offset.y * factor).round() as i32,
        );
        (position, cursor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ScaleAlignment {
    Start,
    Center,
    End,
}

impl ScaleAlignment {
    fn ratio(self) -> f64 {
        match self {
            Self::Start => 0.0,
            Self::Center => 0.5,
            Self::End => 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct ScaleAnchor {
    point: PhysicalPosition<f64>,
    alignment: (ScaleAlignment, ScaleAlignment),
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    factor: f64,
}

struct SettingsState(Mutex<settings::Settings>);

#[derive(Default)]
struct LatencySamples(Mutex<Vec<u64>>);

#[derive(Serialize)]
struct PermissionStatus {
    accessibility: bool,
    input_monitoring: bool,
}

fn permission_status() -> PermissionStatus {
    PermissionStatus {
        accessibility: permissions::is_trusted(),
        input_monitoring: permissions::listen_access(),
    }
}

fn log_permission_status(status: &PermissionStatus) {
    static LAST: AtomicU8 = AtomicU8::new(255);
    let code = status.accessibility as u8 | ((status.input_monitoring as u8) << 1);
    if LAST.swap(code, Ordering::Relaxed) != code {
        log_line(&format!(
            "[permissions] accessibility={} input_monitoring={}",
            status.accessibility, status.input_monitoring
        ));
    }
}

fn ensure_input_listener(app: &AppHandle) {
    if !permissions::input_ready() || LISTENER_STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    log_line("[input] starting global listener");
    input::spawn_listener(app.clone());
}

#[tauri::command]
fn check_permissions(app: AppHandle) -> PermissionStatus {
    let status = permission_status();
    log_permission_status(&status);
    ensure_input_listener(&app);
    status
}

#[tauri::command]
fn request_input_monitoring(app: AppHandle) -> bool {
    let granted = permissions::request_listen_access();
    if granted {
        ensure_input_listener(&app);
    } else {
        permissions::open_input_monitoring_settings();
    }
    log_permission_status(&permission_status());
    granted
}

#[tauri::command]
fn report_latency(ms: u64, samples: tauri::State<LatencySamples>) {
    let mut values = samples.0.lock().unwrap();
    values.push(ms);
    if values.len() % 25 == 0 {
        let mut sorted = values.clone();
        sorted.sort_unstable();
        eprintln!(
            "[latency] samples={} min={}ms p50={}ms p95={}ms max={}ms",
            sorted.len(),
            sorted[0],
            sorted[sorted.len() / 2],
            sorted[sorted.len() * 95 / 100],
            sorted[sorted.len() - 1]
        );
    }
}

#[tauri::command]
fn get_settings(app: AppHandle) -> settings::SettingsView {
    let state = app.state::<SettingsState>();
    let guard = state.0.lock().unwrap();
    settings::view(&guard)
}

#[cfg(any(not(target_os = "macos"), test))]
fn resized_anchor(
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    new_size: PhysicalSize<u32>,
    area: PhysicalRect<i32, u32>,
    margin: i32,
    factor: f64,
    previous: Option<ScaleAnchor>,
) -> ScaleAnchor {
    use ScaleAlignment::{Center, End, Start};

    let previous = previous.filter(|anchor| {
        anchor.position == position && anchor.size == size && anchor.factor == factor
    });
    let left = area.position.x + margin;
    let right = area.position.x + area.size.width as i32 - margin;
    let top = area.position.y + margin;
    let bottom = area.position.y + area.size.height as i32;
    let alignment = if new_size == size {
        previous.map_or((Center, Center), |anchor| anchor.alignment)
    } else {
        (
            if new_size.width > size.width && (position.x - left).abs() <= 1 {
                Start
            } else if new_size.width > size.width
                && (position.x + size.width as i32 - right).abs() <= 1
            {
                End
            } else {
                Center
            },
            if (position.y + size.height as i32 - bottom).abs() <= 1 {
                End
            } else if new_size.height > size.height && (position.y - top).abs() <= 1 {
                Start
            } else {
                Center
            },
        )
    };
    let mut point = PhysicalPosition::new(
        position.x as f64 + size.width as f64 * alignment.0.ratio(),
        position.y as f64 + size.height as f64 * alignment.1.ratio(),
    );
    if let Some(anchor) = previous {
        // Preserve subpixel precision only while that axis keeps the same anchor policy.
        if anchor.alignment.0 == alignment.0 {
            point.x = anchor.point.x;
        }
        if anchor.alignment.1 == alignment.1 {
            point.y = anchor.point.y;
        }
    }
    let requested = PhysicalPosition::new(
        (point.x - new_size.width as f64 * alignment.0.ratio()).round() as i32,
        (point.y - new_size.height as f64 * alignment.1.ratio()).round() as i32,
    );
    let bounded = clamp_pet_position(requested, new_size, area, margin);
    if bounded.x != requested.x {
        point.x = bounded.x as f64 + new_size.width as f64 * alignment.0.ratio();
    }
    if bounded.y != requested.y {
        point.y = bounded.y as f64 + new_size.height as f64 * alignment.1.ratio();
    }
    ScaleAnchor {
        point,
        alignment,
        position: bounded,
        size: new_size,
        factor,
    }
}

fn clamp_pet_position(
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    area: PhysicalRect<i32, u32>,
    margin: i32,
) -> PhysicalPosition<i32> {
    let min_x = area.position.x + margin;
    let min_y = area.position.y + margin;
    let max_x = (area.position.x + area.size.width as i32 - margin - size.width as i32).max(min_x);
    let max_y = (area.position.y + area.size.height as i32 - size.height as i32).max(min_y);
    PhysicalPosition::new(
        position.x.clamp(min_x, max_x),
        position.y.clamp(min_y, max_y),
    )
}

fn monitor_rect(
    monitor: &Monitor,
    factor: f64,
    rect: PhysicalRect<i32, u32>,
) -> PhysicalRect<i32, u32> {
    let ratio = if cfg!(target_os = "macos") {
        factor / monitor.scale_factor()
    } else {
        1.0
    };
    PhysicalRect {
        position: PhysicalPosition::new(
            (rect.position.x as f64 * ratio).round() as i32,
            (rect.position.y as f64 * ratio).round() as i32,
        ),
        size: PhysicalSize::new(
            (rect.size.width as f64 * ratio).round() as u32,
            (rect.size.height as f64 * ratio).round() as u32,
        ),
    }
}

fn pet_work_area(
    window: &WebviewWindow,
    factor: f64,
    monitor_point: PhysicalPosition<f64>,
) -> Result<(PhysicalRect<i32, u32>, i32), String> {
    let monitor = window
        .available_monitors()
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|monitor| {
            let rect = monitor_rect(
                monitor,
                factor,
                PhysicalRect {
                    position: *monitor.position(),
                    size: *monitor.size(),
                },
            );
            monitor_point.x >= rect.position.x as f64
                && monitor_point.x < rect.position.x as f64 + rect.size.width as f64
                && monitor_point.y >= rect.position.y as f64
                && monitor_point.y < rect.position.y as f64 + rect.size.height as f64
        });
    let monitor = match monitor {
        Some(monitor) => monitor,
        None => window
            .current_monitor()
            .map_err(|error| error.to_string())?
            .ok_or("no monitor available")?,
    };
    let area = monitor_rect(&monitor, factor, *monitor.work_area());
    let margin_factor = if cfg!(target_os = "macos") {
        factor
    } else {
        monitor.scale_factor()
    };
    Ok((area, (PET_MARGIN * margin_factor).round() as i32))
}

fn constrained_pet_position(
    window: &WebviewWindow,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    factor: f64,
    monitor_point: PhysicalPosition<f64>,
) -> Result<PhysicalPosition<i32>, String> {
    let (area, margin) = pet_work_area(window, factor, monitor_point)?;
    Ok(clamp_pet_position(position, size, area, margin))
}

#[cfg(not(target_os = "windows"))]
fn pet_window_size(window: &WebviewWindow) -> tauri::Result<PhysicalSize<u32>> {
    window.outer_size()
}

fn keep_pet_on_screen(window: &WebviewWindow) -> Result<(), String> {
    // The Windows pet lives in a fixed overlay window sized to the work area;
    // moving or resizing it would break every screen-space coordinate.
    #[cfg(target_os = "windows")]
    {
        let _ = window;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let position = window.outer_position().map_err(|error| error.to_string())?;
        let size = pet_window_size(window).map_err(|error| error.to_string())?;
        let factor = window.scale_factor().map_err(|error| error.to_string())?;
        let center = PhysicalPosition::new(
            position.x as f64 + size.width as f64 / 2.0,
            position.y as f64 + size.height as f64 / 2.0,
        );
        let bounded = constrained_pet_position(window, position, size, factor, center)?;
        if bounded != position {
            window
                .set_position(bounded)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

#[tauri::command]
async fn start_pet_drag(window: WebviewWindow, offset: LogicalPosition<f64>) -> Result<(), String> {
    // The Windows pet drags entirely in CSS inside the overlay window; moving
    // the window there would break the overlay geometry. Only macOS moves frames.
    if cfg!(target_os = "windows") {
        return Ok(());
    }
    if !offset.x.is_finite() || !offset.y.is_finite() {
        return Err("invalid drag offset".into());
    }
    if window
        .state::<SettingsState>()
        .0
        .lock()
        .unwrap()
        .drag_disabled
    {
        return Ok(());
    }
    let state = window.state::<AppState>();
    // The web view is pinned to the window frame's origin, not to the inset canvas rect,
    // so a CSS point is `scale` window points measured from the frame corner. Adding
    // CanvasGeometry.offset (the sub-point rounding of enclosing_frame) made every click
    // land ~1pt left of the cursor, and absolute positioning accumulated that drift.
    let offset = state.canvas.lock().unwrap().map_or(offset, |canvas| {
        LogicalPosition::new(offset.x * canvas.scale, offset.y * canvas.scale)
    });
    *state.drag.lock().unwrap() = Some(PetDrag { offset });
    *state.scale_anchor.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
fn drag_pet(window: WebviewWindow, cursor: LogicalPosition<f64>) -> Result<(), String> {
    if cfg!(target_os = "windows") {
        return Ok(());
    }
    let drag = *window.state::<AppState>().drag.lock().unwrap();
    let Some(drag) = drag else {
        return Ok(());
    };
    let factor = window.scale_factor().map_err(|error| error.to_string())?;
    let size = window.outer_size().map_err(|error| error.to_string())?;
    let (position, cursor) = drag.target(cursor, factor);
    let position = constrained_pet_position(&window, position, size, factor, cursor)?;
    window
        .set_position(position)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn end_pet_drag(window: WebviewWindow, cursor: Option<LogicalPosition<f64>>) -> Result<(), String> {
    if cfg!(target_os = "windows") {
        return Ok(());
    }
    let result = match cursor {
        Some(cursor) => drag_pet(window.clone(), cursor),
        None => Ok(()),
    };
    *window.state::<AppState>().drag.lock().unwrap() = None;
    result
}

/// Releases the clip region for pointer-captured dragging inside the overlay
/// window; the window itself never moves.
#[tauri::command]
fn begin_overlay_pet_drag(window: WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows_pet::begin_drag(&window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        Ok(())
    }
}

/// The overlay's CSS pixel is whatever the page rasterizes at, and WebView2
/// multiplies the monitor DPI by the Windows "make text bigger" setting into that
/// scale (140% text on a 150% display is a 2.1 page scale). The controller refuses
/// both a zoom and a rasterization override for a PerMonitorV2 host, so the page
/// reports its own devicePixelRatio and every region and clamp converts with it.
#[cfg(target_os = "windows")]
fn overlay_factor(window: &WebviewWindow) -> f64 {
    let bits = PAGE_DPR.load(Ordering::Relaxed);
    let reported = f64::from_bits(bits);
    if bits != 0 && reported.is_finite() && reported > 0.0 {
        reported
    } else {
        window.scale_factor().unwrap_or(1.0)
    }
}

/// Publishes an offset the page owns: clamps it inside the work area in the page's
/// own pixel grid, moves the clip region onto it, and broadcasts the canonical
/// geometry so the page can adopt it without waiting for a lost event.
#[cfg(target_os = "windows")]
fn commit_overlay_canvas(
    window: &WebviewWindow,
    scale: f64,
    offset: LogicalPosition<f64>,
) -> Result<WindowsCanvasView, String> {
    let factor = overlay_factor(window);
    let origin = window.outer_position().map_err(|error| error.to_string())?;
    let center = PhysicalPosition::new(
        origin.x as f64 + (offset.x + PET_BASE_WIDTH * scale / 2.0) * factor,
        origin.y as f64 + (offset.y + PET_BASE_HEIGHT * scale / 2.0) * factor,
    );
    let (area, _) = pet_work_area(window, factor, center)?;
    let footprint_x = PET_BASE_WIDTH * scale;
    let footprint_y = PET_BASE_HEIGHT * scale;
    let offset = LogicalPosition::new(
        offset.x.clamp(
            PET_MARGIN,
            (area.size.width as f64 / factor - footprint_x - PET_MARGIN).max(PET_MARGIN),
        ),
        offset.y.clamp(
            PET_MARGIN,
            (area.size.height as f64 / factor - footprint_y).max(PET_MARGIN),
        ),
    );
    *window.state::<AppState>().canvas.lock().unwrap() = Some(CanvasGeometry { scale, offset });
    let position = PhysicalPosition::new(
        origin.x as f64 + offset.x * factor,
        origin.y as f64 + offset.y * factor,
    );
    windows_pet::apply_canvas(
        window,
        windows_pet::PetFrame {
            position,
            size: LogicalSize::new(footprint_x, footprint_y).to_physical::<f64>(factor),
        },
    )?;
    emit_windows_canvas(window.app_handle(), window, scale, offset)
}

/// Re-clamps the CSS-reported pet offset, tightens the clip region back to the pet
/// and returns the canonical geometry so the page can adopt it without waiting for
/// the broadcast (a lost event used to leave the clip region and the painted sprite
/// on different rows, which hides the pet completely).
#[tauri::command]
fn end_overlay_pet_drag(
    window: WebviewWindow,
    offset: Option<LogicalPosition<f64>>,
) -> Result<Option<WindowsCanvasView>, String> {
    #[cfg(target_os = "windows")]
    {
        let Some(canvas) = *window.state::<AppState>().canvas.lock().unwrap() else {
            return Ok(None);
        };
        let offset = offset.unwrap_or(canvas.offset);
        if !offset.x.is_finite() || !offset.y.is_finite() {
            return Ok(None);
        }
        commit_overlay_canvas(&window, canvas.scale, offset).map(Some)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, offset);
        Ok(None)
    }
}

/// Records the page's real device pixel ratio and re-stacks the clip region onto the
/// sprite in that grid, so a text-size change or a monitor move cannot leave the pet
/// painting rows away from the region it is clipped to.
#[tauri::command]
fn set_overlay_page_scale(window: WebviewWindow, scale: f64) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("invalid page scale".into());
        }
        let bits = PAGE_DPR.swap(scale.to_bits(), Ordering::Relaxed);
        let reported = f64::from_bits(bits);
        let previous = if bits != 0 && reported.is_finite() && reported > 0.0 {
            reported
        } else {
            window.scale_factor().map_err(|error| error.to_string())?
        };
        if (previous - scale).abs() < 0.001 {
            return Ok(());
        }
        let Some(canvas) = *window.state::<AppState>().canvas.lock().unwrap() else {
            return Ok(());
        };
        let ratio = previous / scale;
        log_line(&format!(
            "[region] page scale {previous:.2} -> {scale:.2}, re-stacking the pet canvas"
        ));
        commit_overlay_canvas(
            &window,
            canvas.scale,
            LogicalPosition::new(canvas.offset.x * ratio, canvas.offset.y * ratio),
        )
        .map(|_| ())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, scale);
        Ok(())
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn resized_canvas(
    rect: PhysicalRect<f64, f64>,
    new_size: PhysicalSize<f64>,
    area: PhysicalRect<i32, u32>,
    margin: i32,
    factor: f64,
    previous: Option<ScaleAnchor>,
) -> (PhysicalRect<f64, f64>, ScaleAnchor) {
    use ScaleAlignment::{Center, End, Start};

    let left = (area.position.x + margin) as f64;
    let right = (area.position.x + area.size.width as i32 - margin) as f64;
    let top = (area.position.y + margin) as f64;
    let bottom = (area.position.y + area.size.height as i32) as f64;
    let same_size = (new_size.width - rect.size.width).abs() < 1e-7
        && (new_size.height - rect.size.height).abs() < 1e-7;
    // The enclosing native window can extend up to one logical point beyond the canvas.
    let tolerance = factor + 1e-7;
    let alignment = if same_size {
        previous.map_or((Center, Center), |anchor| anchor.alignment)
    } else {
        (
            if new_size.width > rect.size.width && (rect.position.x - left).abs() <= tolerance {
                Start
            } else if new_size.width > rect.size.width
                && (rect.position.x + rect.size.width - right).abs() <= tolerance
            {
                End
            } else {
                Center
            },
            if (rect.position.y + rect.size.height - bottom).abs() <= tolerance {
                End
            } else if new_size.height > rect.size.height
                && (rect.position.y - top).abs() <= tolerance
            {
                Start
            } else {
                Center
            },
        )
    };
    let mut point = PhysicalPosition::new(
        rect.position.x + rect.size.width * alignment.0.ratio(),
        rect.position.y + rect.size.height * alignment.1.ratio(),
    );
    if let Some(previous) = previous {
        if previous.alignment.0 == alignment.0 {
            point.x = previous.point.x;
        }
        if previous.alignment.1 == alignment.1 {
            point.y = previous.point.y;
        }
    }
    let requested = PhysicalPosition::new(
        point.x - new_size.width * alignment.0.ratio(),
        point.y - new_size.height * alignment.1.ratio(),
    );
    let position = PhysicalPosition::new(
        requested.x.clamp(left, (right - new_size.width).max(left)),
        requested.y.clamp(top, (bottom - new_size.height).max(top)),
    );
    if position.x != requested.x {
        point.x = position.x + new_size.width * alignment.0.ratio();
    }
    if position.y != requested.y {
        point.y = position.y + new_size.height * alignment.1.ratio();
    }
    (
        PhysicalRect {
            position,
            size: new_size,
        },
        ScaleAnchor {
            point,
            alignment,
            position: position.cast(),
            size: new_size.cast(),
            factor,
        },
    )
}

#[cfg(target_os = "macos")]
fn macos_pet_frame(
    rect: PhysicalRect<f64, f64>,
    factor: f64,
    desktop_height: f64,
) -> objc2_foundation::NSRect {
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let position = rect.position.to_logical::<f64>(factor);
    let size = rect.size.to_logical::<f64>(factor);
    NSRect::new(
        NSPoint::new(position.x, desktop_height - position.y - size.height),
        NSSize::new(size.width, size.height),
    )
}

#[cfg(target_os = "macos")]
fn enclosing_frame(rect: objc2_foundation::NSRect) -> objc2_foundation::NSRect {
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let x = (rect.origin.x + 1e-9).floor();
    let y = (rect.origin.y + 1e-9).floor();
    NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(
            (rect.origin.x + rect.size.width - 1e-9).ceil() - x,
            (rect.origin.y + rect.size.height - 1e-9).ceil() - y,
        ),
    )
}

#[cfg(target_os = "macos")]
fn prepare_pet_canvas(app: &AppHandle) -> tauri::Result<()> {
    use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    app.get_webview_window("main")
        .unwrap()
        .with_webview(|webview| {
            // Wry owns this view; only its native host scales, never its CSS viewport.
            let view = unsafe { &*webview.inner().cast::<NSView>() };
            view.setAutoresizingMask(NSAutoresizingMaskOptions::empty());
            view.setFrame(NSRect::new(
                NSPoint::ZERO,
                NSSize::new(PET_BASE_WIDTH, PET_BASE_HEIGHT),
            ));
            if let Some(host) = unsafe { view.superview() } {
                host.setWantsLayer(true);
            }
        })
}

#[tauri::command]
fn get_pet_canvas_scale(app: AppHandle) -> Option<f64> {
    app.state::<AppState>()
        .canvas
        .lock()
        .unwrap()
        .map(|canvas| canvas.scale)
}

#[tauri::command]
fn get_windows_pet_canvas(app: AppHandle) -> Option<WindowsCanvasView> {
    *app.state::<AppState>().windows_canvas.lock().unwrap()
}

fn apply_pet_scale(app: &AppHandle, scale: f64) -> Result<(), String> {
    let handle = app.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(apply_pet_scale_on_main_thread(&handle, scale));
    })
    .map_err(|error| error.to_string())?;
    receiver.recv().map_err(|error| error.to_string())?
}

fn apply_pet_scale_on_main_thread(app: &AppHandle, scale: f64) -> Result<(), String> {
    let scale = settings::normalize_scale(scale);
    let window = app
        .get_webview_window("main")
        .ok_or("pet window not found")?;

    #[cfg(target_os = "windows")]
    {
        let factor = overlay_factor(&window);
        let state = app.state::<AppState>();
        let canvas = *state.canvas.lock().unwrap();
        let origin = window.outer_position().map_err(|error| error.to_string())?;
        let rect = canvas.map_or(
            PhysicalRect {
                position: origin.cast(),
                size: LogicalSize::new(PET_BASE_WIDTH * scale, PET_BASE_HEIGHT * scale)
                    .to_physical(factor),
            },
            |canvas| PhysicalRect {
                position: PhysicalPosition::new(
                    origin.x as f64 + canvas.offset.x * factor,
                    origin.y as f64 + canvas.offset.y * factor,
                ),
                size: LogicalSize::new(
                    PET_BASE_WIDTH * canvas.scale,
                    PET_BASE_HEIGHT * canvas.scale,
                )
                .to_physical(factor),
            },
        );
        // The overlay window is pinned to the work area; only the clip region
        // and the pet's canvas offset ever change.
        let center = PhysicalPosition::new(
            rect.position.x + rect.size.width / 2.0,
            rect.position.y + rect.size.height / 2.0,
        );
        let (area, margin) = pet_work_area(&window, factor, center)?;
        windows_pet::place_overlay(&window, area)?;
        let origin = window.outer_position().map_err(|error| error.to_string())?;
        let (rect, _) = resized_canvas(
            rect,
            LogicalSize::new(PET_BASE_WIDTH * scale, PET_BASE_HEIGHT * scale).to_physical(factor),
            area,
            margin,
            factor,
            None,
        );
        let offset = LogicalPosition::new(
            (rect.position.x - origin.x as f64) / factor,
            (rect.position.y - origin.y as f64) / factor,
        );
        windows_pet::apply_canvas(
            &window,
            windows_pet::PetFrame {
                position: rect.position,
                size: rect.size,
            },
        )?;
        *state.canvas.lock().unwrap() = Some(CanvasGeometry { scale, offset });
        return emit_windows_canvas(app, &window, scale, offset).map(|_| ());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let position = window.outer_position().map_err(|error| error.to_string())?;
        let size = pet_window_size(&window).map_err(|error| error.to_string())?;
        let factor = window.scale_factor().map_err(|error| error.to_string())?;
        let previous = *app.state::<AppState>().scale_anchor.lock().unwrap();
        let center = PhysicalPosition::new(
            position.x as f64 + size.width as f64 / 2.0,
            position.y as f64 + size.height as f64 / 2.0,
        );
        let (area, margin) = pet_work_area(&window, factor, center)?;
        #[cfg(target_os = "macos")]
        let mut anchor = {
            use objc2_app_kit::NSWindow;
            use objc2_core_graphics::{CGDisplayPixelsHigh, CGMainDisplayID};
            use objc2_foundation::{NSPoint, NSRect, NSSize};

            let pointer = window.ns_window().map_err(|error| error.to_string())?;
            // Tauri owns the NSWindow, and the complete resize runs on the main thread.
            let native =
                unsafe { pointer.cast::<NSWindow>().as_ref() }.ok_or("pet window unavailable")?;
            let host = native.contentView().ok_or("pet content view unavailable")?;
            let frame = native.frame();
            let bounds = host.bounds();
            let current_scale = frame.size.width / bounds.size.width;
            let desktop_height = CGDisplayPixelsHigh(CGMainDisplayID()) as f64;
            let rect = PhysicalRect {
                position: PhysicalPosition::new(
                    (frame.origin.x - bounds.origin.x * current_scale) * factor,
                    (desktop_height - frame.origin.y
                        + (bounds.origin.y - PET_BASE_HEIGHT) * current_scale)
                        * factor,
                ),
                size: LogicalSize::new(
                    PET_BASE_WIDTH * current_scale,
                    PET_BASE_HEIGHT * current_scale,
                )
                .to_physical(factor),
            };
            let previous = previous.filter(|anchor| {
                anchor.position == position && anchor.size == size && anchor.factor == factor
            });
            let (rect, anchor) = resized_canvas(
                rect,
                LogicalSize::new(PET_BASE_WIDTH * scale, PET_BASE_HEIGHT * scale)
                    .to_physical(factor),
                area,
                margin,
                factor,
                previous,
            );
            let canvas = macos_pet_frame(rect, factor, desktop_height);
            let target = enclosing_frame(canvas);
            if native.frame() != target {
                native.setFrame_display(target, false);
            }
            let frame = native.frame();
            host.setBounds(NSRect::new(
                NSPoint::new(
                    (frame.origin.x - canvas.origin.x) / scale,
                    (frame.origin.y - canvas.origin.y) / scale,
                ),
                NSSize::new(frame.size.width / scale, frame.size.height / scale),
            ));
            native.displayIfNeeded();
            *app.state::<AppState>().canvas.lock().unwrap() = Some(CanvasGeometry {
                scale,
                offset: LogicalPosition::new(
                    canvas.origin.x - frame.origin.x,
                    frame.origin.y + frame.size.height - canvas.origin.y - canvas.size.height,
                ),
            });
            window
                .emit("pet:canvas-scale", scale)
                .map_err(|error| error.to_string())?;
            anchor
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut anchor = {
            window
                .set_size(LogicalSize::new(
                    PET_BASE_WIDTH * scale,
                    PET_BASE_HEIGHT * scale,
                ))
                .map_err(|error| error.to_string())?;
            let new_size = window.outer_size().map_err(|error| error.to_string())?;
            let anchor = resized_anchor(position, size, new_size, area, margin, factor, previous);
            window
                .set_position(anchor.position)
                .map_err(|error| error.to_string())?;
            anchor
        };
        anchor.position = window.outer_position().map_err(|error| error.to_string())?;
        anchor.size = pet_window_size(&window).map_err(|error| error.to_string())?;
        let actual_factor = window.scale_factor().map_err(|error| error.to_string())?;
        *app.state::<AppState>().scale_anchor.lock().unwrap() =
            (actual_factor == factor).then_some(anchor);
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn emit_windows_canvas(
    app: &AppHandle,
    window: &WebviewWindow,
    scale: f64,
    offset: LogicalPosition<f64>,
) -> Result<WindowsCanvasView, String> {
    let state = app.state::<AppState>();
    let view = {
        let mut current = state.windows_canvas.lock().unwrap();
        let view = WindowsCanvasView {
            scale,
            offset,
            revision: current.map_or(1, |view| view.revision + 1),
        };
        *current = Some(view);
        view
    };
    window
        .emit("pet:windows-canvas", view)
        .map_err(|error| error.to_string())?;
    Ok(view)
}

fn position_pet_at_startup(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(target_os = "windows")]
    {
        let factor = overlay_factor(&window);
        let state = app.state::<AppState>();
        let Some(canvas) = *state.canvas.lock().unwrap() else {
            return;
        };
        let monitor = window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| window.primary_monitor().ok().flatten());
        let Some(monitor) = monitor else {
            return;
        };
        let area = monitor_rect(&monitor, factor, *monitor.work_area());
        if let Err(error) = windows_pet::place_overlay(&window, area) {
            log_line(&format!("[window] failed to place pet overlay: {error}"));
            return;
        }
        let margin = (PET_MARGIN * monitor.scale_factor()).round() as i32;
        let size = LogicalSize::new(
            PET_BASE_WIDTH * canvas.scale,
            PET_BASE_HEIGHT * canvas.scale,
        )
        .to_physical::<f64>(factor);
        let x = area.position.x as f64 + area.size.width as f64 - size.width - margin as f64;
        let y = area.position.y as f64 + area.size.height as f64 - size.height;
        let Ok(origin) = window.outer_position() else {
            return;
        };
        let offset = LogicalPosition::new(
            (x - origin.x as f64) / factor,
            (y - origin.y as f64) / factor,
        );
        *state.canvas.lock().unwrap() = Some(CanvasGeometry {
            scale: canvas.scale,
            offset,
        });
        let frame = windows_pet::PetFrame {
            position: PhysicalPosition::new(x, y),
            size,
        };
        if let Err(error) = windows_pet::apply_canvas(&window, frame) {
            log_line(&format!("[window] failed to apply pet region: {error}"));
        }
        if let Err(error) = emit_windows_canvas(app, &window, canvas.scale, offset) {
            log_line(&format!("[window] failed to sync pet canvas: {error}"));
        }
        return;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let Ok(size) = pet_window_size(&window) else {
            return;
        };
        let monitor = window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| window.primary_monitor().ok().flatten());
        let Some(monitor) = monitor else {
            return;
        };
        let factor = monitor.scale_factor();
        let margin = (PET_MARGIN * factor).round() as i32;
        let area = monitor.work_area();
        let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
        let y = area.position.y + area.size.height as i32 - size.height as i32;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

#[tauri::command]
fn preview_scale(app: AppHandle, scale: f64) -> Result<(), String> {
    apply_pet_scale(&app, scale)
}

#[tauri::command]
fn set_scale(app: AppHandle, scale: f64) -> Result<settings::SettingsView, String> {
    let scale = settings::normalize_scale(scale);
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.scale = scale;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    apply_pet_scale(&app, scale)?;
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_language(app: AppHandle, language: String) -> Result<settings::SettingsView, String> {
    if !matches!(language.as_str(), "system" | "zh" | "en") {
        return Err(format!("unsupported language: {language}"));
    }
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.language = language;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    refresh_tray(&app);
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.set_title(&settings_window_title(&view.resolved));
    }
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_skin(app: AppHandle, skin: String) -> Result<settings::SettingsView, String> {
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.skin = skin;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn delete_user_skin(app: AppHandle, id: String) -> Result<settings::SettingsView, String> {
    delete_user_skin_dir(&app, &id)?;
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    let was_active = guard.skin == id;
    if was_active {
        guard.skin = settings::DEFAULT_SKIN.to_string();
        settings::save(&app, &guard)?;
    }
    let view = settings::view(&guard);
    drop(guard);

    let _ = app.emit("user-skins:changed", ());
    if was_active {
        let _ = app.emit("settings:changed", view.clone());
    }
    Ok(view)
}

#[tauri::command]
fn set_accessory(app: AppHandle, accessory: String) -> Result<settings::SettingsView, String> {
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.accessory = accessory;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_drag_disabled(app: AppHandle, disabled: bool) -> Result<settings::SettingsView, String> {
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.drag_disabled = disabled;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_auto_start(app: AppHandle, enabled: bool) -> Result<settings::SettingsView, String> {
    let state = app.state::<SettingsState>();
    let previous = state.0.lock().unwrap().auto_start;
    if previous == enabled {
        return Ok(settings::view(&state.0.lock().unwrap()));
    }

    // Register or remove the login entry before persisting, so a refused
    // operation leaves the switch where it was.
    autostart::set(enabled)?;
    let mut guard = state.0.lock().unwrap();
    guard.auto_start = enabled;
    if let Err(error) = settings::save(&app, &guard) {
        drop(guard);
        if let Err(restore) = autostart::set(previous) {
            log_line(&format!(
                "[autostart] failed to restore the previous state: {restore}"
            ));
        }
        return Err(error);
    }
    let view = settings::view(&guard);
    drop(guard);
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_taskbar_icon(app: AppHandle, enabled: bool) -> Result<settings::SettingsView, String> {
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.taskbar_icon = enabled;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    #[cfg(target_os = "windows")]
    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = window.set_skip_taskbar(!enabled) {
            log_line(&format!("[window] failed to set taskbar icon: {error}"));
        }
    }
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

/// The pet window must never take foreground: on Windows `show()` activates
/// (SW_SHOW), so unhide goes through a non-activating show instead. Hiding is
/// native too: tao's `hide()` trusts a VISIBLE flag that the overlay never
/// updates, so it would silently do nothing.
fn show_pet_window(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows_pet::show_overlay(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.show().map_err(|error| error.to_string())
    }
}

fn hide_pet_window(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows_pet::hide_overlay(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.hide().map_err(|error| error.to_string())
    }
}

fn set_pet_hidden_state(app: &AppHandle, hidden: bool) -> Result<settings::SettingsView, String> {
    let view = {
        let state = app.state::<SettingsState>();
        let mut guard = state.0.lock().unwrap();
        guard.hidden = hidden;
        settings::save(app, &guard)?;
        settings::view(&guard)
    };

    if let Some(window) = app.get_webview_window("main") {
        let result = if hidden {
            hide_pet_window(&window)
        } else {
            show_pet_window(&window)
        };
        if let Err(error) = result {
            log_line(&format!("[window] failed to set pet visibility: {error}"));
        }
        #[cfg(target_os = "windows")]
        if !hidden {
            // A region-hidden overlay never lost WS_VISIBLE, so nothing tells the
            // page to draw: re-commit the canvas to push the sprite clip and the
            // geometry event that repaints it. The geometry is copied out first:
            // commit_overlay_canvas locks the same mutex, and a guard held across
            // the call would deadlock the main thread on every unhide.
            let canvas = *window.state::<AppState>().canvas.lock().unwrap();
            if let Some(canvas) = canvas {
                if let Err(error) =
                    commit_overlay_canvas(&window, canvas.scale, canvas.offset)
                {
                    log_line(&format!("[window] failed to repaint pet after unhide: {error}"));
                }
            }
        }
    }
    refresh_tray(app);
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[tauri::command]
fn set_pet_hidden(app: AppHandle, hidden: bool) -> Result<settings::SettingsView, String> {
    set_pet_hidden_state(&app, hidden)
}

fn is_function_key(code: Code) -> bool {
    matches!(
        code,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
            | Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
            | Code::F21
            | Code::F22
            | Code::F23
            | Code::F24
    )
}

/// Registers the toggle accelerator, replacing anything registered before. An
/// empty accelerator only clears. On failure nothing stays registered, so the
/// caller can keep (or roll back to) the previous value without side effects.
fn apply_toggle_shortcut(app: &AppHandle, accelerator: &str) -> Result<(), String> {
    let global = app.global_shortcut();
    let _ = global.unregister_all();
    if accelerator.is_empty() {
        log_line("[shortcut] cleared");
        return Ok(());
    }
    let shortcut = accelerator
        .parse::<tauri_plugin_global_shortcut::Shortcut>()
        .map_err(|error| format!("invalid accelerator \"{accelerator}\": {error}"))?;
    // A bare F1-F24 is fine (F9 is the default); bare printable keys would
    // swallow typing system-wide, so they need at least one modifier.
    if shortcut.mods.is_empty() && !is_function_key(shortcut.key) {
        return Err(format!(
            "accelerator \"{accelerator}\" needs at least one modifier"
        ));
    }
    global
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            // The handler fires on the platform's hotkey thread, not the UI one.
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Err(error) = set_pet_hidden_state(&handle, pet_is_visible(&handle)) {
                    log_line(&format!("[shortcut] failed to toggle pet visibility: {error}"));
                }
            });
        })
        .map_err(|error| format!("failed to register \"{accelerator}\": {error}"))?;
    log_line(&format!("[shortcut] registered {accelerator}"));
    Ok(())
}

#[tauri::command]
fn set_toggle_shortcut(
    app: AppHandle,
    shortcut: String,
) -> Result<settings::SettingsView, String> {
    let shortcut = shortcut.trim().to_string();
    log_line(&format!("[shortcut] requested \"{shortcut}\""));
    let previous = {
        let state = app.state::<SettingsState>();
        let guard = state.0.lock().unwrap();
        guard.toggle_shortcut.clone()
    };
    // apply_toggle_shortcut unregisters everything first, so a rejected
    // accelerator would silently drop the working binding without this.
    if let Err(error) = apply_toggle_shortcut(&app, &shortcut) {
        log_line(&format!("[shortcut] rejected \"{shortcut}\": {error}"));
        let restore = apply_toggle_shortcut(&app, &previous);
        SHORTCUT_UNAVAILABLE.store(restore.is_err(), Ordering::Relaxed);
        if let Err(restore) = restore {
            log_line(&format!(
                "[shortcut] failed to restore \"{previous}\": {restore}"
            ));
        }
        return Err(error);
    }
    SHORTCUT_UNAVAILABLE.store(false, Ordering::Relaxed);
    let saved = {
        let state = app.state::<SettingsState>();
        let mut guard = state.0.lock().unwrap();
        guard.toggle_shortcut = shortcut;
        settings::save(&app, &guard).map(|_| settings::view(&guard))
    };
    match saved {
        Ok(view) => {
            let _ = app.emit("settings:changed", view.clone());
            Ok(view)
        }
        Err(error) => {
            let restore = apply_toggle_shortcut(&app, &previous);
            SHORTCUT_UNAVAILABLE.store(restore.is_err(), Ordering::Relaxed);
            if let Err(restore) = restore {
                log_line(&format!(
                    "[shortcut] failed to restore \"{previous}\": {restore}"
                ));
            }
            Err(error)
        }
    }
}

/// False when the accelerator saved in settings failed to register at startup;
/// the settings page turns that into a visible warning instead of a binding
/// that silently never fires.
#[tauri::command]
fn toggle_shortcut_available() -> bool {
    !SHORTCUT_UNAVAILABLE.load(Ordering::Relaxed)
}

#[tauri::command]
fn preview_opacity(app: AppHandle, opacity: f64) -> Result<(), String> {
    let opacity = settings::normalize_opacity(opacity);
    if let Some(window) = app.get_webview_window("main") {
        window
            .emit("pet:opacity", opacity)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn set_opacity(app: AppHandle, opacity: f64) -> Result<settings::SettingsView, String> {
    let opacity = settings::normalize_opacity(opacity);
    let state = app.state::<SettingsState>();
    let mut guard = state.0.lock().unwrap();
    guard.opacity = opacity;
    settings::save(&app, &guard)?;
    let view = settings::view(&guard);
    drop(guard);

    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

fn resolved_language(app: &AppHandle) -> &'static str {
    let state = app.state::<SettingsState>();
    let guard = state.0.lock().unwrap();
    settings::resolve(&guard.language)
}

fn tray_labels(
    language: &str,
    visible: bool,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match language {
        "zh" => (
            if visible {
                "隐藏桌宠"
            } else {
                "显示桌宠"
            },
            "设置…",
            "角色…",
            "退出",
        ),
        _ => (
            if visible { "Hide pet" } else { "Show pet" },
            "Settings…",
            "Characters…",
            "Quit",
        ),
    }
}

fn settings_window_title(language: &str) -> String {
    match language {
        "zh" => "更多",
        _ => "More",
    }
    .to_string()
}

/// Whether the pet is on screen. The persisted setting wins, and on Windows so does
/// the native clip flag: a hidden pet keeps WS_VISIBLE (only its region is emptied)
/// to hold on to its taskbar button, so the window alone cannot answer this.
fn pet_visibility(hidden: bool, region_hidden: bool) -> bool {
    !hidden && !region_hidden
}

/// Whether the pet is on screen. The persisted setting is the source of truth, not
/// `is_visible()`: on Windows a hidden pet keeps WS_VISIBLE (only its clip region is
/// emptied) so its taskbar button survives, and the window would report "visible"
/// while showing nothing.
fn pet_is_visible(app: &AppHandle) -> bool {
    let hidden = app
        .state::<SettingsState>()
        .0
        .lock()
        .unwrap()
        .hidden;
    #[cfg(target_os = "windows")]
    {
        pet_visibility(hidden, windows_pet::is_region_hidden())
    }
    #[cfg(not(target_os = "windows"))]
    {
        pet_visibility(hidden, false)
    }
}

fn build_tray_menu(app: &AppHandle, language: &str) -> tauri::Result<Menu<Wry>> {
    let visible = pet_is_visible(app);
    let (show_hide, settings_label, characters_label, quit) = tray_labels(language, visible);
    let show_hide_item = MenuItem::with_id(app, "show_hide", show_hide, true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", settings_label, true, None::<&str>)?;
    let characters_item =
        MenuItem::with_id(app, "characters", characters_label, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", quit, true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &show_hide_item,
            &settings_item,
            &characters_item,
            &separator,
            &quit_item,
        ],
    )
}

fn refresh_tray(app: &AppHandle) {
    let language = resolved_language(app);
    if let Some(tray) = app.tray_by_id("main-tray") {
        if let Ok(menu) = build_tray_menu(app, language) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn log_file_path(app: &AppHandle) -> tauri::Result<std::path::PathBuf> {
    Ok(app.path().app_log_dir()?.join("frank-tappo.log"))
}

static LOG_FILE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
static LOG_PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());
#[cfg(target_os = "windows")]
static WEBVIEW_DSF: AtomicU64 = AtomicU64::new(0);

/// True while the saved toggle accelerator could not be registered (almost
/// always because another program already owns the key). The settings page
/// reads this through `toggle_shortcut_available` and shows a persistent
/// notice: a binding that silently does nothing is worse than no binding.
static SHORTCUT_UNAVAILABLE: AtomicBool = AtomicBool::new(false);
/// The overlay page's real device pixel ratio, reported by the page itself.
#[cfg(target_os = "windows")]
static PAGE_DPR: AtomicU64 = AtomicU64::new(0);

fn log_timestamp() -> String {
    use time::macros::format_description;
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    now.format(&format).unwrap_or_else(|_| String::from("?"))
}

fn append_log_line(path: &std::path::Path, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Timestamped diagnostic line: mirrored to stderr for the dev console and to
/// the log file that the settings window's view-logs button opens. Lines emitted
/// before `init_log` (e.g. the WebView2 scale factor pinning) are buffered.
fn log_line(line: &str) {
    let stamped = format!("{} {line}", log_timestamp());
    eprintln!("{line}");
    match LOG_FILE.lock().unwrap().clone() {
        Some(path) => append_log_line(&path, &stamped),
        None => {
            let mut pending = LOG_PENDING.lock().unwrap();
            if pending.len() >= 200 {
                pending.remove(0);
            }
            pending.push(stamped);
        }
    }
}

fn init_log(app: &AppHandle) {
    let Ok(path) = log_file_path(app) else {
        return;
    };
    *LOG_FILE.lock().unwrap() = Some(path.clone());
    let pending: Vec<String> = LOG_PENDING.lock().unwrap().drain(..).collect();
    for line in pending {
        append_log_line(&path, &line);
    }
}

/// Flushes the buffered lines from a process that exits before `init_log` can
/// run (the pre-window elevation handoff). Resolving the log directory needs an
/// `AppHandle`, so the identifier is read straight from the bundled config.
#[cfg(target_os = "windows")]
fn flush_early_log() {
    let Ok(config) = serde_json::from_str::<serde_json::Value>(include_str!("../tauri.conf.json"))
    else {
        return;
    };
    let Some(identifier) = config.get("identifier").and_then(|value| value.as_str()) else {
        return;
    };
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let pending: Vec<String> = LOG_PENDING.lock().unwrap().drain(..).collect();
    let path = std::path::Path::new(&local)
        .join(identifier)
        .join("logs")
        .join("frank-tappo.log");
    for line in pending {
        append_log_line(&path, &line);
    }
}

/// Panics are the one thing users report as "it just closed": with no console in
/// release, the hook is the only way they reach the log file.
fn install_panic_log_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| String::from("non-string panic payload"));
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| String::from("<unknown>"));
        let trace = std::backtrace::Backtrace::force_capture();
        log_line(&format!("panic at {location}: {payload}\n{trace}"));
    }));
}

#[tauri::command]
fn reveal_log_file(app: AppHandle) -> Result<(), String> {
    let path = log_file_path(&app).map_err(|error| error.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    if !path.exists() {
        std::fs::File::create(&path).map_err(|error| error.to_string())?;
    }
    reveal_in_file_manager(&path).map_err(|error| {
        log_line(&format!("[logs] failed to open the log folder: {error}"));
        error
    })
}

fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(path);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("explorer.exe");
        // One raw argument: Rust's regular quoting would split `/select,` and
        // the path and explorer would open Documents instead of the log.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
        command
    };
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(path.parent().unwrap_or(path));
        command
    };
    // explorer.exe exits with 1 even on success, so only a failed spawn counts.
    command
        .spawn()
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
fn open_author_email() -> Result<(), String> {
    open_external_url("mailto:Frankzhen2025@outlook.com")
}

#[tauri::command]
fn open_latest_release() -> Result<(), String> {
    open_external_url("https://github.com/frankSoft365/Frank-Tappo/releases/latest")
}

const ALLOWED_WEB_LINKS: [&str; 3] = [
    "https://www.aseprite.org/buy/",
    "https://github.com/aseprite/aseprite/releases",
    "https://github.com/aseprite/aseprite/blob/main/INSTALL.md",
];

#[tauri::command]
fn open_web_link(url: String) -> Result<(), String> {
    if !ALLOWED_WEB_LINKS.contains(&url.as_str()) {
        return Err(format!("unsupported link: {url}"));
    }
    open_external_url(&url)
}

fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", ""]);
        command
    };
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(url)
        .spawn()
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
async fn pick_skin_package(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let title = match resolved_language(&app) {
            "zh" => "选择角色包",
            _ => "Select skin package",
        };
        let owner = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
        app.run_on_main_thread(move || {
            let _ = tx.send(file_dialog::pick_zip(owner, title));
        })
        .map_err(|error| error.to_string())?;
        let received = tauri::async_runtime::spawn_blocking(move || rx.recv().ok())
            .await
            .map_err(|error| error.to_string())?;
        return received.unwrap_or_else(|| Err("dialog_closed".to_string()));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, window);
        Ok(None)
    }
}

pub(crate) fn note_right_button_down() {
    PET_CONTEXT_MENU_RIGHT_DOWNS.fetch_add(1, Ordering::Relaxed);
    if PET_CONTEXT_MENU_OPEN.load(Ordering::Acquire) {
        #[cfg(target_os = "windows")]
        windows_pet::dismiss_context_menu();
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn pet_context_menu_is_open() -> bool {
    PET_CONTEXT_MENU_OPEN.load(Ordering::Acquire)
}

#[tauri::command]
async fn show_pet_context_menu(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let right_downs = PET_CONTEXT_MENU_RIGHT_DOWNS.load(Ordering::Relaxed);
    let swallow = PET_CONTEXT_MENU_SWALLOW_DOWNS.swap(0, Ordering::AcqRel);
    if swallow != 0 && right_downs <= swallow {
        return Ok(());
    }
    if PET_CONTEXT_MENU_OPEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Ok(());
    }
    let open_downs = PET_CONTEXT_MENU_RIGHT_DOWNS.load(Ordering::Relaxed);
    let language = resolved_language(&app);
    let result = build_tray_menu(&app, language)
        .map_err(|error| error.to_string())
        .and_then(|menu| window.popup_menu(&menu).map_err(|error| error.to_string()));
    PET_CONTEXT_MENU_OPEN.store(false, Ordering::Release);
    #[cfg(target_os = "windows")]
    windows_pet::finish_context_menu_activation();
    let after_downs = PET_CONTEXT_MENU_RIGHT_DOWNS.load(Ordering::Relaxed);
    #[cfg(target_os = "windows")]
    let dismissed_by_right = after_downs > open_downs || windows_pet::right_button_down();
    #[cfg(not(target_os = "windows"))]
    let dismissed_by_right = after_downs > open_downs;
    if dismissed_by_right {
        let downs = after_downs.max(open_downs.saturating_add(1));
        PET_CONTEXT_MENU_SWALLOW_DOWNS.store(downs, Ordering::Release);
    }
    result
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

// Declaring PerMonitorV2 before the first window exists is what makes the DPI below
// read the real monitor scale instead of the 96-DPI virtualized value. The Chromium
// switch that goes with it is not a fix: the WebView2 runtime drops it, so the
// browser process command line never carries it, and the page still rasterizes at
// monitor DPI times the Windows text-size setting. `overlay_factor` is what keeps
// the clip region aligned with that scale.
#[cfg(target_os = "windows")]
fn ensure_webview_scale_factor_arg() {
    use windows_sys::Win32::System::Environment::{
        GetEnvironmentVariableW, SetEnvironmentVariableW,
    };
    use windows_sys::Win32::UI::HiDpi::{
        GetDpiForSystem, SetProcessDpiAwarenessContext,
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    const VAR: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
    let wide_var: Vec<u16> = VAR.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer = vec![0u16; 8192];
    let len = unsafe { GetEnvironmentVariableW(wide_var.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
    let mut args = if len > 0 && (len as usize) < buffer.len() {
        String::from_utf16_lossy(&buffer[..len as usize])
    } else {
        String::new()
    };
    if args.contains("force-device-scale-factor") {
        return;
    }
    // Match the awareness tao would set for the window anyway, so the system DPI
    // reads the real monitor scale instead of the 96-DPI virtualized value.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let dpi = unsafe { GetDpiForSystem() };
    let factor = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
    if !args.is_empty() {
        args.push(' ');
    }
    args.push_str(&format!("--force-device-scale-factor={factor}"));
    let wide_args: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SetEnvironmentVariableW(wide_var.as_ptr(), wide_args.as_ptr());
    }
    WEBVIEW_DSF.store(factor.to_bits(), Ordering::Relaxed);
    log_line(&format!("[webview] pinned device scale factor {factor} for WebView2"));
}



/// The fixed 880x640 panel was tuned on a 14-inch Mac; on a 16-inch Windows
/// display with 150% scaling it covers barely half the screen. Start at a
/// fraction of the monitor work area instead, with clamps for tiny screens.
fn settings_size_for_work_area(work_w: f64, work_h: f64) -> (f64, f64) {
    let width = (work_w * 0.62)
        .clamp(860.0, 1200.0)
        .min((work_w - 32.0).max(480.0));
    let height = (work_h * 0.74)
        .clamp(600.0, 840.0)
        .min((work_h - 32.0).max(360.0));
    (width.round(), height.round())
}

fn settings_initial_size(app: &AppHandle) -> LogicalSize<f64> {
    const FALLBACK: (f64, f64) = (880.0, 640.0);
    let monitor = match app.primary_monitor() {
        Ok(Some(monitor)) => monitor,
        _ => return LogicalSize::new(FALLBACK.0, FALLBACK.1),
    };
    let scale = monitor.scale_factor();
    if !scale.is_finite() || scale <= 0.0 {
        return LogicalSize::new(FALLBACK.0, FALLBACK.1);
    }
    let work = monitor.work_area().size;
    let work_w = work.width as f64 / scale;
    let work_h = work.height as f64 / scale;
    if !work_w.is_finite() || !work_h.is_finite() || work_w <= 0.0 || work_h <= 0.0 {
        return LogicalSize::new(FALLBACK.0, FALLBACK.1);
    }
    let (width, height) = settings_size_for_work_area(work_w, work_h);
    LogicalSize::new(width, height)
}

fn build_settings_window(
    app: &AppHandle,
    visible: bool,
    initial_page: Option<&str>,
) -> tauri::Result<WebviewWindow> {
    let language = resolved_language(app);
    let size = settings_initial_size(app);
    let page = initial_page
        .filter(|page| matches!(*page, "general" | "characters" | "create" | "playground"));
    let url = match page {
        Some(page) => WebviewUrl::App(format!("settings.html?page={page}").into()),
        None => WebviewUrl::App("settings.html".into()),
    };
    let window = WebviewWindowBuilder::new(app, "settings", url)
        .title(settings_window_title(language))
        .inner_size(size.width, size.height)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        // Without this Windows keeps the DWM shadow insets: the client is
        // shrunk by the native frame ring and DWM paints it as a white
        // border. The pet window already runs shadowless for the same reason.
        .shadow(false)
        .skip_taskbar(true)
        .visible(visible)
        .center()
        .build()?;
    #[cfg(target_os = "windows")]
    windows_pet::install(&window, false)?;
    let handle = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = handle.hide();
        }
    });
    Ok(window)
}

fn open_settings_window_on_main(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
    let page = page.unwrap_or("characters");
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("settings:navigate", page);
        return Ok(());
    }
    // Windows builds create the window on first open: wry only registers the
    // drop target when a dynamic window is born visible (tauri-apps/tauri#14643).
    let window =
        build_settings_window(app, true, Some(page)).map_err(|error| error.to_string())?;
    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
}

fn open_settings_window(app: &AppHandle, page: Option<&str>) {
    let app = app.clone();
    let page = page.map(str::to_owned);
    if let Err(error) = app.clone().run_on_main_thread(move || {
        if let Err(error) = open_settings_window_on_main(&app, page.as_deref()) {
            log_line(&format!("[settings] failed to open window: {error}"));
        }
    }) {
        log_line(&format!("[settings] failed to queue window: {error}"));
    }
}

#[tauri::command]
async fn focus_pet(app: AppHandle) -> Result<(), String> {
    // The Windows overlay is born non-activating (WS_EX_NOACTIVATE); focusing it
    // would yank the foreground away from whatever the user is really using.
    if cfg!(target_os = "windows") {
        return Ok(());
    }
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().map_err(|error| error.to_string())?
            && !window.is_focused().map_err(|error| error.to_string())?
        {
            window.set_focus().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn toggle_settings_window_on_main(app: &AppHandle) -> Result<(), String> {
    let window = match app.get_webview_window("settings") {
        Some(window) => window,
        None => {
            let window =
                build_settings_window(app, true, None).map_err(|error| error.to_string())?;
            return window.set_focus().map_err(|error| error.to_string());
        }
    };
    let visible = window.is_visible().map_err(|error| error.to_string())?;
    let minimized = window.is_minimized().map_err(|error| error.to_string())?;
    if visible && !minimized {
        window.hide().map_err(|error| error.to_string())
    } else {
        window.unminimize().map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())
    }
}

#[tauri::command]
async fn toggle_settings_window(app: AppHandle) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    app.clone()
        .run_on_main_thread(move || {
            let _ = tx.send(toggle_settings_window_on_main(&app));
        })
        .map_err(|error| error.to_string())?;
    let received = tauri::async_runtime::spawn_blocking(move || rx.recv().ok())
        .await
        .map_err(|error| error.to_string())?;
    received.unwrap_or_else(|| Err("settings_window_unavailable".to_string()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_log_hook();
    // A limited process cannot see input aimed at elevated windows, so every
    // launch is handed to the elevation task while it still has no window,
    // no webview and nothing to tear down.
    #[cfg(target_os = "windows")]
    elevation::handoff_before_windows();
    #[cfg(target_os = "windows")]
    ensure_webview_scale_factor_arg();
    tauri::Builder::default()
        .manage(AppState::default())
        .manage(LatencySamples::default())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            init_log(app.handle());

            #[cfg(target_os = "macos")]
            if !permissions::listen_access() {
                permissions::request_listen_access();
            }

            let settings = settings::load(app.handle());
            let initial_scale = settings.scale;
            let initial_hidden = settings.hidden;
            let initial_taskbar_icon = settings.taskbar_icon;
            app.manage(SettingsState(Mutex::new(settings.clone())));

            if let Err(error) = autostart::reconcile(settings.auto_start) {
                log_line(&format!(
                    "[autostart] failed to apply auto_start={}: {error}",
                    settings.auto_start
                ));
            }

            if !settings.toggle_shortcut.is_empty() {
                match apply_toggle_shortcut(app.handle(), &settings.toggle_shortcut) {
                    Ok(()) => SHORTCUT_UNAVAILABLE.store(false, Ordering::Relaxed),
                    Err(error) => {
                        SHORTCUT_UNAVAILABLE.store(true, Ordering::Relaxed);
                        log_line(&format!(
                            "[shortcut] failed to register saved shortcut \"{}\": {error}",
                            settings.toggle_shortcut
                        ));
                    }
                }
            }

            input::init_counter(app.handle())?;
            #[cfg(target_os = "windows")]
            let elevated = elevation::is_elevated();
            #[cfg(not(target_os = "windows"))]
            let elevated = false;
            #[cfg(target_os = "windows")]
            let pinned_dsf = {
                let bits = WEBVIEW_DSF.load(Ordering::Relaxed);
                if bits == 0 {
                    String::from("-")
                } else {
                    f64::from_bits(bits).to_string()
                }
            };
            #[cfg(not(target_os = "windows"))]
            let pinned_dsf = String::from("-");
            let window_dpr = app
                .get_webview_window("main")
                .and_then(|window| window.scale_factor().ok())
                .map(|factor| factor.to_string())
                .unwrap_or_else(|| String::from("?"));
            log_line(&format!(
                "session start | Frank Tappo {} | {}-{} | dpr={window_dpr} pinned_dsf={pinned_dsf} | skin={} accessory={} scale={} hidden={} shortcut={} taskbar_icon={} auto_start={} | elevated={elevated} | exe={}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                settings.skin,
                settings.accessory,
                settings.scale,
                settings.hidden,
                settings.toggle_shortcut,
                settings.taskbar_icon,
                settings.auto_start,
                std::env::current_exe()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default(),
            ));
            log_permission_status(&permission_status());

            let language = resolved_language(app.handle());
            let menu = build_tray_menu(app.handle(), language)?;
            TrayIconBuilder::with_id("main-tray")
                .icon(tauri::include_image!("icons/tray-original.png"))
                .icon_as_template(false)
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "show_hide" => {
                        if let Err(error) = set_pet_hidden_state(app, pet_is_visible(app)) {
                            log_line(&format!(
                                "[window] failed to toggle pet visibility: {error}"
                            ));
                        }
                    }
                    "settings" => open_settings_window(app, Some("general")),
                    "characters" => open_settings_window(app, Some("characters")),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            #[cfg(target_os = "macos")]
            prepare_pet_canvas(app.handle())?;
            // The native subclass is what marks this HWND as the overlay every clip
            // below is applied to, so it must exist before the first canvas commit.
            #[cfg(target_os = "windows")]
            if let Some(window) = app.get_webview_window("main") {
                if initial_taskbar_icon {
                    let _ = window.set_skip_taskbar(false);
                }
                if let Err(error) = windows_pet::install(&window, true) {
                    log_line(&format!("[window] failed to install pet overlay: {error}"));
                    return Err(error.into());
                }
            }
            apply_pet_scale(app.handle(), initial_scale)?;
            position_pet_at_startup(app.handle());
            if let Some(window) = app.get_webview_window("main") {
                let handle = window.clone();
                window.on_window_event(move |event| {
                    #[cfg(target_os = "windows")]
                    if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
                        let scale = handle
                            .state::<AppState>()
                            .canvas
                            .lock()
                            .unwrap()
                            .map(|canvas| canvas.scale);
                        if let Some(scale) = scale {
                            if let Err(error) =
                                apply_pet_scale_on_main_thread(handle.app_handle(), scale)
                            {
                                log_line(&format!("[window] failed to update pet DPI: {error}"));
                            }
                        }
                    }
                    if matches!(
                        event,
                        WindowEvent::Moved(_)
                            | WindowEvent::Resized(_)
                            | WindowEvent::ScaleFactorChanged { .. }
                    ) {
                        if let Err(error) = keep_pet_on_screen(&handle) {
                            log_line(&format!("[window] failed to constrain pet: {error}"));
                        }
                    }
                });
            }

            #[cfg(not(target_os = "windows"))]
            if let Err(error) = build_settings_window(app.handle(), false, None) {
                log_line(&format!("[settings] failed to preload window: {error}"));
            }

            // The main window starts hidden so a persisted "hide pet" does not flash
            // on screen during startup. On Windows a hidden pet is still a visible
            // window clipped to nothing (that is what keeps its taskbar button), so
            // the hidden case goes through the native hide rather than staying unshown.
            if let Some(window) = app.get_webview_window("main") {
                let result = if initial_hidden {
                    hide_pet_window(&window)
                } else {
                    show_pet_window(&window)
                };
                if let Err(error) = result {
                    log_line(&format!("[window] failed to set pet visibility: {error}"));
                }
            }
            refresh_tray(app.handle());

            input::spawn_gamepad_listener(app.handle().clone());
            ensure_input_listener(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            check_permissions,
            input::get_input_count,
            request_input_monitoring,
            report_latency,
            get_settings,
            get_pet_canvas_scale,
            get_windows_pet_canvas,
            create_user_skin,
            inspect_user_skin_package,
            read_dropped_package,
            pick_skin_package,
            show_pet_context_menu,
            list_user_skins,
            rename_user_skin,
            delete_user_skin,
            set_language,
            set_skin,
            set_accessory,
            set_drag_disabled,
            set_taskbar_icon,
            set_auto_start,
            set_pet_hidden,
            set_toggle_shortcut,
            toggle_shortcut_available,
            preview_opacity,
            set_opacity,
            preview_scale,
            set_scale,
            start_pet_drag,
            drag_pet,
            end_pet_drag,
            begin_overlay_pet_drag,
            end_overlay_pet_drag,
            set_overlay_page_scale,
            focus_pet,
            toggle_settings_window,
            reveal_log_file,
            open_author_email,
            open_latest_release,
            open_web_link,
            quit_app
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                input::shutdown_counter(app);
            }
        });
}

#[cfg(test)]
mod tray_tests {
    use super::{pet_visibility, settings_window_title, tray_labels};

    #[test]
    fn a_region_hidden_pet_counts_as_off_screen() {
        // Hiding the pet no longer hides the window on Windows (the empty clip is
        // what hides it) so the taskbar button survives; every tray label and toggle
        // has to read that state rather than the window's visibility.
        assert!(!pet_visibility(true, true));
        assert!(
            !pet_visibility(true, false),
            "a hide not yet pushed to the window is still a hidden pet"
        );
        assert!(
            !pet_visibility(false, true),
            "an empty clip means no pet on screen even though the window stays visible"
        );
        assert!(pet_visibility(false, false));
    }

    #[test]
    fn visibility_item_describes_the_next_action_in_each_language() {
        for (language, visible, expected) in [
            ("zh", true, ("隐藏桌宠", "设置…", "角色…", "退出")),
            ("zh", false, ("显示桌宠", "设置…", "角色…", "退出")),
            (
                "en",
                true,
                ("Hide pet", "Settings…", "Characters…", "Quit"),
            ),
            (
                "en",
                false,
                ("Show pet", "Settings…", "Characters…", "Quit"),
            ),
        ] {
            assert_eq!(tray_labels(language, visible), expected);
        }
    }

    #[test]
    fn more_window_title_follows_language() {
        assert_eq!(settings_window_title("zh"), "更多");
        assert_eq!(settings_window_title("en"), "More");
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::is_function_key;
    use tauri_plugin_global_shortcut::Shortcut;

    #[test]
    fn canonical_accelerators_from_the_settings_input_parse_with_a_modifier() {
        // The settings input stores accelerators as modifier tokens plus the
        // uppercased `KeyboardEvent.code`; all of these must round-trip through
        // the plugin's parser, and a bare key must never reach registration.
        for accelerator in [
            "Ctrl+KEYH",
            "Ctrl+Alt+KEYS",
            "Shift+SUPER+SPACE",
            "Ctrl+Shift+ARROWUP",
            "Alt+DIGIT1",
            "Ctrl+F5",
            "Super+Shift+BACKQUOTE",
            "Ctrl+NUMPAD5",
            "Alt+BRACKETLEFT",
        ] {
            let shortcut = accelerator
                .parse::<Shortcut>()
                .unwrap_or_else(|error| panic!("{accelerator} should parse: {error}"));
            assert!(
                !shortcut.mods.is_empty(),
                "{accelerator} should carry at least one modifier"
            );
        }
        let bare_key = "KEYH".parse::<Shortcut>().unwrap();
        assert!(bare_key.mods.is_empty());
        assert!(!is_function_key(bare_key.key), "bare KEYH stays rejected");
        assert!("Hyper+KEYH".parse::<Shortcut>().is_err());
        assert!("Ctrl+".parse::<Shortcut>().is_err());
    }

    #[test]
    fn function_keys_may_be_bound_without_a_modifier() {
        // F9 is the default toggle; fn+F9 on macOS reaches the page as a bare F9.
        for accelerator in ["F9", "F1", "F12", "F24", "Ctrl+F9"] {
            let shortcut = accelerator
                .parse::<Shortcut>()
                .unwrap_or_else(|error| panic!("{accelerator} should parse: {error}"));
            assert!(
                !shortcut.mods.is_empty() || is_function_key(shortcut.key),
                "{accelerator} should be allowed"
            );
        }
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    #[test]
    fn native_move_rectangles_are_constrained_without_accumulating_delta() {
        for factor in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            for origin in [(0, 0), (3840, 240), (-2560, -1440)] {
                let area = PhysicalRect {
                    position: PhysicalPosition::from(origin),
                    size: PhysicalSize::new(2560, 1440),
                };
                let margin = (PET_MARGIN * factor).round() as i32;
                for scale in [0.24, 0.4, 0.6] {
                    let size = LogicalSize::new(PET_BASE_WIDTH * scale, PET_BASE_HEIGHT * scale)
                        .to_physical::<u32>(factor);
                    let min = PhysicalPosition::new(origin.0 + margin, origin.1 + margin);
                    let max = PhysicalPosition::new(
                        origin.0 + 2560 - margin - size.width as i32,
                        origin.1 + 1440 - size.height as i32,
                    );
                    for step in 0..1000 {
                        let target = if step % 2 == 0 {
                            PhysicalPosition::new(origin.0 - 10000, origin.1 - 10000)
                        } else {
                            PhysicalPosition::new(origin.0 + 10000, origin.1 + 10000)
                        };
                        assert_eq!(
                            clamp_pet_position(target, size, area, margin),
                            if step % 2 == 0 { min } else { max }
                        );
                    }
                    for target in [
                        min,
                        max,
                        PhysicalPosition::new(origin.0 + 600, origin.1 + 400),
                    ] {
                        assert_eq!(clamp_pet_position(target, size, area, margin), target);
                    }
                }
            }
        }
    }

    #[test]
    fn macos_drag_maps_client_points_to_the_frame_origin() {
        // The web view is anchored to the window frame, so the grab distance is client * scale
        // with no canvas inset: a click that never moves the cursor must reproduce the position.
        for factor in [1.0, 2.0] {
            for scale in [0.3, 0.4, 0.8] {
                for (client_x, client_y) in [(100.25, 130.75), (0.0, 391.0), (346.4, 46.2)] {
                    let offset = LogicalPosition::new(client_x * scale, client_y * scale);
                    let origin = LogicalPosition::new(900.4, 500.6);
                    let cursor = LogicalPosition::new(origin.x + offset.x, origin.y + offset.y);
                    let (position, _) = PetDrag { offset }.target(cursor, factor);
                    assert_eq!(
                        position,
                        PhysicalPosition::new(
                            (origin.x * factor).round() as i32,
                            (origin.y * factor).round() as i32,
                        )
                    );
                }
            }
        }
    }

    #[test]
    fn scaling_keeps_a_fixed_fractional_center() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1440, 900),
        };
        let mut position = PhysicalPosition::new(500, 350);
        let mut size = PhysicalSize::new(201, 201);
        let center = PhysicalPosition::new(600.5, 450.5);
        let mut previous = None;
        for _ in 0..10 {
            for percent in (20..=60).chain((20..=60).rev()) {
                let side = (PET_BASE_WIDTH * percent as f64 / 100.0).round() as u32;
                let anchor = resized_anchor(
                    position,
                    size,
                    PhysicalSize::new(side, side),
                    area,
                    24,
                    1.0,
                    previous,
                );
                position = anchor.position;
                size = anchor.size;
                previous = Some(anchor);
                assert!((position.x as f64 + side as f64 / 2.0 - center.x).abs() <= 0.5);
                assert!((position.y as f64 + side as f64 / 2.0 - center.y).abs() <= 0.5);
            }
        }
    }

    #[test]
    fn native_position_quantization_and_same_size_saves_do_not_accumulate_drift() {
        for factor in [1.0, 2.0] {
            let area = PhysicalRect {
                position: PhysicalPosition::new(0, 0),
                size: LogicalSize::new(1440.0, 900.0).to_physical(factor),
            };
            let mut position = LogicalPosition::new(500.0, 350.0).to_physical(factor);
            let mut size = LogicalSize::new(157.0, 157.0).to_physical(factor);
            let center = PhysicalPosition::new(578.5 * factor, 428.5 * factor);
            let mut previous = None;
            for _ in 0..20 {
                for tenth in (200..=600).chain((200..=600).rev()) {
                    let side = (PET_BASE_WIDTH * tenth as f64 / 1000.0).ceil();
                    for save in [false, true] {
                        let mut anchor = resized_anchor(
                            position,
                            size,
                            LogicalSize::new(side, side).to_physical(factor),
                            area,
                            (24.0 * factor) as i32,
                            factor,
                            previous,
                        );
                        let logical = anchor.position.to_logical::<f64>(factor);
                        anchor.position =
                            LogicalPosition::new(logical.x.round(), logical.y.round())
                                .to_physical(factor);
                        if save {
                            assert_eq!(anchor.position, position);
                        }
                        position = anchor.position;
                        size = anchor.size;
                        previous = Some(anchor);
                        assert!(
                            (position.x as f64 + size.width as f64 / 2.0 - center.x).abs()
                                <= factor / 2.0
                        );
                        assert!(
                            (position.y as f64 + size.height as f64 / 2.0 - center.y).abs()
                                <= factor / 2.0
                        );
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_frame_conversion_preserves_size_and_signed_monitor_coordinates() {
        use objc2_foundation::{NSPoint, NSRect, NSSize};

        for (position, factor, expected) in [
            ((200, 400), 1.0, (200.0, 182.0, 400.0)),
            ((200, 400), 2.0, (100.0, 582.0, 200.0)),
            ((-2800, -1600), 2.0, (-1400.0, 1582.0, 200.0)),
            ((-2800, 2400), 2.0, (-1400.0, -418.0, 200.0)),
            ((201, 401), 2.0, (100.5, 581.5, 200.0)),
        ] {
            assert_eq!(
                macos_pet_frame(
                    PhysicalRect {
                        position: PhysicalPosition::<i32>::from(position).cast(),
                        size: PhysicalSize::new(400.0, 400.0),
                    },
                    factor,
                    982.0
                ),
                NSRect::new(
                    NSPoint::new(expected.0, expected.1),
                    NSSize::new(expected.2, expected.2)
                ),
            );
        }
    }

    #[test]
    fn fractional_canvas_scaling_has_no_center_wobble() {
        for factor in [1.0, 2.0] {
            let area = PhysicalRect {
                position: PhysicalPosition::new(-2000, -1000),
                size: PhysicalSize::new(6000, 4000),
            };
            let mut rect = PhysicalRect {
                position: PhysicalPosition::new(500.3 * factor, 350.7 * factor),
                size: PhysicalSize::new(156.8 * factor, 156.8 * factor),
            };
            let center = PhysicalPosition::new(
                rect.position.x + rect.size.width / 2.0,
                rect.position.y + rect.size.height / 2.0,
            );
            let mut previous = None;
            for _ in 0..10 {
                for tenth in (200..=600).chain((200..=600).rev()) {
                    let side = PET_BASE_WIDTH * tenth as f64 / 1000.0 * factor;
                    let (next, anchor) = resized_canvas(
                        rect,
                        PhysicalSize::new(side, side),
                        area,
                        24,
                        factor,
                        previous,
                    );
                    assert!((next.position.x + side / 2.0 - center.x).abs() < 1e-9);
                    assert!((next.position.y + side / 2.0 - center.y).abs() < 1e-9);
                    let (saved, _) =
                        resized_canvas(next, next.size, area, 24, factor, Some(anchor));
                    assert_eq!(saved.position, next.position);
                    assert_eq!(saved.size, next.size);
                    rect = next;
                    previous = Some(anchor);
                }
            }
        }
    }

    #[test]
    fn fractional_canvas_edges_keep_directional_rules() {
        for factor in [1.0, 2.0] {
            for origin in [(0, 0), (-1920, -300)] {
                let area = PhysicalRect {
                    position: PhysicalPosition::from(origin),
                    size: PhysicalSize::new(1440, 900),
                };
                let margin = (24.0 * factor) as i32;
                let left = (area.position.x + margin) as f64;
                let right = (area.position.x + area.size.width as i32 - margin) as f64;
                let top = (area.position.y + margin) as f64;
                let bottom = (area.position.y + area.size.height as i32) as f64;
                for x in [left, left + 400.0, right - 78.4 * factor] {
                    for y in [top, top + 300.0, bottom - 78.4 * factor] {
                        let rect = PhysicalRect {
                            position: PhysicalPosition::new(x, y),
                            size: PhysicalSize::new(78.4 * factor, 78.4 * factor),
                        };
                        let (grown, anchor) = resized_canvas(
                            rect,
                            PhysicalSize::new(235.2 * factor, 235.2 * factor),
                            area,
                            margin,
                            factor,
                            None,
                        );
                        if (x - left).abs() < 1e-7 {
                            assert!((grown.position.x - left).abs() < 1e-7);
                        }
                        if (x + rect.size.width - right).abs() < 1e-7 {
                            assert!((grown.position.x + grown.size.width - right).abs() < 1e-7);
                        }
                        if (y - top).abs() < 1e-7 {
                            assert!((grown.position.y - top).abs() < 1e-7);
                        }
                        let (shrunk, _) =
                            resized_canvas(grown, rect.size, area, margin, factor, Some(anchor));
                        assert!(
                            (shrunk.position.x + shrunk.size.width / 2.0
                                - grown.position.x
                                - grown.size.width / 2.0)
                                .abs()
                                < 1e-7
                        );
                        if (y + rect.size.height - bottom).abs() < 1e-7 {
                            assert!((shrunk.position.y + shrunk.size.height - bottom).abs() < 1e-7);
                        } else {
                            assert!(
                                (shrunk.position.y + shrunk.size.height / 2.0
                                    - grown.position.y
                                    - grown.size.height / 2.0)
                                    .abs()
                                    < 1e-7
                            );
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn enclosing_native_frame_does_not_quantize_the_canvas() {
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        for x in [-1400.81, -0.01, 0.0, 400.13] {
            for tenth in 200..=600 {
                let scale = tenth as f64 / 1000.0;
                let canvas = NSRect::new(
                    NSPoint::new(x, x - 300.67),
                    NSSize::new(392.0 * scale, 392.0 * scale),
                );
                let frame = enclosing_frame(canvas);
                assert!(frame.origin.x <= canvas.origin.x + 1e-8);
                assert!(frame.origin.y <= canvas.origin.y + 1e-8);
                assert!(
                    frame.origin.x + frame.size.width >= canvas.origin.x + canvas.size.width - 1e-8
                );
                assert!(
                    frame.origin.y + frame.size.height
                        >= canvas.origin.y + canvas.size.height - 1e-8
                );
                let bounds_x = (frame.origin.x - canvas.origin.x) / scale;
                assert!((frame.origin.x - bounds_x * scale - x).abs() < 1e-9);
                assert_eq!(frame.size.width.fract(), 0.0);
                assert_eq!(frame.size.height.fract(), 0.0);
            }
        }
    }

    #[test]
    fn edge_transitions_preserve_the_other_axis_fractional_anchor() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1000, 800),
        };
        for (initial, expected) in [((24, 350), (125, 351)), ((350, 699), (351, 701))] {
            let grown = resized_anchor(
                PhysicalPosition::from(initial),
                PhysicalSize::new(101, 101),
                PhysicalSize::new(300, 300),
                area,
                24,
                1.0,
                None,
            );
            let shrunk = resized_anchor(
                grown.position,
                grown.size,
                PhysicalSize::new(99, 99),
                area,
                24,
                1.0,
                Some(grown),
            );
            assert_eq!(shrunk.position, PhysicalPosition::from(expected));
        }
    }

    #[test]
    fn screen_edges_reserve_top_and_side_margins_only() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 40),
            size: PhysicalSize::new(1440, 860),
        };
        let size = PhysicalSize::new(200, 200);
        for (requested, expected) in [
            ((-100, -100), (24, 64)),
            ((2000, -100), (1216, 64)),
            ((-100, 2000), (24, 700)),
            ((2000, 2000), (1216, 700)),
            ((600, 400), (600, 400)),
        ] {
            assert_eq!(
                clamp_pet_position(PhysicalPosition::from(requested), size, area, 24),
                PhysicalPosition::from(expected),
            );
        }
    }

    #[test]
    fn screen_bounds_support_negative_monitor_origins() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(-1920, -300),
            size: PhysicalSize::new(1920, 1200),
        };
        let size = PhysicalSize::new(200, 200);
        assert_eq!(
            clamp_pet_position(PhysicalPosition::new(-3000, -1000), size, area, 24),
            PhysicalPosition::new(-1896, -276),
        );
        assert_eq!(
            clamp_pet_position(PhysicalPosition::new(3000, 1000), size, area, 24),
            PhysicalPosition::new(-224, 700),
        );
    }

    #[test]
    fn margins_are_logical_pixels_at_each_display_scale() {
        for factor in [1.0, 1.25, 1.5, 2.0] {
            let area = PhysicalRect {
                position: PhysicalPosition::new(0, 0),
                size: LogicalSize::new(1440.0, 900.0).to_physical(factor),
            };
            let size = LogicalSize::new(200.0, 200.0).to_physical(factor);
            let margin = (PET_MARGIN * factor).round() as i32;
            let top_left =
                clamp_pet_position(PhysicalPosition::new(-1000, -1000), size, area, margin);
            let bottom_right =
                clamp_pet_position(PhysicalPosition::new(10000, 10000), size, area, margin);
            assert_eq!(top_left.x, margin);
            assert_eq!(top_left.y, margin);
            assert_eq!(
                area.size.width as i32 - bottom_right.x - size.width as i32,
                margin
            );
            assert_eq!(
                area.size.height as i32 - bottom_right.y - size.height as i32,
                0
            );
        }
    }

    #[test]
    fn edges_and_corners_follow_directional_anchors() {
        for factor in [1.0, 1.25, 1.5, 2.0] {
            for (origin_x, origin_y) in [(0.0, 0.0), (-1920.0, -300.0)] {
                let area = PhysicalRect {
                    position: LogicalPosition::new(origin_x, origin_y).to_physical(factor),
                    size: LogicalSize::new(1000.0, 800.0).to_physical(factor),
                };
                let margin = (24.0 * factor).round() as i32;
                let physical = |(x, y): (i32, i32)| {
                    LogicalPosition::new(origin_x + x as f64, origin_y + y as f64)
                        .to_physical::<i32>(factor)
                };
                for (initial, grown, shrunk) in [
                    ((24, 352), (24, 252), (124, 352)),
                    ((876, 352), (676, 252), (776, 352)),
                    ((452, 24), (352, 24), (452, 124)),
                    ((452, 700), (352, 500), (452, 700)),
                    ((24, 24), (24, 24), (124, 124)),
                    ((876, 24), (676, 24), (776, 124)),
                    ((24, 700), (24, 500), (124, 700)),
                    ((876, 700), (676, 500), (776, 700)),
                ] {
                    let mut position = physical(initial);
                    let mut size = LogicalSize::new(100.0, 100.0).to_physical(factor);
                    let mut previous = None;
                    for _ in 0..20 {
                        for (side, expected) in [
                            (300.0, grown),
                            (300.0, grown),
                            (100.0, shrunk),
                            (100.0, shrunk),
                        ] {
                            let anchor = resized_anchor(
                                position,
                                size,
                                LogicalSize::new(side, side).to_physical(factor),
                                area,
                                margin,
                                factor,
                                previous,
                            );
                            assert_eq!(
                                anchor.position,
                                physical(expected),
                                "edge {initial:?}, size {side}, factor {factor}"
                            );
                            assert_eq!(
                                clamp_pet_position(anchor.position, anchor.size, area, margin),
                                anchor.position
                            );
                            position = anchor.position;
                            size = anchor.size;
                            previous = Some(anchor);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn clipping_rebases_the_center_but_bottom_stays_attached() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1000, 800),
        };
        for (initial, expected) in [((30, 30), (124, 124)), ((450, 690), (450, 700))] {
            let grown = resized_anchor(
                PhysicalPosition::from(initial),
                PhysicalSize::new(100, 100),
                PhysicalSize::new(300, 300),
                area,
                24,
                1.0,
                None,
            );
            let shrunk = resized_anchor(
                grown.position,
                grown.size,
                PhysicalSize::new(100, 100),
                area,
                24,
                1.0,
                Some(grown),
            );
            assert_eq!(shrunk.position, PhysicalPosition::from(expected));
        }
    }

    #[test]
    fn moving_or_changing_dpi_invalidates_the_cached_anchor() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(1000, 800),
        };
        let previous = resized_anchor(
            PhysicalPosition::new(400, 300),
            PhysicalSize::new(100, 100),
            PhysicalSize::new(200, 200),
            area,
            24,
            1.0,
            None,
        );
        for (position, factor) in [
            (PhysicalPosition::new(500, 400), 1.0),
            (previous.position, 2.0),
        ] {
            let mut cached = previous;
            cached.point = PhysicalPosition::new(-5000.0, -5000.0);
            let anchor = resized_anchor(
                position,
                previous.size,
                PhysicalSize::new(100, 100),
                area,
                24,
                factor,
                Some(cached),
            );
            assert_eq!(
                anchor.position,
                PhysicalPosition::new(position.x + 50, position.y + 50)
            );
        }
    }

    #[test]
    fn undersized_work_area_does_not_invert_clamp_bounds() {
        let area = PhysicalRect {
            position: PhysicalPosition::new(0, 0),
            size: PhysicalSize::new(100, 100),
        };
        assert_eq!(
            clamp_pet_position(
                PhysicalPosition::new(-100, 1000),
                PhysicalSize::new(200, 200),
                area,
                24
            ),
            PhysicalPosition::new(24, 24),
        );
    }

    #[test]
    fn settings_window_grows_with_the_work_area() {
        // 2560x1600 at 150% scaling, in logical pixels.
        assert_eq!(
            settings_size_for_work_area(1706.666_666_7, 1018.666_666_7),
            (1058.0, 754.0)
        );
        // 1920x1080 at 100%: width stops at the cap, height stays proportional.
        assert_eq!(
            settings_size_for_work_area(1920.0, 1040.0),
            (1190.0, 770.0)
        );
    }

    #[test]
    fn settings_window_never_exceeds_a_tiny_work_area() {
        assert_eq!(settings_size_for_work_area(500.0, 400.0), (480.0, 368.0));
        assert_eq!(settings_size_for_work_area(0.0, 0.0), (480.0, 360.0));
    }
}
