import { translate } from "./i18n";
import type { Language } from "./i18n";
import { listSkins } from "./skins";
import type { Eyes, Hand, LayerName, SkinPack } from "./skins";

export type PlaygroundController = {
  refreshLanguage: () => void;
  setActive: (active: boolean) => void;
};

type PlaygroundOptions = {
  getLanguage: () => Language;
};

type PlaygroundLayer = Exclude<LayerName, "image">;
type LayerKind = "head" | "body";
type LayerRow = {
  row: HTMLDivElement;
  toggle: HTMLInputElement;
  indexInput: HTMLInputElement;
  stepDown: HTMLButtonElement;
  stepUp: HTMLButtonElement;
  name: HTMLElement;
};

const BUILTIN_PET_IDS = ["xigerika", "moning"] as const;
const LAYERS: PlaygroundLayer[] = ["head1", "head2", "body1", "body2", "body3"];
const LAYER_GROUPS: { key: string; layers: PlaygroundLayer[] }[] = [
  { key: "playground.group.blink", layers: ["head1", "head2"] },
  { key: "playground.group.arm", layers: ["body1", "body2", "body3"] },
];
const LAYER_KIND: Record<PlaygroundLayer, LayerKind> = {
  head1: "head",
  head2: "head",
  body1: "body",
  body2: "body",
  body3: "body",
};
const DEFAULT_DISPLAY: Record<PlaygroundLayer, boolean> = {
  head1: true,
  head2: true,
  body1: true,
  body2: true,
  body3: true,
};
const DEFAULT_INDEX: Record<PlaygroundLayer, number> = {
  head1: 1,
  head2: 1,
  body1: 2,
  body2: 2,
  body3: 2,
};
const BLINK_CLOSED_MS = 280;
const TAP_DOWN_MS = 200;
const BLINK_MIN_SECONDS = 0.2;
const BLINK_MAX_SECONDS = 3;
const BLINK_DEFAULT_SECONDS = 1.5;
const INDEX_MIN = 0;
const INDEX_MAX = 99;
const COACH_STORAGE_KEY = "frank-tappo.playground.coach.v1";

type CoachSide = "top" | "right" | "bottom" | "left";
type CoachStep = {
  target: string;
  placement: CoachSide;
  titleKey: string;
  bodyKey: string;
};
const COACH_STEPS: CoachStep[] = [
  {
    target: ".playground-preview-card",
    placement: "right",
    titleKey: "playground.coach.step1.title",
    bodyKey: "playground.coach.step1.body",
  },
  {
    target: ".pg-layers-card",
    placement: "left",
    titleKey: "playground.coach.step2.title",
    bodyKey: "playground.coach.step2.body",
  },
  {
    target: ".pg-blink-card",
    placement: "left",
    titleKey: "playground.coach.step3.title",
    bodyKey: "playground.coach.step3.body",
  },
];

function readCoachSeen(): boolean {
  try {
    return window.localStorage.getItem(COACH_STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

type PlaygroundState = {
  petId: string;
  count: number;
  hand: Hand;
  eyes: Eyes;
  nextHand: "left" | "right";
  blinkSeconds: number;
  display: Record<PlaygroundLayer, boolean>;
  index: Record<PlaygroundLayer, number>;
};

export function initPlayground(options: PlaygroundOptions): PlaygroundController {
  const petsRoot = document.querySelector<HTMLElement>("#playground-pets")!;
  const guideButton = document.querySelector<HTMLButtonElement>("#playground-guide")!;
  const resetButton = document.querySelector<HTMLButtonElement>("#playground-reset")!;
  const stage = document.querySelector<HTMLButtonElement>("#playground-stage")!;
  const art = document.querySelector<HTMLElement>("#pg-art")!;
  const counter = document.querySelector<HTMLElement>("#pg-count")!;
  const empty = document.querySelector<HTMLElement>("#pg-empty")!;
  const handState = document.querySelector<HTMLElement>("#pg-hand-state")!;
  const eyeState = document.querySelector<HTMLElement>("#pg-eye-state")!;
  const handStateBox = handState.closest<HTMLElement>(".pg-state")!;
  const eyeStateBox = eyeState.closest<HTMLElement>(".pg-state")!;
  const tapButton = document.querySelector<HTMLButtonElement>("#playground-tap")!;
  const layersRoot = document.querySelector<HTMLElement>("#playground-layers")!;
  const blinkInput = document.querySelector<HTMLInputElement>("#playground-blink")!;
  const blinkValue = document.querySelector<HTMLElement>("#playground-blink-value")!;
  const blinkNow = document.querySelector<HTMLButtonElement>("#playground-blink-now")!;
  const zTip = document.querySelector<HTMLButtonElement>("#pg-z-tip")!;
  const zTipBubble = document.querySelector<HTMLElement>("#pg-z-tip-bubble")!;
  const windowClose = document.querySelector<HTMLElement>(".window-close");
  const pagesRoot = document.querySelector<HTMLElement>(".pages");
  const coachRoot = document.querySelector<HTMLElement>("#playground-coach")!;
  const coachSpot = document.querySelector<HTMLElement>("#pg-coach-spot")!;
  const coachBubble = document.querySelector<HTMLElement>("#pg-coach-bubble")!;
  const coachTitle = document.querySelector<HTMLElement>("#pg-coach-title")!;
  const coachBody = document.querySelector<HTMLElement>("#pg-coach-body")!;
  const coachStep = document.querySelector<HTMLElement>("#pg-coach-step")!;
  const coachSkip = document.querySelector<HTMLButtonElement>("#pg-coach-skip")!;
  const coachBack = document.querySelector<HTMLButtonElement>("#pg-coach-back")!;
  const coachNext = document.querySelector<HTMLButtonElement>("#pg-coach-next")!;
  const coachBlockTop = coachRoot.querySelector<HTMLElement>('[data-coach-block="top"]')!;
  const coachBlockBottom = coachRoot.querySelector<HTMLElement>('[data-coach-block="bottom"]')!;
  const coachBlockLeft = coachRoot.querySelector<HTMLElement>('[data-coach-block="left"]')!;
  const coachBlockRight = coachRoot.querySelector<HTMLElement>('[data-coach-block="right"]')!;

  const allPacks = listSkins();
  const availablePacks = BUILTIN_PET_IDS.map((id) =>
    allPacks.find((pack) => pack.id === id),
  ).filter((pack): pack is SkinPack => Boolean(pack));

  const state: PlaygroundState = {
    petId: availablePacks[0]?.id ?? "xigerika",
    count: 0,
    hand: "up",
    eyes: "open",
    nextHand: "left",
    blinkSeconds: BLINK_DEFAULT_SECONDS,
    display: { ...DEFAULT_DISPLAY },
    index: { ...DEFAULT_INDEX },
  };

  let language = options.getLanguage();
  let active = false;
  let handTimer: number | undefined;
  let blinkGapTimer: number | undefined;
  let blinkCloseTimer: number | undefined;
  let coachSeen = readCoachSeen();
  let coachOpen = false;
  let coachIndex = 0;
  let coachReturnFocus: HTMLElement | null = null;
  let coachFrame: number | undefined;
  let coachInstantFrame: number | undefined;

  function t(key: string, values?: Record<string, string>): string {
    let text = translate(language, key);
    if (values) {
      for (const [name, value] of Object.entries(values)) {
        text = text.replace(`{${name}}`, value);
      }
    }
    return text;
  }

  function packName(pack: SkinPack): string {
    const { name } = pack.manifest;
    if (language === "zh") return name.zh ?? name.en ?? pack.id;
    return name.en ?? name.zh ?? pack.id;
  }

  const layerImages = new Map<PlaygroundLayer, HTMLImageElement>();
  for (const image of art.querySelectorAll<HTMLImageElement>("img[data-layer]")) {
    layerImages.set(image.dataset.layer as PlaygroundLayer, image);
  }

  const petButtons = new Map<string, { button: HTMLButtonElement; name: HTMLElement }>();
  for (const pack of availablePacks) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "pg-pet";
    button.dataset.pet = pack.id;
    button.setAttribute("aria-pressed", "false");
    const thumb = document.createElement("img");
    thumb.className = "pg-pet-thumb";
    thumb.src = pack.previewUrl;
    thumb.alt = "";
    thumb.draggable = false;
    const name = document.createElement("span");
    name.className = "pg-pet-name";
    button.append(thumb, name);
    button.addEventListener("click", () => switchPet(pack.id));
    petsRoot.append(button);
    petButtons.set(pack.id, { button, name });
  }

  const layerRows = new Map<PlaygroundLayer, LayerRow>();
  const layerGroups = new Map<string, HTMLDivElement>();

  function buildLayerRow(layer: PlaygroundLayer): HTMLDivElement {
    const row = document.createElement("div");
    row.className = "pg-layer-row";
    row.dataset.layer = layer;
    row.dataset.kind = LAYER_KIND[layer];

    const title = document.createElement("div");
    title.className = "pg-layer-title";
    const dot = document.createElement("span");
    dot.className = "pg-layer-dot";
    dot.setAttribute("aria-hidden", "true");
    const name = document.createElement("span");
    name.className = "pg-layer-name";
    title.append(dot, name);

    const indexControl = document.createElement("div");
    indexControl.className = "pg-index";
    const stepDown = document.createElement("button");
    stepDown.type = "button";
    stepDown.className = "pg-index-btn";
    stepDown.innerHTML =
      '<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>';
    const indexInput = document.createElement("input");
    indexInput.className = "pg-index-input";
    indexInput.type = "number";
    indexInput.min = String(INDEX_MIN);
    indexInput.max = String(INDEX_MAX);
    indexInput.step = "1";
    indexInput.inputMode = "numeric";
    indexInput.value = String(state.index[layer]);
    const stepUp = document.createElement("button");
    stepUp.type = "button";
    stepUp.className = "pg-index-btn";
    stepUp.innerHTML =
      '<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7M6 2.5v7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>';
    indexControl.append(stepDown, indexInput, stepUp);

    const toggleLabel = document.createElement("label");
    toggleLabel.className = "pg-toggle";
    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.setAttribute("role", "switch");
    toggle.checked = state.display[layer];
    toggleLabel.append(toggle);

    row.append(title, indexControl, toggleLabel);
    layerRows.set(layer, { row, toggle, indexInput, stepDown, stepUp, name });

    toggle.addEventListener("change", () => {
      state.display[layer] = toggle.checked;
      render();
    });

    const stepIndex = (delta: number) => {
      state.index[layer] = Math.min(INDEX_MAX, Math.max(INDEX_MIN, state.index[layer] + delta));
      indexInput.value = String(state.index[layer]);
      render();
    };
    stepDown.addEventListener("click", () => stepIndex(-1));
    stepUp.addEventListener("click", () => stepIndex(1));

    indexInput.addEventListener("input", () => {
      const raw = indexInput.value.trim();
      if (raw === "") return;
      const value = Number(raw);
      if (!Number.isFinite(value) || !Number.isInteger(value)) return;
      state.index[layer] = Math.min(INDEX_MAX, Math.max(INDEX_MIN, value));
      render();
    });

    indexInput.addEventListener("change", () => {
      const raw = indexInput.value.trim();
      if (raw !== "") {
        const value = Number(raw);
        if (Number.isFinite(value)) {
          state.index[layer] = Math.min(INDEX_MAX, Math.max(INDEX_MIN, Math.round(value)));
        }
      }
      indexInput.value = String(state.index[layer]);
      render();
    });

    return row;
  }

  for (const { key, layers } of LAYER_GROUPS) {
    const group = document.createElement("div");
    group.className = "pg-layer-group";
    group.setAttribute("role", "group");
    for (const layer of layers) group.append(buildLayerRow(layer));
    layersRoot.append(group);
    layerGroups.set(key, group);
  }

  function currentPack(): SkinPack | undefined {
    return availablePacks.find((pack) => pack.id === state.petId) ?? availablePacks[0];
  }

  function applyPack() {
    const pack = currentPack();
    if (!pack) return;
    const { canvas, display } = pack.manifest;
    for (const layer of LAYERS) {
      const image = layerImages.get(layer);
      if (!image) continue;
      const url = pack.layers[layer];
      if (url) {
        if (image.getAttribute("src") !== url) image.src = url;
        image.hidden = false;
      } else {
        image.removeAttribute("src");
        image.hidden = true;
      }
    }
    art.style.setProperty("--pg-aspect", `${canvas.width} / ${canvas.height}`);
    art.style.setProperty("--pg-drop-ratio", String(display.drop / canvas.width));
    art.classList.toggle("is-pixelated", display.width > canvas.width);
    for (const [id, entry] of petButtons) {
      entry.button.setAttribute("aria-pressed", String(id === state.petId));
    }
    stage.dataset.pet = state.petId;
  }

  function computeVisibility(): Record<PlaygroundLayer, boolean> {
    return {
      head1: state.display.head1 && state.eyes === "open",
      head2: state.display.head2 && state.eyes === "closed",
      body1: state.display.body1 && state.hand === "up",
      body2: state.display.body2 && state.hand === "left",
      body3: state.display.body3 && state.hand === "right",
    };
  }

  function renderStates() {
    const handAlert = state.hand !== "up";
    const handKey =
      state.hand === "left"
        ? "playground.state.body.left"
        : state.hand === "right"
          ? "playground.state.body.right"
          : "playground.state.body.rest";
    const eyeClosed = state.eyes === "closed";
    handState.textContent = t(handKey);
    handStateBox.classList.toggle("is-alert", handAlert);
    eyeState.textContent = t(eyeClosed ? "playground.state.eyes.closed" : "playground.state.eyes.open");
    eyeStateBox.classList.toggle("is-alert", eyeClosed);
  }

  function render() {
    const visible = computeVisibility();
    for (const layer of LAYERS) {
      const image = layerImages.get(layer);
      if (image) {
        image.style.visibility = visible[layer] ? "visible" : "hidden";
        image.style.zIndex = String(state.index[layer]);
      }
      const entry = layerRows.get(layer);
      if (entry) {
        entry.row.classList.toggle("is-live", visible[layer]);
        entry.row.classList.toggle("is-off", !state.display[layer]);
      }
    }
    const anyVisible = LAYERS.some((layer) => visible[layer]);
    empty.hidden = anyVisible;
    stage.dataset.hand = state.hand;
    stage.dataset.eyes = state.eyes;
    renderStates();
  }

  function renderBlinkValue() {
    blinkValue.textContent = t("playground.blink.value", {
      value: state.blinkSeconds.toFixed(1),
    });
  }

  function positionZTip() {
    const tipRect = zTip.getBoundingClientRect();
    const width = zTipBubble.offsetWidth;
    const height = zTipBubble.offsetHeight;
    const margin = 8;
    const gap = 7;
    let left = tipRect.left + tipRect.width / 2 - width / 2;
    left = Math.min(window.innerWidth - width - margin, Math.max(margin, left));
    const top = Math.max(margin, tipRect.top - height - gap);
    const closeRect = windowClose?.getBoundingClientRect();
    if (closeRect && top < closeRect.bottom && left + width > closeRect.left) {
      left = Math.max(margin, closeRect.left - width - margin);
    }
    const arrowX = Math.min(width - 14, Math.max(14, tipRect.left + tipRect.width / 2 - left));
    zTipBubble.style.setProperty("--pg-z-tip-x", `${left}px`);
    zTipBubble.style.setProperty("--pg-z-tip-y", `${top}px`);
    zTipBubble.style.setProperty("--pg-z-tip-arrow-x", `${arrowX}px`);
  }

  function getCoachTarget(): HTMLElement | null {
    return document.querySelector<HTMLElement>(COACH_STEPS[coachIndex].target);
  }

  function coachFocusable(): HTMLElement[] {
    const target = getCoachTarget();
    const targetFocusable = target
      ? Array.from(
          target.querySelectorAll<HTMLElement>(
            'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
          ),
        ).filter((element) => element.getClientRects().length > 0)
      : [];
    const bubbleFocusable = [coachSkip, coachBack, coachNext].filter((button) => !button.hidden);
    return [...targetFocusable, ...bubbleFocusable];
  }

  function positionCoach() {
    const step = COACH_STEPS[coachIndex];
    const target = getCoachTarget();
    if (!target) return;
    target.scrollIntoView({ block: "nearest", inline: "nearest" });
    const rect = target.getBoundingClientRect();
    const pad = 5;
    const spotLeft = rect.left - pad;
    const spotTop = rect.top - pad;
    const spotWidth = rect.width + pad * 2;
    const spotHeight = rect.height + pad * 2;
    const spotRight = spotLeft + spotWidth;
    const spotBottom = spotTop + spotHeight;
    const radius = parseFloat(getComputedStyle(target).borderTopLeftRadius) || 12;
    coachSpot.style.left = `${spotLeft}px`;
    coachSpot.style.top = `${spotTop}px`;
    coachSpot.style.width = `${spotWidth}px`;
    coachSpot.style.height = `${spotHeight}px`;
    coachSpot.style.borderRadius = `${radius + pad}px`;
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const placeBlock = (
      block: HTMLElement,
      left: number,
      top: number,
      width: number,
      height: number,
    ) => {
      block.style.left = `${left}px`;
      block.style.top = `${top}px`;
      block.style.width = `${Math.max(0, width)}px`;
      block.style.height = `${Math.max(0, height)}px`;
    };
    placeBlock(coachBlockTop, 0, 0, viewportWidth, spotTop);
    placeBlock(coachBlockBottom, 0, spotBottom, viewportWidth, viewportHeight - spotBottom);
    placeBlock(coachBlockLeft, 0, spotTop, spotLeft, spotHeight);
    placeBlock(coachBlockRight, spotRight, spotTop, viewportWidth - spotRight, spotHeight);

    const width = coachBubble.offsetWidth;
    const height = coachBubble.offsetHeight;
    const gap = 14;
    const margin = 12;
    const centerX = spotLeft + (spotWidth - width) / 2;
    const centerY = spotTop + (spotHeight - height) / 2;
    const positions: Record<CoachSide, { x: number; y: number }> = {
      right: { x: spotLeft + spotWidth + gap, y: centerY },
      left: { x: spotLeft - gap - width, y: centerY },
      bottom: { x: centerX, y: spotTop + spotHeight + gap },
      top: { x: centerX, y: spotTop - gap - height },
    };
    const fits = (position: { x: number; y: number }) =>
      position.x >= margin &&
      position.y >= margin &&
      position.x + width <= window.innerWidth - margin &&
      position.y + height <= window.innerHeight - margin;
    const fallbackOrder: CoachSide[] = ["right", "left", "bottom", "top"];
    const order = [step.placement, ...fallbackOrder].filter(
      (side, index, list) => list.indexOf(side) === index,
    );
    const side = order.find((item) => fits(positions[item])) ?? order[0];
    const raw = positions[side];
    const x = Math.min(window.innerWidth - margin - width, Math.max(margin, raw.x));
    const y = Math.min(window.innerHeight - margin - height, Math.max(margin, raw.y));
    coachBubble.dataset.side = side;
    coachBubble.style.left = `${x}px`;
    coachBubble.style.top = `${y}px`;
    const targetCenterX = rect.left + rect.width / 2;
    const targetCenterY = rect.top + rect.height / 2;
    if (side === "left" || side === "right") {
      const arrowY = Math.min(height - 18, Math.max(18, targetCenterY - y));
      coachBubble.style.setProperty("--pg-coach-arrow-y", `${arrowY}px`);
    } else {
      const arrowX = Math.min(width - 18, Math.max(18, targetCenterX - x));
      coachBubble.style.setProperty("--pg-coach-arrow-x", `${arrowX}px`);
    }
  }

  function renderCoach() {
    if (!coachOpen) return;
    const step = COACH_STEPS[coachIndex];
    const last = coachIndex === COACH_STEPS.length - 1;
    coachTitle.textContent = t(step.titleKey);
    coachBody.textContent = t(step.bodyKey);
    coachStep.textContent = `${coachIndex + 1} / ${COACH_STEPS.length}`;
    coachSkip.textContent = t("playground.coach.skip");
    coachBack.textContent = t("playground.coach.back");
    coachBack.hidden = coachIndex === 0;
    coachNext.textContent = t(last ? "playground.coach.done" : "playground.coach.next");
    if (coachBack.hidden && document.activeElement === coachBack) {
      coachNext.focus({ preventScroll: true });
    }
    positionCoach();
  }

  function startCoach(force = false, returnFocus?: HTMLElement | null) {
    if (!active || coachOpen || (!force && coachSeen)) return;
    coachOpen = true;
    coachIndex = 0;
    coachReturnFocus =
      returnFocus ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
    if (coachInstantFrame !== undefined) {
      window.cancelAnimationFrame(coachInstantFrame);
      coachInstantFrame = undefined;
    }
    pagesRoot?.classList.add("is-coach-locked");
    coachRoot.classList.add("is-instant");
    coachRoot.hidden = false;
    renderCoach();
    void coachRoot.offsetWidth;
    coachNext.focus({ preventScroll: true });
    coachInstantFrame = window.requestAnimationFrame(() => {
      coachInstantFrame = undefined;
      coachRoot.classList.remove("is-instant");
    });
  }

  function stopCoach(markSeen: boolean) {
    if (!coachOpen) return;
    coachOpen = false;
    pagesRoot?.classList.remove("is-coach-locked");
    if (coachInstantFrame !== undefined) {
      window.cancelAnimationFrame(coachInstantFrame);
      coachInstantFrame = undefined;
    }
    coachRoot.classList.remove("is-instant");
    coachRoot.hidden = true;
    coachIndex = 0;
    if (markSeen) {
      coachSeen = true;
      try {
        window.localStorage.setItem(COACH_STORAGE_KEY, "1");
      } catch {
        // Storage can be unavailable; keep it hidden for this session.
      }
      const tab = document.querySelector<HTMLElement>('.tab[data-page="playground"]');
      const focusTarget = coachReturnFocus && coachReturnFocus !== document.body ? coachReturnFocus : tab;
      focusTarget?.focus({ preventScroll: true });
    }
    coachReturnFocus = null;
  }

  function goCoach(delta: number) {
    const next = coachIndex + delta;
    if (next < 0 || next >= COACH_STEPS.length) return;
    coachIndex = next;
    renderCoach();
  }

  function updateBlinkProgress() {
    const min = Number(blinkInput.min);
    const max = Number(blinkInput.max);
    const ratio = (Number(blinkInput.value) - min) / (max - min || 1);
    blinkInput.style.setProperty(
      "--range-progress",
      `${Math.max(0, Math.min(1, ratio)) * 100}%`,
    );
  }

  function syncControls() {
    counter.textContent = String(state.count);
    for (const layer of LAYERS) {
      const entry = layerRows.get(layer);
      if (!entry) continue;
      entry.toggle.checked = state.display[layer];
      entry.indexInput.value = String(state.index[layer]);
    }
    blinkInput.value = String(state.blinkSeconds);
    updateBlinkProgress();
    renderBlinkValue();
  }

  function clearHandTimer() {
    if (handTimer !== undefined) {
      window.clearTimeout(handTimer);
      handTimer = undefined;
    }
  }

  function clearBlinkTimers() {
    if (blinkGapTimer !== undefined) {
      window.clearTimeout(blinkGapTimer);
      blinkGapTimer = undefined;
    }
    if (blinkCloseTimer !== undefined) {
      window.clearTimeout(blinkCloseTimer);
      blinkCloseTimer = undefined;
    }
  }

  function scheduleBlink() {
    if (!active) return;
    if (blinkGapTimer !== undefined) window.clearTimeout(blinkGapTimer);
    blinkGapTimer = window.setTimeout(() => {
      blinkGapTimer = undefined;
      blink();
    }, Math.round(state.blinkSeconds * 1000));
  }

  function blink() {
    if (!active || state.eyes === "closed") return;
    if (blinkGapTimer !== undefined) {
      window.clearTimeout(blinkGapTimer);
      blinkGapTimer = undefined;
    }
    state.eyes = "closed";
    render();
    blinkCloseTimer = window.setTimeout(() => {
      blinkCloseTimer = undefined;
      state.eyes = "open";
      render();
      if (active) scheduleBlink();
    }, BLINK_CLOSED_MS);
  }

  function resetInteraction() {
    clearHandTimer();
    clearBlinkTimers();
    state.count = 0;
    state.hand = "up";
    state.eyes = "open";
    state.nextHand = "left";
  }

  function switchPet(id: string) {
    const pack = availablePacks.find((item) => item.id === id);
    if (!pack || pack.id === state.petId) return;
    state.petId = pack.id;
    resetInteraction();
    counter.textContent = String(state.count);
    applyPack();
    render();
    if (active) scheduleBlink();
  }

  function resetPlayground() {
    resetInteraction();
    state.blinkSeconds = BLINK_DEFAULT_SECONDS;
    for (const layer of LAYERS) {
      state.display[layer] = DEFAULT_DISPLAY[layer];
      state.index[layer] = DEFAULT_INDEX[layer];
    }
    syncControls();
    render();
    if (active) scheduleBlink();
  }

  function simulateTap() {
    if (!active) return;
    state.count += 1;
    counter.textContent = String(state.count);
    state.hand = state.nextHand;
    state.nextHand = state.nextHand === "left" ? "right" : "left";
    render();
    clearHandTimer();
    handTimer = window.setTimeout(() => {
      handTimer = undefined;
      state.hand = "up";
      render();
    }, TAP_DOWN_MS);
  }

  resetButton.addEventListener("click", resetPlayground);
  guideButton.addEventListener("click", () => startCoach(true, guideButton));
  zTip.addEventListener("pointerenter", positionZTip);
  zTip.addEventListener("focus", positionZTip);
  coachSkip.addEventListener("click", () => stopCoach(true));
  coachBack.addEventListener("click", () => goCoach(-1));
  coachNext.addEventListener("click", () => {
    if (coachIndex === COACH_STEPS.length - 1) {
      stopCoach(true);
      return;
    }
    goCoach(1);
  });
  document.addEventListener("keydown", (event) => {
    if (!coachOpen) return;
    if (event.key === "Escape") {
      event.preventDefault();
      stopCoach(true);
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      const target = getCoachTarget();
      if (target && document.activeElement instanceof Node && target.contains(document.activeElement)) {
        return;
      }
      event.preventDefault();
      goCoach(event.key === "ArrowRight" ? 1 : -1);
      return;
    }
    if (event.key !== "Tab") return;
    const focusable = coachFocusable();
    if (!focusable.length) return;
    const current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    let index = current ? focusable.indexOf(current) : -1;
    if (index === -1) index = event.shiftKey ? 0 : -1;
    const nextIndex = (index + (event.shiftKey ? -1 : 1) + focusable.length) % focusable.length;
    event.preventDefault();
    focusable[nextIndex].focus({ preventScroll: true });
  });
  window.addEventListener("resize", () => {
    if (zTip.matches(":hover") || zTip.matches(":focus")) positionZTip();
    if (coachOpen) positionCoach();
  });
  stage.addEventListener("click", simulateTap);
  tapButton.addEventListener("click", simulateTap);
  blinkNow.addEventListener("click", blink);
  blinkInput.addEventListener("input", () => {
    const seconds = Number(blinkInput.value);
    if (!Number.isFinite(seconds)) return;
    state.blinkSeconds = Math.min(BLINK_MAX_SECONDS, Math.max(BLINK_MIN_SECONDS, seconds));
    updateBlinkProgress();
    renderBlinkValue();
    if (active && state.eyes === "open") scheduleBlink();
  });

  function refreshLanguage() {
    language = options.getLanguage();
    for (const pack of availablePacks) {
      const entry = petButtons.get(pack.id);
      if (entry) entry.name.textContent = packName(pack);
    }
    for (const layer of LAYERS) {
      const entry = layerRows.get(layer);
      if (!entry) continue;
      const name = t(`playground.layer.${layer}.name`);
      entry.name.textContent = name;
      entry.toggle.setAttribute("aria-label", t("playground.layer.switch", { name }));
      entry.indexInput.setAttribute("aria-label", t("playground.index.aria", { name }));
      const downLabel = t("playground.index.decrease", { name });
      const upLabel = t("playground.index.increase", { name });
      entry.stepDown.setAttribute("aria-label", downLabel);
      entry.stepDown.title = downLabel;
      entry.stepUp.setAttribute("aria-label", upLabel);
      entry.stepUp.title = upLabel;
    }
    for (const [key, group] of layerGroups) {
      group.setAttribute("aria-label", t(key));
    }
    renderBlinkValue();
    render();
    if (coachOpen) renderCoach();
  }

  function setActive(next: boolean) {
    if (active === next) return;
    active = next;
    clearHandTimer();
    clearBlinkTimers();
    state.hand = "up";
    state.eyes = "open";
    render();
    if (active) {
      scheduleBlink();
      if (!coachSeen && !coachOpen) {
        coachFrame = window.requestAnimationFrame(() => {
          coachFrame = undefined;
          if (active && !coachOpen && !coachSeen) startCoach();
        });
      }
    } else {
      if (coachFrame !== undefined) {
        window.cancelAnimationFrame(coachFrame);
        coachFrame = undefined;
      }
      if (coachOpen) stopCoach(false);
    }
  }

  applyPack();
  syncControls();
  refreshLanguage();

  return { refreshLanguage, setActive };
}
