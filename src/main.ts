import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check } from "@tauri-apps/plugin-updater";

import { applyTranslations, resolveLanguage, translate } from "./i18n";
import type { Language, LanguageSetting } from "./i18n";
import { initAccessories, equipAccessory } from "./accessories";
import { applySkin, DEFAULT_SKIN_ID, ensureUserSkinsLoaded } from "./skins";

const isTauri = "__TAURI_INTERNALS__" in window;
if (import.meta.env.DEV) {
  document.documentElement.classList.add("dev-build");
}
// Windows paints the pet inside a fixed full-work-area overlay window; hide the
// oversized host canvas until the overlay geometry arrives so nothing flashes.
const usesOverlayCanvas = isTauri && /Windows/i.test(navigator.userAgent);
if (usesOverlayCanvas) {
  document.documentElement.classList.add("is-windows");
}
// Dev override, e.g. /?skin=<id> — wins over the saved setting for this page load.
const skinOverride = new URLSearchParams(location.search).get("skin");
// Dev override, e.g. /?accessory=dragon — accessories are off by default.
const accessoryOverride = new URLSearchParams(location.search).get("accessory");

const banner = document.querySelector<HTMLElement>("#banner")!;
const bannerBtn = document.querySelector<HTMLButtonElement>("#banner-btn")!;
const badge = document.querySelector<HTMLElement>("#badge")!;
const settingsToggle = document.querySelector<HTMLButtonElement>("#settings-toggle")!;

let permissionTimer: number | undefined;
let settingsPreview: Window | null = null;
let focusRequest: Promise<void> | undefined;

// Canonical pet canvas state under the Windows overlay: work-area-relative CSS px.
const canvasView = { scale: 1, offset: { x: 0, y: 0 } };

const stage = document.querySelector<HTMLElement>("#stage")!;
const counter = document.querySelector<HTMLElement>("#tap-count")!;

// Never show an empty stage: apply the fallback pack while the saved setting loads.
initAccessories();
void applySkin(skinOverride ?? DEFAULT_SKIN_ID);

let armTimer: number | undefined;
let total = 0n;
let counterLanguage = resolveLanguage("system");
let countFormatter = new Intl.NumberFormat(counterLanguage, { useGrouping: false });

function renderCount() {
  const text = countFormatter.format(total);
  counter.textContent = text;
  // 340 keeps 10+ digits (0.63em tabular advance) inside the 220u count box.
  counter.style.setProperty("--counter-font-size", String(Math.min(34, 340 / text.length)));
  const label = `${translate(counterLanguage, "counter.total")}: ${text}`;
  counter.title = label;
  counter.setAttribute("aria-label", label);
}

function updateCount(value: string) {
  const next = BigInt(value);
  if (next < total) return;
  total = next;
  renderCount();
}

const ARM_DOWN_MS = 200;
const ARM_MIN_MS = 50;

type Hand = "left" | "right";

// Each launch starts on the left hand; a completed slap flips to the other one.
let nextHand: Hand = "left";
let armDownAt = 0;

function raiseArm() {
  if (armTimer !== undefined) window.clearTimeout(armTimer);
  armTimer = undefined;
  stage.dataset.hand = "up";
}

// Every press lands as its own slap, so a fast burst claps as fast as the keys
// arrive instead of draining a slow queue. The release event normally raises
// the hand at the physical key-up; ARM_DOWN_MS stays as the ceiling for presses
// nothing tracks a release for (macOS modifiers, lost events).
function strikeArm() {
  armDownAt = performance.now();
  stage.dataset.hand = nextHand;
  nextHand = nextHand === "left" ? "right" : "left";
  if (armTimer !== undefined) window.clearTimeout(armTimer);
  armTimer = window.setTimeout(raiseArm, ARM_DOWN_MS);
}

// A very quick tap still keeps ARM_MIN_MS of contact so the slap stays visible.
function releaseHand() {
  if (armTimer === undefined) return;
  const remaining = ARM_MIN_MS - (performance.now() - armDownAt);
  if (remaining <= 0) {
    raiseArm();
    return;
  }
  window.clearTimeout(armTimer);
  armTimer = window.setTimeout(raiseArm, remaining);
}

const BLINK_CLOSED_MS = 280;
const BLINK_GAP_MIN_MS = 2600;
const BLINK_GAP_MAX_MS = 6200;

// Blinking runs on its own clock: it never waits for the arm and the arm never waits for it.
function blink() {
  if (!document.hidden) {
    stage.dataset.eyes = "closed";
    window.setTimeout(() => {
      stage.dataset.eyes = "open";
    }, BLINK_CLOSED_MS);
  }
  window.setTimeout(blink, BLINK_GAP_MIN_MS + Math.random() * (BLINK_GAP_MAX_MS - BLINK_GAP_MIN_MS));
}

window.setTimeout(blink, BLINK_GAP_MIN_MS);

function tapHand() {
  if (document.hidden) return;
  strikeArm();
}

async function initInput() {
  await listen<{ ts: number; total: string }>("input:activity", (event) => {
    updateCount(event.payload.total);
    tapHand();
  });
  await listen("input:release", () => releaseHand());
  updateCount(await invoke<string>("get_input_count"));
}

if (isTauri) {
  void initInput().catch((error) => console.warn("failed to initialize pet input", error));
} else {
  function previewTap() {
    total += 1n;
    renderCount();
    tapHand();
  }
  const heldMouseButtons = new Set<number>();
  window.addEventListener("keydown", (event) => {
    if (!event.repeat) previewTap();
  });
  window.addEventListener("mousedown", (event) => {
    if (heldMouseButtons.has(event.button)) return;
    heldMouseButtons.add(event.button);
    previewTap();
  }, true);
  window.addEventListener("mouseup", (event) => heldMouseButtons.delete(event.button), true);
  window.addEventListener("mousemove", (event) => {
    for (const button of heldMouseButtons) {
      const mask = button === 1 ? 4 : button === 2 ? 2 : 1 << button;
      if ((event.buttons & mask) === 0) heldMouseButtons.delete(button);
    }
  }, true);
  window.addEventListener("blur", () => heldMouseButtons.clear());
}

document.addEventListener("visibilitychange", () => {
  if (document.hidden) {
    raiseArm();
    // A blink interrupted by hiding would otherwise stay closed until the throttled restore timer runs.
    stage.dataset.eyes = "open";
  } else if (isTauri) {
    void invoke<string>("get_input_count").then(updateCount)
      .catch((error) => console.warn("failed to refresh input count", error));
  }
});

if (isTauri) {
  window.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    void invoke("show_pet_context_menu").catch((error) =>
      console.warn("failed to open pet context menu", error),
    );
  });
}

settingsToggle.addEventListener("mousedown", (event) => event.stopPropagation());
settingsToggle.addEventListener("click", async () => {
  if (!isTauri) {
    if (settingsPreview && !settingsPreview.closed) {
      settingsPreview.close();
      settingsPreview = null;
    } else {
      settingsPreview = window.open("/settings.html", "tappo-settings", "popup,width=880,height=640");
    }
    return;
  }
  settingsToggle.disabled = true;
  try {
    await focusRequest;
    await invoke("toggle_settings_window");
  } catch (error) {
    console.warn("failed to toggle settings window", error);
  } finally {
    settingsToggle.disabled = false;
  }
});

type PermissionStatus = {
  accessibility: boolean;
  input_monitoring: boolean;
};

type SettingsView = {
  language: LanguageSetting;
  resolved: Language;
  skin: string;
  accessory: string;
  drag_disabled: boolean;
  hidden: boolean;
  opacity: number;
};

let dragDisabled = false;

function setPetOpacity(opacity: number) {
  document.documentElement.style.setProperty("--pet-opacity", String(opacity));
}

function setDragDisabled(disabled: boolean) {
  dragDisabled = disabled;
  document.documentElement.classList.toggle("drag-disabled", disabled);
}

function applyLanguage(view: Pick<SettingsView, "language" | "resolved">) {
  applyTranslations(document, view.resolved);
  counterLanguage = view.resolved;
  countFormatter = new Intl.NumberFormat(counterLanguage, { useGrouping: false });
  renderCount();
  const label = translate(view.resolved, "settings.toggle");
  settingsToggle.title = label;
  settingsToggle.setAttribute("aria-label", label);
}

function applySettingsView(view: SettingsView) {
  applyLanguage(view);
  setDragDisabled(view.drag_disabled);
  setPetOpacity(view.opacity);
  equipAccessory(accessoryOverride ?? view.accessory);
  void applySkin(skinOverride ?? view.skin);
}

async function refreshSettings() {
  if (!isTauri) {
    applyLanguage({ language: "system", resolved: resolveLanguage("system") });
    return;
  }
  try {
    applySettingsView(await invoke<SettingsView>("get_settings"));
  } catch (error) {
    console.warn("failed to load settings", error);
  }
}

async function refreshPermission() {
  if (!isTauri) {
    return;
  }
  try {
    const status = await invoke<PermissionStatus>("check_permissions");
    const missing = !status.input_monitoring;
    banner.hidden = !missing;
    if (!missing && permissionTimer !== undefined) {
      window.clearInterval(permissionTimer);
      permissionTimer = undefined;
    }
  } catch (error) {
    console.warn("permission check failed", error);
  }
}

type WindowsCanvas = { scale: number; offset: { x: number; y: number }; revision: number };
// Rust owns the clip region and the page owns the painted sprite, so every move
// has to reach both. `canvasPainted` is what the page actually rendered, which
// lets the next pointer interaction notice that the two drifted apart and put
// the sprite back inside its own clip region instead of vanishing.
const canvasPainted = { x: 0, y: 0 };
let canvasRevision = 0;

function applyCanvasScale(scale: number | null) {
  if (scale === null) return;
  document.documentElement.style.setProperty("--overlay-zoom", String(1 / scale));
  document.documentElement.classList.toggle("compact-canvas", 392 * scale <= 200);
}

function applyWindowsCanvas(canvas: WindowsCanvas | null) {
  if (!canvas || canvas.revision < canvasRevision) return;
  canvasRevision = canvas.revision;
  const root = document.documentElement;
  root.classList.add("windows-canvas");
  canvasView.scale = canvas.scale;
  canvasView.offset = { x: canvas.offset.x, y: canvas.offset.y };
  canvasPainted.x = canvas.offset.x;
  canvasPainted.y = canvas.offset.y;
  root.style.setProperty("--canvas-scale", String(canvas.scale));
  root.style.setProperty("--canvas-x", `${canvas.offset.x}px`);
  root.style.setProperty("--canvas-y", `${canvas.offset.y}px`);
  applyCanvasScale(canvas.scale);
}

async function resyncPetCanvas() {
  try {
    applyWindowsCanvas(await invoke<WindowsCanvas | null>("get_windows_pet_canvas"));
  } catch (error) {
    console.warn("failed to resync pet canvas", error);
  }
}

// Rust clips the overlay window in physical pixels while the sprite is laid out in
// CSS ones, and WebView2 folds the Windows text-size setting into the ratio between
// the two, so the page has to hand its own device pixel ratio over before anything
// is placed.
let reportedOverlayScale = 0;

async function syncOverlayScale() {
  if (!usesOverlayCanvas) return;
  const scale = window.devicePixelRatio;
  if (!Number.isFinite(scale) || scale <= 0 || scale === reportedOverlayScale) return;
  reportedOverlayScale = scale;
  try {
    await invoke("set_overlay_page_scale", { scale });
  } catch (error) {
    reportedOverlayScale = 0;
    console.warn("failed to report the overlay page scale", error);
  }
}

async function initCanvasScale() {
  try {
    await Promise.all([
      listen<number>("pet:canvas-scale", (event) => applyCanvasScale(event.payload)),
      listen<WindowsCanvas>("pet:windows-canvas", (event) => applyWindowsCanvas(event.payload)),
    ]);
    await syncOverlayScale();
    applyCanvasScale(await invoke<number | null>("get_pet_canvas_scale"));
    await resyncPetCanvas();
  } catch (error) {
    console.warn("failed to initialize pet canvas", error);
  }
  // A text-size or display-scale change rewrites devicePixelRatio and with it every
  // offset already painted; the reply re-stacks the clip region onto the new grid.
  window.addEventListener("resize", () => {
    void syncOverlayScale();
  });
}

if (isTauri) {
  void initCanvasScale();
  const pet = document.querySelector<HTMLElement>("#pet")!;
  type Point = { x: number; y: number };
  type Drag = {
    pointer: number;
    pending?: Point;
    frame?: number;
    moving: boolean;
    anchor: Point;
    started: boolean;
  };
  // Screen points the pointer must travel before the window may move; a click never repositions.
  const DRAG_THRESHOLD = 3;
  let drag: Drag | undefined;
  let dragQueue = Promise.resolve();

  function queueDrag(
    command: "start_pet_drag" | "drag_pet" | "end_pet_drag",
    args: { offset?: Point; cursor?: Point | null },
  ) {
    dragQueue = dragQueue
      .then(() => invoke<void>(command, args))
      .catch((error) => console.warn("failed to drag pet", error));
    return dragQueue;
  }

  function scheduleDrag(current: Drag) {
    if (current.frame !== undefined || current.moving) return;
    current.frame = requestAnimationFrame(() => {
      current.frame = undefined;
      const cursor = current.pending;
      current.pending = undefined;
      if (drag !== current || !cursor) return;
      current.moving = true;
      void queueDrag("drag_pet", { cursor }).then(() => {
        current.moving = false;
        if (drag === current && current.pending) scheduleDrag(current);
      });
    });
  }

  // Under the Windows overlay the pet never leaves this window: drags move the
  // CSS canvas offset locally, the clip region is lifted for the duration, and
  // the end command re-clamps and tightens everything in one round trip.
  type OverlayDrag = {
    pointer: number;
    anchor: Point;
    base: Point;
    started: boolean;
    offset: Point;
  };
  let overlayDrag: OverlayDrag | undefined;

  function clampOverlayOffset(offset: Point): Point {
    // Mirrors the Rust end-drag clamp; both work in work-area coordinates.
    const footprint = 392 * canvasView.scale;
    const margin = 24;
    return {
      x: Math.min(Math.max(offset.x, margin), Math.max(margin, window.innerWidth - footprint - margin)),
      y: Math.min(Math.max(offset.y, margin), Math.max(margin, window.innerHeight - footprint)),
    };
  }

  function setCanvasOffset(offset: Point) {
    const root = document.documentElement;
    root.style.setProperty("--canvas-x", `${offset.x}px`);
    root.style.setProperty("--canvas-y", `${offset.y}px`);
    canvasPainted.x = offset.x;
    canvasPainted.y = offset.y;
  }

  // The end-drag round trip is the moment the two copies are expected to differ,
  // so the watchdog must not mistake it for drift.
  let overlaySync: Promise<void> | undefined;

  function finishOverlayDrag() {
    if (!overlayDrag) return;
    const pointer = overlayDrag.pointer;
    const started = overlayDrag.started;
    const offset = overlayDrag.offset;
    overlayDrag = undefined;
    if (pet.hasPointerCapture(pointer)) pet.releasePointerCapture(pointer);
    overlaySync = invoke<WindowsCanvas | null>("end_overlay_pet_drag", {
      offset: started ? offset : null,
    })
      .then((canvas) => {
        applyWindowsCanvas(canvas);
        // Without a returned geometry the command bailed out early, so the clip
        // region still sits at the previous offset; fetch the canonical one.
        if (!canvas) return resyncPetCanvas();
      })
      .catch((error) => {
        console.warn("failed to finish pet drag", error);
        return resyncPetCanvas();
      })
      .finally(() => {
        overlaySync = undefined;
      });
  }

  function healPetCanvas() {
    if (overlayDrag || overlaySync || drag || !badge.hidden) return;
    if (!document.documentElement.classList.contains("windows-canvas")) return;
    if (
      Math.abs(canvasPainted.x - canvasView.offset.x) > 0.5 ||
      Math.abs(canvasPainted.y - canvasView.offset.y) > 0.5
    ) {
      void resyncPetCanvas();
    }
  }

  // A drag whose release never reached the page (the settings window stealing
  // the activation, a capture drop) leaves the sprite painted at its last local
  // offset while the clip region stays where Rust left it, and the region also
  // gates hit testing: the pet becomes invisible and unclickable at once. The
  // next press finishes that stale drag so Rust adopts its offset, and any other
  // mismatch is healed by adopting Rust's canonical geometry instead.
  window.addEventListener(
    "pointerdown",
    () => {
      if (overlayDrag) finishOverlayDrag();
      else healPetCanvas();
    },
    true,
  );
  window.setInterval(healPetCanvas, 2000);

  pet.addEventListener("pointerdown", (event) => {
    if (
      event.button !== 0 ||
      dragDisabled ||
      drag ||
      overlayDrag ||
      !badge.hidden ||
      !(event.target instanceof HTMLElement) ||
      !event.target.hasAttribute("data-pet-drag-region")
    ) return;
    event.preventDefault();
    if (document.documentElement.classList.contains("windows-canvas")) {
      const base = { x: canvasView.offset.x, y: canvasView.offset.y };
      overlayDrag = {
        pointer: event.pointerId,
        anchor: { x: event.screenX, y: event.screenY },
        base,
        started: false,
        offset: base,
      };
      pet.setPointerCapture(event.pointerId);
      return;
    }
    pet.setPointerCapture(event.pointerId);
    drag = {
      pointer: event.pointerId,
      moving: false,
      anchor: { x: event.screenX, y: event.screenY },
      started: false,
    };
  });

  // Moves and releases are window-level: the overlay click-activation dance
  // (settings window in front) can drop the pointer capture mid-drag, and the
  // drag must keep following the cursor even after it leaves the sprite box.
  window.addEventListener("pointermove", (event) => {
    if (overlayDrag) {
      if (event.pointerId !== overlayDrag.pointer) return;
      if ((event.buttons & 1) === 0) {
        finishOverlayDrag();
        return;
      }
      if (!pet.hasPointerCapture(overlayDrag.pointer)) {
        pet.setPointerCapture(event.pointerId);
      }
      if (!overlayDrag.started) {
        const travel =
          Math.abs(event.screenX - overlayDrag.anchor.x) +
          Math.abs(event.screenY - overlayDrag.anchor.y);
        if (travel < DRAG_THRESHOLD) return;
        overlayDrag.started = true;
        void invoke("begin_overlay_pet_drag")
          .catch((error) => console.warn("failed to start pet drag", error));
      }
      overlayDrag.offset = clampOverlayOffset({
        x: overlayDrag.base.x + (event.screenX - overlayDrag.anchor.x),
        y: overlayDrag.base.y + (event.screenY - overlayDrag.anchor.y),
      });
      setCanvasOffset(overlayDrag.offset);
      return;
    }
    if (!drag || event.pointerId !== drag.pointer) return;
    if ((event.buttons & 1) === 0) {
      finishDrag(null);
      return;
    }
    if (!drag.started) {
      const travel =
        Math.abs(event.screenX - drag.anchor.x) + Math.abs(event.screenY - drag.anchor.y);
      if (travel < DRAG_THRESHOLD) return;
      drag.started = true;
      void queueDrag("start_pet_drag", { offset: { x: event.clientX, y: event.clientY } });
    }
    drag.pending = { x: event.screenX, y: event.screenY };
    scheduleDrag(drag);
  });

  function finishDrag(cursor: Point | null) {
    if (!drag) return;
    const pointer = drag.pointer;
    const final = drag.started ? cursor : null;
    if (drag.frame !== undefined) cancelAnimationFrame(drag.frame);
    drag = undefined;
    if (pet.hasPointerCapture(pointer)) pet.releasePointerCapture(pointer);
    void queueDrag("end_pet_drag", { cursor: final });
  }

  function endDrag(event: PointerEvent) {
    if (overlayDrag && event.pointerId === overlayDrag.pointer) {
      finishOverlayDrag();
      return;
    }
    if (event.pointerId === drag?.pointer) {
      finishDrag(event.type === "pointerup" ? { x: event.screenX, y: event.screenY } : null);
    }
  }

  window.addEventListener("pointerup", endDrag);
  window.addEventListener("pointercancel", endDrag);
  // Overlay drags survive activation-induced capture drops: they end on the
  // button release (window pointerup / a buttons==0 move), never on a spurious
  // lostpointercapture, which the activation bounce can fire mid-drag.
  pet.addEventListener("lostpointercapture", (event) => {
    if (overlayDrag) return;
    endDrag(event);
  });
  // The native drag path must end when the window deactivates. The Windows
  // overlay knows nothing about the window's activation either way: clicking
  // the pet while our settings window holds the foreground click-activates
  // the overlay for a moment, and the foreground bounce back deactivates it
  // again mid-drag. Pointer capture plus pointercancel/lostpointercapture
  // already end overlay drags on real interruptions, so an activation blur
  // must not cancel one.
  window.addEventListener("blur", () => {
    finishDrag(null);
    if (!document.documentElement.classList.contains("windows-canvas")) {
      finishOverlayDrag();
    }
  });

  // Overlay windows span the whole work area, so focus follows the pet canvas
  // itself rather than the page: hovering other apps must not steal their focus.
  pet.addEventListener("pointerenter", () => {
    if (!badge.hidden || focusRequest) return;
    focusRequest = invoke<void>("focus_pet")
      .catch((error) => {
        console.warn("failed to focus pet window", error);
      })
      .finally(() => {
        focusRequest = undefined;
      });
  });

  listen<boolean>("ui:click-through", (event) => {
    badge.hidden = !event.payload;
    if (event.payload) {
      finishDrag(null);
      finishOverlayDrag();
    }
  });

  bannerBtn.addEventListener("click", () => {
    void invoke("request_input_monitoring");
  });

  listen<SettingsView>("settings:changed", (event) => applySettingsView(event.payload));
  listen("user-skins:changed", () => {
    void ensureUserSkinsLoaded(true);
  });
  listen<number>("pet:opacity", (event) => setPetOpacity(event.payload));

  void refreshSettings();
  void refreshPermission();
  permissionTimer = window.setInterval(refreshPermission, 3000);
  window.addEventListener("focus", () => void refreshPermission());

  // Headless check so the gear tile can hint at a waiting update; the settings
  // window runs the real check and the in-place install.
  const refreshUpdateBadge = async () => {
    try {
      if (await check()) settingsToggle.classList.add("update-available");
    } catch {
      // Offline or no release manifest yet; the settings page retries on open.
    }
  };
  window.setTimeout(() => void refreshUpdateBadge(), 1500);
  window.setInterval(() => void refreshUpdateBadge(), 6 * 60 * 60 * 1000);
} else {
  applyLanguage({ language: "system", resolved: resolveLanguage("system") });
  equipAccessory(accessoryOverride);
}
