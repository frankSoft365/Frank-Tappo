import { invoke } from "@tauri-apps/api/core";

import { applyTranslations, translate } from "./i18n";
import type { Language } from "./i18n";
import defaultUrl from "./assets/create-guide/default.png";
import headOpenUrl from "./assets/create-guide/default-without-body.png";
import headCloseUrl from "./assets/create-guide/close-eyes-without-body.png";
import bodyRestUrl from "./assets/create-guide/rise.png";
import bodyLeftUrl from "./assets/create-guide/left-hand.png";
import bodyRightUrl from "./assets/create-guide/right-hand.png";

const PROGRESS_KEY = "frank-tappo.create.guide.v2";
const LEGACY_PROGRESS_KEY = "frank-tappo.create.guide.v1";
const ASEPRITE_KEY = "frank-tappo.create.guide.aseprite.v1";
const LEGACY_STEP_IDS = [
  "prepare",
  "headOpen",
  "headClose",
  "bodyRest",
  "bodyLeft",
  "bodyRight",
  "export",
] as const;
const SOFTWARE_LINKS = {
  buy: "https://www.aseprite.org/buy/",
  source: "https://github.com/aseprite/aseprite/releases",
  guide: "https://github.com/aseprite/aseprite/blob/main/INSTALL.md",
} as const;
const isTauri = "__TAURI_INTERNALS__" in window;

type CreateMode = "guide" | "import";

type DemoSpec =
  | { kind: "single"; image: string; tagKey: string; capKey: string }
  | {
      kind: "compare";
      openImage: string;
      closeImage: string;
      openTagKey: string;
      closeTagKey: string;
      capKey: string;
    }
  | { kind: "stack"; baseImage: string; overImage: string; tagKey: string; capKey: string };

interface StepSpec {
  id: string;
  shortKey: string;
  titleKey: string;
  leadKey: string;
  file?: string;
  demo?: DemoSpec;
  guideKeys?: [string, string, string];
  checkKeys?: [string, string, string];
  tipKey?: string;
}

const STEPS: StepSpec[] = [
  {
    id: "software",
    shortKey: "create.guide.step.software.short",
    titleKey: "create.guide.step.software.title",
    leadKey: "create.guide.step.software.lead",
  },
  {
    id: "prepare",
    shortKey: "create.guide.step.prepare.short",
    titleKey: "create.guide.step.prepare.title",
    leadKey: "create.guide.step.prepare.lead",
    demo: {
      kind: "single",
      image: defaultUrl,
      tagKey: "create.guide.step.prepare.demoTag",
      capKey: "create.guide.step.prepare.demoCap",
    },
    guideKeys: [
      "create.guide.step.prepare.guide1",
      "create.guide.step.prepare.guide2",
      "create.guide.step.prepare.guide3",
    ],
    checkKeys: [
      "create.guide.step.prepare.check1",
      "create.guide.step.prepare.check2",
      "create.guide.step.prepare.check3",
    ],
    tipKey: "create.guide.step.prepare.tip",
  },
  {
    id: "headOpen",
    shortKey: "create.guide.step.headOpen.short",
    titleKey: "create.guide.step.headOpen.title",
    leadKey: "create.guide.step.headOpen.lead",
    file: "default-without-body.png",
    demo: {
      kind: "single",
      image: headOpenUrl,
      tagKey: "create.guide.step.headOpen.demoTag",
      capKey: "create.guide.step.headOpen.demoCap",
    },
    guideKeys: [
      "create.guide.step.headOpen.guide1",
      "create.guide.step.headOpen.guide2",
      "create.guide.step.headOpen.guide3",
    ],
    checkKeys: [
      "create.guide.step.headOpen.check1",
      "create.guide.step.headOpen.check2",
      "create.guide.step.headOpen.check3",
    ],
    tipKey: "create.guide.step.headOpen.tip",
  },
  {
    id: "headClose",
    shortKey: "create.guide.step.headClose.short",
    titleKey: "create.guide.step.headClose.title",
    leadKey: "create.guide.step.headClose.lead",
    file: "close-eyes-without-body.png",
    demo: {
      kind: "compare",
      openImage: headOpenUrl,
      closeImage: headCloseUrl,
      openTagKey: "create.guide.step.headClose.demoOpen",
      closeTagKey: "create.guide.step.headClose.demoClose",
      capKey: "create.guide.step.headClose.demoCap",
    },
    guideKeys: [
      "create.guide.step.headClose.guide1",
      "create.guide.step.headClose.guide2",
      "create.guide.step.headClose.guide3",
    ],
    checkKeys: [
      "create.guide.step.headClose.check1",
      "create.guide.step.headClose.check2",
      "create.guide.step.headClose.check3",
    ],
    tipKey: "create.guide.step.headClose.tip",
  },
  {
    id: "bodyRest",
    shortKey: "create.guide.step.bodyRest.short",
    titleKey: "create.guide.step.bodyRest.title",
    leadKey: "create.guide.step.bodyRest.lead",
    file: "rise.png",
    demo: {
      kind: "stack",
      baseImage: headOpenUrl,
      overImage: bodyRestUrl,
      tagKey: "create.guide.step.bodyRest.demoTag",
      capKey: "create.guide.step.bodyRest.demoCap",
    },
    guideKeys: [
      "create.guide.step.bodyRest.guide1",
      "create.guide.step.bodyRest.guide2",
      "create.guide.step.bodyRest.guide3",
    ],
    checkKeys: [
      "create.guide.step.bodyRest.check1",
      "create.guide.step.bodyRest.check2",
      "create.guide.step.bodyRest.check3",
    ],
    tipKey: "create.guide.step.bodyRest.tip",
  },
  {
    id: "bodyLeft",
    shortKey: "create.guide.step.bodyLeft.short",
    titleKey: "create.guide.step.bodyLeft.title",
    leadKey: "create.guide.step.bodyLeft.lead",
    file: "left-hand.png",
    demo: {
      kind: "stack",
      baseImage: headOpenUrl,
      overImage: bodyLeftUrl,
      tagKey: "create.guide.step.bodyLeft.demoTag",
      capKey: "create.guide.step.bodyLeft.demoCap",
    },
    guideKeys: [
      "create.guide.step.bodyLeft.guide1",
      "create.guide.step.bodyLeft.guide2",
      "create.guide.step.bodyLeft.guide3",
    ],
    checkKeys: [
      "create.guide.step.bodyLeft.check1",
      "create.guide.step.bodyLeft.check2",
      "create.guide.step.bodyLeft.check3",
    ],
    tipKey: "create.guide.step.bodyLeft.tip",
  },
  {
    id: "bodyRight",
    shortKey: "create.guide.step.bodyRight.short",
    titleKey: "create.guide.step.bodyRight.title",
    leadKey: "create.guide.step.bodyRight.lead",
    file: "right-hand.png",
    demo: {
      kind: "stack",
      baseImage: headOpenUrl,
      overImage: bodyRightUrl,
      tagKey: "create.guide.step.bodyRight.demoTag",
      capKey: "create.guide.step.bodyRight.demoCap",
    },
    guideKeys: [
      "create.guide.step.bodyRight.guide1",
      "create.guide.step.bodyRight.guide2",
      "create.guide.step.bodyRight.guide3",
    ],
    checkKeys: [
      "create.guide.step.bodyRight.check1",
      "create.guide.step.bodyRight.check2",
      "create.guide.step.bodyRight.check3",
    ],
    tipKey: "create.guide.step.bodyRight.tip",
  },
  {
    id: "export",
    shortKey: "create.guide.step.export.short",
    titleKey: "create.guide.step.export.title",
    leadKey: "create.guide.step.export.lead",
  },
];

const EXPORT_FILES: ReadonlyArray<readonly [string, string]> = [
  ["default.png", "create.guide.step.export.file.default"],
  ["default-without-body.png", "create.guide.step.export.file.defaultWithoutBody"],
  ["close-eyes-without-body.png", "create.guide.step.export.file.closeEyes"],
  ["rise.png", "create.guide.step.export.file.rise"],
  ["left-hand.png", "create.guide.step.export.file.leftHand"],
  ["right-hand.png", "create.guide.step.export.file.rightHand"],
];

const CHECK_PATH = "M2.2 6.3 4.8 8.9 9.8 3.4";

function makeDiv(className: string): HTMLDivElement {
  const element = document.createElement("div");
  element.className = className;
  return element;
}

function makeSpan(className: string): HTMLSpanElement {
  const element = document.createElement("span");
  element.className = className;
  return element;
}

function makeImage(source: string): HTMLImageElement {
  const image = document.createElement("img");
  image.src = source;
  image.alt = "";
  return image;
}

function makeLink(href: string, text = "", i18nKey?: string): HTMLAnchorElement {
  const link = document.createElement("a");
  link.className = "cg-link";
  link.href = href;
  link.target = "_blank";
  link.rel = "noreferrer";
  link.title = href;
  if (i18nKey) link.dataset.i18n = i18nKey;
  else link.textContent = text;
  return link;
}

interface OsCardSpec {
  titleKey: string;
  paidKey: string;
  freeKey: string;
}

const OS_CARDS: OsCardSpec[] = [
  {
    titleKey: "create.guide.step.software.windows",
    paidKey: "create.guide.step.software.winPaid",
    freeKey: "create.guide.step.software.winFree",
  },
  {
    titleKey: "create.guide.step.software.macos",
    paidKey: "create.guide.step.software.macPaid",
    freeKey: "create.guide.step.software.macFree",
  },
];

function renderRich(element: HTMLElement, text: string) {
  element.replaceChildren();
  const pattern = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let cursor = 0;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(text))) {
    if (match.index > cursor) {
      element.append(text.slice(cursor, match.index));
    }
    const token = match[0];
    if (token.startsWith("**")) {
      const strong = document.createElement("strong");
      strong.textContent = token.slice(2, -2);
      element.append(strong);
    } else {
      const code = document.createElement("code");
      code.textContent = token.slice(1, -1);
      element.append(code);
    }
    cursor = pattern.lastIndex;
  }
  if (cursor < text.length) {
    element.append(text.slice(cursor));
  }
}

function makeCheck(key: string): HTMLSpanElement {
  const chip = makeSpan("cg-check");
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 12 12");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", CHECK_PATH);
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "currentColor");
  path.setAttribute("stroke-width", "1.8");
  path.setAttribute("stroke-linecap", "round");
  path.setAttribute("stroke-linejoin", "round");
  svg.append(path);
  const label = document.createElement("span");
  label.dataset.i18n = key;
  chip.append(svg, label);
  return chip;
}

function makeChecker(child: HTMLElement | HTMLImageElement): HTMLDivElement {
  const checker = makeDiv("cg-checker");
  checker.append(child);
  return checker;
}

function makeStage(demo: DemoSpec): HTMLDivElement {
  const stage = makeDiv("cg-stage");
  if (demo.kind === "single") {
    const tag = makeSpan("cg-stage-tag");
    tag.dataset.i18n = demo.tagKey;
    const cap = makeDiv("cg-stage-cap");
    cap.dataset.i18n = demo.capKey;
    stage.append(tag, makeChecker(makeImage(demo.image)), cap);
    return stage;
  }
  if (demo.kind === "compare") {
    const compare = makeDiv("cg-compare");
    const columns: Array<[string, string]> = [
      [demo.openImage, demo.openTagKey],
      [demo.closeImage, demo.closeTagKey],
    ];
    for (const [image, tagKey] of columns) {
      const column = document.createElement("div");
      const tag = makeSpan("cg-stage-tag");
      tag.dataset.i18n = tagKey;
      column.append(tag, makeChecker(makeImage(image)));
      compare.append(column);
    }
    const cap = makeDiv("cg-stage-cap");
    cap.dataset.i18n = demo.capKey;
    stage.append(compare, cap);
    return stage;
  }
  const tag = makeSpan("cg-stage-tag");
  tag.dataset.i18n = demo.tagKey;
  const stack = makeDiv("cg-stack");
  stack.append(makeImage(demo.baseImage), makeImage(demo.overImage));
  const cap = makeDiv("cg-stage-cap");
  cap.dataset.i18n = demo.capKey;
  stage.append(tag, makeChecker(stack), cap);
  return stage;
}

function readAsepriteInstalled(): boolean {
  try {
    return localStorage.getItem(ASEPRITE_KEY) === "1";
  } catch {
    return false;
  }
}

function readSavedStepId(): string | null {
  try {
    const saved = localStorage.getItem(PROGRESS_KEY);
    if (saved && STEPS.some((step) => step.id === saved)) return saved;
    const legacy = localStorage.getItem(LEGACY_PROGRESS_KEY);
    if (legacy !== null) {
      const savedIndex = Number(legacy);
      if (
        Number.isInteger(savedIndex) &&
        savedIndex >= 0 &&
        savedIndex < LEGACY_STEP_IDS.length
      ) {
        return LEGACY_STEP_IDS[savedIndex];
      }
    }
  } catch {
    // localStorage can be unavailable; start from the first step.
  }
  return null;
}

function resolveInitialIndex(steps: StepSpec[]): number {
  const saved = readSavedStepId();
  if (!saved) return 0;
  const index = steps.findIndex((step) => step.id === saved);
  return index >= 0 ? index : 0;
}

export interface CreateGuideOptions {
  getLanguage: () => Language;
}

export interface CreateGuide {
  refreshLanguage: () => void;
  resetProgress: () => void;
}

export function initCreateGuide(options: CreateGuideOptions): CreateGuide {
  const pageCreate = document.querySelector<HTMLElement>("#page-create")!;
  const guidePanel = document.querySelector<HTMLElement>("#create-guide-panel")!;
  const importPanel = document.querySelector<HTMLElement>("#create-import-panel")!;
  const modeButtons = Array.from(pageCreate.querySelectorAll<HTMLButtonElement>(".cg-mode"));
  const stepList = document.querySelector<HTMLOListElement>("#cg-step-list")!;
  const progressCount = document.querySelector<HTMLElement>("#cg-progress-count")!;
  const progressFill = document.querySelector<HTMLElement>("#cg-progress-fill")!;
  const kicker = document.querySelector<HTMLElement>("#cg-kicker")!;
  const filePill = document.querySelector<HTMLElement>("#cg-file")!;
  const fileName = document.querySelector<HTMLElement>("#cg-file-name")!;
  const title = document.querySelector<HTMLElement>("#cg-title")!;
  const lead = document.querySelector<HTMLElement>("#cg-lead")!;
  const panelsHost = document.querySelector<HTMLElement>("#cg-panels")!;
  const backButton = document.querySelector<HTMLButtonElement>("#cg-back")!;
  const nextButton = document.querySelector<HTMLButtonElement>("#cg-next")!;
  const pagesRoot = pageCreate.closest<HTMLElement>(".pages");

  let asepriteInstalled = readAsepriteInstalled();

  const panels = new Map<string, HTMLElement>();
  const stepButtons: HTMLButtonElement[] = [];

  function visibleSteps(): StepSpec[] {
    return STEPS.filter((step) => !(asepriteInstalled && step.id === "software"));
  }

  let currentIndex = resolveInitialIndex(visibleSteps());

  function renderStepList() {
    stepButtons.length = 0;
    stepList.replaceChildren();
    for (const [index, step] of visibleSteps().entries()) {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "cg-step";
      button.dataset.stepIndex = String(index);
      const number = makeSpan("cg-num");
      number.textContent = String(index + 1);
      const label = makeSpan("cg-step-label");
      label.dataset.i18n = step.shortKey;
      button.append(number, label);
      button.addEventListener("click", () => showStep(index));
      item.append(button);
      stepList.append(item);
      stepButtons.push(button);
    }
  }

  function buildSoftwarePanel(panel: HTMLElement) {
    const grid = makeDiv("cg-os-grid");
    for (const card of OS_CARDS) {
      const os = makeDiv("cg-os");
      const heading = document.createElement("p");
      heading.className = "cg-os-title";
      heading.dataset.i18n = card.titleKey;

      const paid = makeDiv("cg-soft-option is-paid");
      const paidHead = makeDiv("cg-soft-head");
      const paidTitle = document.createElement("strong");
      paidTitle.dataset.i18n = "create.guide.step.software.paidTitle";
      const paidTag = makeSpan("cg-soft-tag is-paid");
      paidTag.dataset.i18n = "create.guide.step.software.paidTag";
      paidHead.append(paidTitle, paidTag);
      const paidDesc = document.createElement("p");
      paidDesc.dataset.cgRich = card.paidKey;
      const paidLinks = makeDiv("cg-soft-links");
      paidLinks.append(makeLink(SOFTWARE_LINKS.buy, "aseprite.org/buy"));
      paid.append(paidHead, paidDesc, paidLinks);

      const free = makeDiv("cg-soft-option is-free");
      const freeHead = makeDiv("cg-soft-head");
      const freeTitle = document.createElement("strong");
      freeTitle.dataset.i18n = "create.guide.step.software.freeTitle";
      const freeTag = makeSpan("cg-soft-tag is-free");
      freeTag.dataset.i18n = "create.guide.step.software.freeTag";
      freeHead.append(freeTitle, freeTag);
      const freeDesc = document.createElement("p");
      freeDesc.dataset.cgRich = card.freeKey;
      const freeLinks = makeDiv("cg-soft-links");
      freeLinks.append(
        makeLink(SOFTWARE_LINKS.source, "", "create.guide.step.software.sourceLink"),
        makeLink(SOFTWARE_LINKS.guide, "", "create.guide.step.software.guideLink"),
      );
      free.append(freeHead, freeDesc, freeLinks);

      os.append(heading, paid, free);
      grid.append(os);
    }

    const note = document.createElement("p");
    note.className = "cg-soft-note";
    note.dataset.i18n = "create.guide.step.software.legalNote";

    const installed = makeDiv("cg-installed");
    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.id = "cg-installed-check";
    checkbox.checked = asepriteInstalled;
    const label = document.createElement("label");
    label.htmlFor = "cg-installed-check";
    label.dataset.i18n = "create.guide.step.software.installed";
    const installedNote = makeSpan("cg-installed-note");
    installedNote.dataset.i18n = "create.guide.step.software.installedNote";
    installed.append(checkbox, label, installedNote);
    checkbox.addEventListener("change", () => {
      if (!checkbox.checked) return;
      asepriteInstalled = true;
      try {
        localStorage.setItem(ASEPRITE_KEY, "1");
      } catch {
        // Keep the step usable when storage is blocked.
      }
      renderStepList();
      showStep(0);
    });

    panel.append(grid, note, installed);
  }

  renderStepList();

  for (const step of STEPS) {
    const panel = document.createElement("div");
    panel.dataset.step = step.id;
    panel.hidden = true;
    if (step.id === "software") {
      panel.className = "cg-panel cg-software";
      buildSoftwarePanel(panel);
    } else if (step.demo && step.guideKeys && step.checkKeys && step.tipKey) {
      panel.className = "cg-panel cg-body";
      const guide = document.createElement("div");
      const blockTitle = document.createElement("p");
      blockTitle.className = "cg-block-title";
      blockTitle.dataset.i18n = "create.guide.asepriteTitle";
      const list = document.createElement("ol");
      list.className = "cg-guide-list";
      step.guideKeys.forEach((key, index) => {
        const item = document.createElement("li");
        item.dataset.n = String(index + 1);
        item.dataset.cgRich = key;
        list.append(item);
      });
      const checks = makeDiv("cg-checks");
      for (const key of step.checkKeys) checks.append(makeCheck(key));
      const tip = makeDiv("cg-tip");
      tip.dataset.cgRich = step.tipKey;
      guide.append(blockTitle, list, checks, tip);
      panel.append(makeStage(step.demo), guide);
    } else {
      panel.className = "cg-panel cg-export";
      const listTitle = document.createElement("p");
      listTitle.className = "cg-block-title";
      listTitle.dataset.i18n = "create.guide.step.export.listTitle";
      const grid = makeDiv("cg-file-grid");
      for (const [file, key] of EXPORT_FILES) {
        const item = makeDiv("cg-file-item");
        const code = document.createElement("code");
        code.textContent = file;
        const description = document.createElement("span");
        description.dataset.i18n = key;
        item.append(code, description);
        grid.append(item);
      }
      const note = document.createElement("p");
      note.className = "note cg-export-note";
      note.dataset.i18n = "create.guide.step.export.note";
      panel.append(listTitle, grid, note);
    }
    panels.set(step.id, panel);
    panelsHost.append(panel);
  }

  function resetScroll() {
    if (pagesRoot) pagesRoot.scrollTop = 0;
  }

  function writeProgress() {
    try {
      const step = visibleSteps()[currentIndex];
      if (step) localStorage.setItem(PROGRESS_KEY, step.id);
      localStorage.removeItem(LEGACY_PROGRESS_KEY);
    } catch {
      // Keep the wizard usable when storage is blocked.
    }
  }

  function applyLanguage() {
    const language = options.getLanguage();
    const steps = visibleSteps();
    const step = steps[currentIndex];
    const isLast = currentIndex === steps.length - 1;
    title.dataset.i18n = step.titleKey;
    lead.dataset.i18n = step.leadKey;
    nextButton.dataset.i18n = isLast ? "create.guide.finish" : "create.guide.next";
    applyTranslations(pageCreate, language);
    for (const element of pageCreate.querySelectorAll<HTMLElement>("[data-cg-rich]")) {
      const key = element.dataset.cgRich;
      if (key) renderRich(element, translate(language, key));
    }
    kicker.textContent = translate(language, "create.guide.kicker")
      .replace("{current}", String(currentIndex + 1))
      .replace("{total}", String(steps.length));
  }

  function showStep(index: number, save = true) {
    const steps = visibleSteps();
    currentIndex = Math.min(Math.max(index, 0), steps.length - 1);
    const step = steps[currentIndex];
    for (const [id, panel] of panels) {
      panel.hidden = id !== step.id;
    }
    stepButtons.forEach((button, buttonIndex) => {
      const current = buttonIndex === currentIndex;
      button.classList.toggle("is-current", current);
      button.classList.toggle("is-done", buttonIndex < currentIndex);
      if (current) button.setAttribute("aria-current", "step");
      else button.removeAttribute("aria-current");
    });
    progressCount.textContent = `${currentIndex + 1} / ${steps.length}`;
    progressFill.style.width = `${((currentIndex + 1) / steps.length) * 100}%`;
    backButton.disabled = currentIndex === 0;
    if (step.file) {
      filePill.hidden = false;
      fileName.textContent = step.file;
    } else {
      filePill.hidden = true;
      fileName.textContent = "";
    }
    applyLanguage();
    if (save) writeProgress();
    resetScroll();
  }

  function setMode(next: CreateMode) {
    for (const button of modeButtons) {
      const active = button.dataset.createMode === next;
      button.classList.toggle("is-active", active);
      button.setAttribute("aria-selected", String(active));
      button.tabIndex = active ? 0 : -1;
    }
    guidePanel.hidden = next !== "guide";
    importPanel.hidden = next !== "import";
    resetScroll();
  }

  pageCreate.addEventListener("click", (event) => {
    if (!isTauri) return;
    const target = event.target;
    if (!(target instanceof Element)) return;
    const link = target.closest<HTMLAnchorElement>("a.cg-link");
    if (!link) return;
    event.preventDefault();
    const href = link.getAttribute("href");
    if (!href) return;
    void invoke("open_web_link", { url: href }).catch((error) =>
      console.warn("failed to open link", error),
    );
  });

  backButton.addEventListener("click", () => {
    if (currentIndex > 0) showStep(currentIndex - 1);
  });

  nextButton.addEventListener("click", () => {
    if (currentIndex < visibleSteps().length - 1) {
      showStep(currentIndex + 1);
      return;
    }
    setMode("import");
  });

  modeButtons.forEach((button, index) => {
    button.addEventListener("click", () => {
      setMode(button.dataset.createMode as CreateMode);
    });
    button.addEventListener("keydown", (event) => {
      if (
        event.key !== "ArrowLeft" &&
        event.key !== "ArrowRight" &&
        event.key !== "Home" &&
        event.key !== "End"
      ) {
        return;
      }
      event.preventDefault();
      let nextIndex = index;
      if (event.key === "ArrowLeft") nextIndex = (index + modeButtons.length - 1) % modeButtons.length;
      else if (event.key === "ArrowRight") nextIndex = (index + 1) % modeButtons.length;
      else if (event.key === "Home") nextIndex = 0;
      else nextIndex = modeButtons.length - 1;
      const target = modeButtons[nextIndex];
      setMode(target.dataset.createMode as CreateMode);
      target.focus();
    });
  });

  function resetProgress() {
    try {
      localStorage.removeItem(PROGRESS_KEY);
      localStorage.removeItem(LEGACY_PROGRESS_KEY);
    } catch {
      // Nothing to clear when storage is blocked.
    }
    showStep(0, false);
  }

  setMode("guide");
  showStep(currentIndex, false);

  return {
    refreshLanguage() {
      applyLanguage();
    },
    resetProgress,
  };
}
