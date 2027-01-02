import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import type { Update } from "@tauri-apps/plugin-updater";

import { applyTranslations, resolveLanguage, translate } from "./i18n";
import type { Language, LanguageSetting } from "./i18n";
import { initPlayground } from "./playground";
import { initCreateGuide } from "./create-guide";
import { listAccessories, resolveMount } from "./accessories";
import type { AccessoryEntry } from "./accessories";
import {
  DEFAULT_SKIN_ID,
  ensureUserSkinsLoaded,
  listSkins,
  registerUserSkin,
  unregisterUserSkin,
} from "./skins";
import type { SkinPack, UserSkinPayload } from "./skins";
import previewDiscUrl from "./assets/ui/preview-disc.png";
import previewMaskUrl from "./assets/ui/preview-disc-inner.png";

const isTauri = "__TAURI_INTERNALS__" in window;
if (import.meta.env.DEV) {
  document.documentElement.classList.add("dev-build");
}
const isWindows = /Windows/.test(navigator.userAgent);
if (isWindows) {
  document.documentElement.classList.add("is-windows");
}
const DEFAULT_SCALE = 0.4;
const FALLBACK_VERSION = "0.3.7";
const RELEASES_URL = "https://github.com/frankSoft365/Frank-Tappo/releases/latest";
// Dev runs from target/debug and must never replace the installed app, so there the
// update button only points at the release page; packaged builds update in place.
const canSelfUpdate = isTauri && !import.meta.env.DEV;

// The window gets hidden while the cursor still rests on the close button, and
// WebKit keeps that hover state frozen until the pointer moves again; pin the
// button at rest on every show until a real mousemove re-resolves it.
const root = document.documentElement;
const armPointerIdle = () => root.classList.add("pointer-idle");
root.addEventListener("mousemove", () => root.classList.remove("pointer-idle"), {
  passive: true,
});
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") {
    armPointerIdle();
  }
});
armPointerIdle();

type SettingsView = {
  language: LanguageSetting;
  resolved: Language;
  skin: string;
  accessory: string;
  scale: number;
  scale_min: number;
  scale_max: number;
  drag_disabled: boolean;
  hidden: boolean;
  opacity: number;
  taskbar_icon: boolean;
  auto_start: boolean;
  toggle_shortcut: string;
};

type PageId = "general" | "characters" | "create" | "playground";

const inputs = Array.from(
  document.querySelectorAll<HTMLInputElement>('input[name="language"]'),
);
const scaleInput = document.querySelector<HTMLInputElement>("#scale")!;
const scaleValue = document.querySelector<HTMLElement>("#scale-value")!;
const dragDisabledInput = document.querySelector<HTMLInputElement>("#drag-disabled")!;
const hidePetInput = document.querySelector<HTMLInputElement>("#hide-pet")!;
const shortcutInput = document.querySelector<HTMLElement>("#toggle-shortcut")!;
const shortcutClear = document.querySelector<HTMLButtonElement>("#toggle-shortcut-clear")!;
const shortcutField = document.querySelector<HTMLElement>(".shortcut-field")!;
const shortcutHint = document.querySelector<HTMLElement>("#shortcut-hint")!;
const shortcutStatus = document.querySelector<HTMLElement>("#shortcut-status")!;
const taskbarIconInput = document.querySelector<HTMLInputElement>("#taskbar-icon")!;
const autoStartInput = document.querySelector<HTMLInputElement>("#auto-start")!;
const opacityInput = document.querySelector<HTMLInputElement>("#opacity")!;
const opacityValue = document.querySelector<HTMLElement>("#opacity-value")!;
const currentVersion = document.querySelector<HTMLElement>("#current-version")!;
const checkUpdateButton = document.querySelector<HTMLButtonElement>("#check-update")!;
const updateStatus = document.querySelector<HTMLElement>("#update-status")!;
const updateStatusText = document.querySelector<HTMLElement>("#update-status-text")!;
const updateSpinner = updateStatus.querySelector<HTMLElement>(".update-spinner")!;
const closeButton = document.querySelector<HTMLButtonElement>("#close")!;
const licensesModal = document.querySelector<HTMLDivElement>("#licenses-modal")!;
const licensesClose = document.querySelector<HTMLButtonElement>("#licenses-close")!;
const licensesPanel = licensesModal.querySelector<HTMLDivElement>(".modal-panel")!;
const licenseRows = document.querySelector<HTMLTableSectionElement>("#license-rows")!;
const openLicensesLink = document.querySelector<HTMLButtonElement>("#open-licenses")!;
const aboutModal = document.querySelector<HTMLDivElement>("#about-modal")!;
const aboutClose = document.querySelector<HTMLButtonElement>("#about-close")!;
const aboutPanel = aboutModal.querySelector<HTMLDivElement>(".modal-panel")!;
const openAboutLink = document.querySelector<HTMLButtonElement>("#open-about")!;
const tabs = Array.from(document.querySelectorAll<HTMLButtonElement>(".tab"));
const pages: Record<PageId, HTMLElement> = {
  general: document.querySelector<HTMLElement>("#page-general")!,
  characters: document.querySelector<HTMLElement>("#page-characters")!,
  create: document.querySelector<HTMLElement>("#page-create")!,
  playground: document.querySelector<HTMLElement>("#page-playground")!,
};
const createImportPanel = document.querySelector<HTMLElement>("#create-import-panel")!;
const draftSlot = document.querySelector<HTMLElement>("#draft-slot")!;
const draftInput = document.querySelector<HTMLInputElement>("#draft-input")!;
const draftHint = document.querySelector<HTMLElement>("#draft-hint")!;
const draftFileLabel = document.querySelector<HTMLElement>("#draft-file")!;
const draftNameInput = document.querySelector<HTMLInputElement>("#draft-name")!;
const createButton = document.querySelector<HTMLButtonElement>("#create-character")!;
const createStatus = document.querySelector<HTMLElement>("#create-status")!;
let draftLoadedName = "";
let draftPackage = "";
let draftAutoName = "";
let draftLoadToken = 0;
let creatingSkin = false;
let draftPicking = false;
const characterList = document.querySelector<HTMLElement>("#character-list")!;
const accessoryList = document.querySelector<HTMLElement>("#accessory-list")!;
const accessoriesEmpty = document.querySelector<HTMLElement>("#accessories-empty")!;
const importedList = document.querySelector<HTMLElement>("#imported-character-list")!;
const importedEmpty = document.querySelector<HTMLElement>("#imported-empty")!;
const manageImportButton = document.querySelector<HTMLButtonElement>("#manage-import")!;
const manageEmptyImportButton = document.querySelector<HTMLButtonElement>("#manage-empty-import")!;
const renameModal = document.querySelector<HTMLDivElement>("#rename-modal")!;
const renameClose = document.querySelector<HTMLButtonElement>("#rename-close")!;
const renamePanel = renameModal.querySelector<HTMLDivElement>(".modal-panel")!;
const renameInput = document.querySelector<HTMLInputElement>("#rename-input")!;
const renameError = document.querySelector<HTMLElement>("#rename-error")!;
const renameCancel = document.querySelector<HTMLButtonElement>("#rename-cancel")!;
const renameConfirm = document.querySelector<HTMLButtonElement>("#rename-confirm")!;
const deleteModal = document.querySelector<HTMLDivElement>("#delete-modal")!;
const deleteClose = document.querySelector<HTMLButtonElement>("#delete-close")!;
const deletePanel = deleteModal.querySelector<HTMLDivElement>(".modal-panel")!;
const deleteLead = document.querySelector<HTMLElement>("#delete-lead")!;
const deleteCancel = document.querySelector<HTMLButtonElement>("#delete-cancel")!;
const deleteConfirm = document.querySelector<HTMLButtonElement>("#delete-confirm")!;
const characterPreview = document.querySelector<HTMLImageElement>("#character-preview")!;
const characterPreviewAccessory = document.querySelector<SVGImageElement>(
  "#character-preview-accessory",
)!;
const characterPreviewSvg = document.querySelector<SVGSVGElement>("#character-preview-svg")!;
const characterPreviewFront = document.querySelector<SVGSVGElement>("#character-preview-front")!;
const previewDisc = document.querySelector<SVGImageElement>("#preview-disc")!;
const previewMaskImage = document.querySelector<SVGImageElement>("#preview-mask-image")!;
previewDisc.setAttribute("href", previewDiscUrl);
previewMaskImage.setAttribute("href", previewMaskUrl);
document.documentElement.style.setProperty("--preview-mask", `url("${previewMaskUrl}")`);
const menuItems = Array.from(document.querySelectorAll<HTMLButtonElement>(".menu-item"));
const menuPages: Record<string, HTMLElement> = {
  characters: document.querySelector<HTMLElement>("#menu-page-characters")!,
  accessories: document.querySelector<HTMLElement>("#menu-page-accessories")!,
  manage: document.querySelector<HTMLElement>("#menu-page-manage")!,
};

let current: SettingsView = {
  language: "system",
  resolved: "en",
  skin: DEFAULT_SKIN_ID,
  accessory: "",
  scale: DEFAULT_SCALE,
  scale_min: 0.24,
  scale_max: 0.6,
  drag_disabled: false,
  hidden: false,
  opacity: 1,
  taskbar_icon: false,
  auto_start: true,
  toggle_shortcut: "F9",
};
let previewFrame: number | undefined;
let pendingScale: { scale: number; save: boolean } | undefined;
let scaleInFlight = false;
let scaleEditing = false;
let appVersion = FALLBACK_VERSION;
type UpdateState =
  | "idle"
  | "checking"
  | "latest"
  | "available"
  | "downloading"
  | "installing"
  | "error";
let updateState: UpdateState = "idle";
let availableVersion = "";
let pendingUpdate: Update | null = null;
let downloadedBytes = 0;
let updateContentLength = 0;
let updateErrorKey: "settings.checkFailed" | "settings.updateFailed" = "settings.checkFailed";

// Mirrors the character image geometry in settings.html: a 197-wide canvas drawn at
// 246.64, against the pet's 300-unit reference width.
const PREVIEW = { x: 26.68, y: 83.3, width: 246.64, height: 205.32 };
const PREVIEW_REFERENCE = 300;
const accessoryRatios = new Map<string, number>();

for (const entry of listAccessories()) {
  const image = new Image();
  image.src = entry.url;
  void image
    .decode()
    .then(() => {
      if (image.naturalWidth === 0) return;
      accessoryRatios.set(entry.id, image.naturalHeight / image.naturalWidth);
      if (equippedAccessoryId(current.accessory) === entry.id) renderPreviewAccessory();
    })
    .catch(() => {});
}

function percentage(scale: number) {
  return Math.round((scale / DEFAULT_SCALE) * 100);
}

function percent(scale: number) {
  return `${percentage(scale)}%`;
}

function updateRangeProgress(input: HTMLInputElement) {
  const min = Number(input.min);
  const max = Number(input.max);
  const ratio = (input.valueAsNumber - min) / (max - min || 1);
  input.style.setProperty("--range-progress", `${ratio * 100}%`);
}

function updateScaleProgress() {
  updateRangeProgress(scaleInput);
}

function updateOpacityProgress() {
  updateRangeProgress(opacityInput);
}

function switchPage(page: PageId) {
  for (const tab of tabs) {
    const active = tab.dataset.page === page;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
  }
  for (const [id, panel] of Object.entries(pages) as [PageId, HTMLElement][]) {
    panel.hidden = id !== page;
  }
  playground.setActive(page === "playground");
}

function switchMenu(menu: string) {
  for (const item of menuItems) {
    const active = item.dataset.menu === menu;
    item.setAttribute("aria-selected", String(active));
    item.tabIndex = active ? 0 : -1;
  }
  for (const [id, panel] of Object.entries(menuPages)) {
    panel.hidden = id !== menu;
  }
}

function characterName(pack: SkinPack, language: Language) {
  const { zh, en } = pack.manifest.name;
  if (language === "zh" && zh) return zh;
  return en || zh || pack.id;
}

// User packs are cropped tight (a 54-wide canvas fills the same 300 units), so drawn
// pixels get enlarged; keep those crisp. The built-in pack downscales and stays smooth.
function isUpscaled(pack: SkinPack) {
  return pack.manifest.display.width > pack.manifest.canvas.width;
}

// Mirrors applySkin's fallback order so the badge marks the pack the pet actually shows.
function effectiveSkinId(skin: string) {
  const packs = listSkins();
  if (packs.some((pack) => pack.id === skin)) return skin;
  if (packs.some((pack) => pack.id === DEFAULT_SKIN_ID)) return DEFAULT_SKIN_ID;
  return packs[0]?.id;
}

let previewAccessoryGeneration = 0;

function renderPreviewAccessory() {
  const generation = ++previewAccessoryGeneration;
  const active = effectiveSkinId(current.skin);
  const pack = listSkins().find((item) => item.id === active);
  const entry = listAccessories().find(
    (item) => item.id === equippedAccessoryId(current.accessory),
  );
  if (!pack || !entry) {
    characterPreviewAccessory.setAttribute("hidden", "");
    return;
  }
  void positionPreviewAccessory(pack, entry, generation);
}

async function positionPreviewAccessory(
  pack: SkinPack,
  entry: AccessoryEntry,
  generation: number,
) {
  const mount = await resolveMount(pack, entry);
  if (generation !== previewAccessoryGeneration) return;
  if (!mount) {
    characterPreviewAccessory.setAttribute("hidden", "");
    return;
  }
  // #character-preview letterboxes the canvas inside PREVIEW (object-fit: contain), so map
  // mounts through the same contain-fit rect the browser renders; otherwise the accessory
  // scales and anchors against a box the character never fills.
  const { canvas } = pack.manifest;
  const fit = Math.min(PREVIEW.width / canvas.width, PREVIEW.height / canvas.height);
  const artWidth = canvas.width * fit;
  const artHeight = canvas.height * fit;
  const artX = PREVIEW.x + (PREVIEW.width - artWidth) / 2;
  const artY = PREVIEW.y + (PREVIEW.height - artHeight) / 2;
  const width = (entry.width * artWidth) / PREVIEW_REFERENCE;
  const height = width * (accessoryRatios.get(entry.id) ?? 1);
  const anchorX = artX + mount.x * fit;
  const x = mount.align === "bottom-right" ? anchorX - width : anchorX;
  const y = artY + mount.y * fit - height;
  characterPreviewAccessory.setAttribute("href", entry.url);
  characterPreviewAccessory.setAttribute("x", String(x));
  characterPreviewAccessory.setAttribute("y", String(y));
  characterPreviewAccessory.setAttribute("width", String(width));
  characterPreviewAccessory.setAttribute("height", String(height));
  characterPreviewAccessory.removeAttribute("hidden");
  // Keep the accessory inside an SVG so the disc mask still clips it; "front" needs the
  // overlay above the HTML character img, "behind" stays in the base svg under the img.
  const layer = entry.layer === "behind" ? characterPreviewSvg : characterPreviewFront;
  layer.appendChild(characterPreviewAccessory);
}

function renderCharacters() {
  const active = effectiveSkinId(current.skin);
  const packs = [...listSkins()].sort(
    (a, b) =>
      Number(b.id === DEFAULT_SKIN_ID) - Number(a.id === DEFAULT_SKIN_ID) ||
      a.id.localeCompare(b.id),
  );
  const activePack = packs.find((pack) => pack.id === active) ?? packs[0];
  if (activePack) {
    characterPreview.src = activePack.previewUrl;
    characterPreview.style.imageRendering = isUpscaled(activePack) ? "pixelated" : "";
    characterPreviewSvg.setAttribute("aria-label", characterName(activePack, current.resolved));
  } else {
    characterPreview.removeAttribute("src");
    characterPreviewSvg.setAttribute("aria-label", "");
  }
  characterList.replaceChildren(
    ...packs.map((pack) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "character";
      button.setAttribute("aria-pressed", String(pack.id === active));
      button.addEventListener("click", () => void chooseSkin(pack.id));

      const art = document.createElement("img");
      art.className = "character-art";
      art.src = pack.previewUrl;
      art.alt = "";
      if (isUpscaled(pack)) art.style.imageRendering = "pixelated";

      const name = characterName(pack, current.resolved);
      const label = document.createElement("span");
      label.className = "character-name";
      label.textContent = name;
      label.title = name;

      button.append(art, label);
      return button;
    }),
  );
  renderImportedCharacters();
  renderPreviewAccessory();
}

async function chooseSkin(skin: string) {
  if (skin === current.skin) return;
  if (!isTauri) {
    current = { ...current, skin };
    renderCharacters();
    return;
  }
  try {
    render(await invoke<SettingsView>("set_skin", { skin }));
  } catch (error) {
    console.warn("failed to set skin", error);
    renderCharacters();
  }
}

let renamingSkinId: string | null = null;
let deletingSkinId: string | null = null;
let renameInFlight = false;
let deleteInFlight = false;

function skinById(id: string) {
  return listSkins().find((pack) => pack.id === id);
}

function manageErrorText(raw: unknown, fallbackKey: string): string {
  const code = String(raw).split(":")[0];
  if (code === "invalid_name") return translate(current.resolved, "settings.create.err.name");
  if (code === "not_found") return translate(current.resolved, "settings.manage.errMissing");
  return translate(current.resolved, fallbackKey);
}

function renderImportedCharacters() {
  const packs = listSkins()
    .filter((pack) => pack.origin === "user")
    .sort((a, b) => a.id.localeCompare(b.id));
  const active = effectiveSkinId(current.skin);
  importedEmpty.hidden = packs.length > 0;
  importedList.replaceChildren(
    ...packs.map((pack) => {
      const item = document.createElement("li");
      item.className = "imported-item";
      item.dataset.skinId = pack.id;

      const art = document.createElement("img");
      art.className = "imported-art";
      art.src = pack.previewUrl;
      art.alt = "";
      if (isUpscaled(pack)) art.style.imageRendering = "pixelated";

      const info = document.createElement("div");
      info.className = "imported-info";
      const name = document.createElement("span");
      name.className = "imported-name";
      const displayName = characterName(pack, current.resolved);
      name.textContent = displayName;
      name.title = displayName;
      info.append(name);

      const actions = document.createElement("div");
      actions.className = "imported-actions";
      if (pack.id === active) {
        const badge = document.createElement("span");
        badge.className = "manage-badge";
        badge.textContent = translate(current.resolved, "settings.manage.inUse");
        actions.append(badge);
      } else {
        const use = document.createElement("button");
        use.type = "button";
        use.className = "manage-action primary";
        use.textContent = translate(current.resolved, "settings.manage.use");
        use.addEventListener("click", () => void chooseSkin(pack.id));
        actions.append(use);
      }

      const rename = document.createElement("button");
      rename.type = "button";
      rename.className = "manage-action";
      rename.dataset.action = "rename";
      rename.textContent = translate(current.resolved, "settings.manage.rename");
      rename.addEventListener("click", () => openRenameModal(pack.id));

      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "manage-action danger";
      remove.dataset.action = "delete";
      remove.textContent = translate(current.resolved, "settings.manage.delete");
      remove.addEventListener("click", () => openDeleteModal(pack.id));

      actions.append(rename, remove);
      item.append(art, info, actions);
      return item;
    }),
  );
}

function openRenameModal(id: string) {
  const pack = skinById(id);
  if (!pack) return;
  renamingSkinId = id;
  renameInput.value = characterName(pack, current.resolved);
  renameError.hidden = true;
  renameError.textContent = "";
  renameModal.hidden = false;
  renamePanel.focus();
  renameInput.focus();
  renameInput.select();
}

function closeRenameModal() {
  if (renameInFlight) return;
  renamingSkinId = null;
  renameModal.hidden = true;
}

async function confirmRename() {
  if (!isTauri || renameInFlight || !renamingSkinId) return;
  const id = renamingSkinId;
  const name = renameInput.value.trim();
  if (!name) {
    renameError.hidden = false;
    renameError.textContent = translate(current.resolved, "settings.create.err.name");
    renameInput.focus();
    return;
  }
  const pack = skinById(id);
  if (pack && name === characterName(pack, current.resolved)) {
    closeRenameModal();
    return;
  }
  renameInFlight = true;
  renameError.hidden = true;
  renameInput.disabled = true;
  renameCancel.disabled = true;
  renameConfirm.disabled = true;
  try {
    const payload = await invoke<UserSkinPayload>("rename_user_skin", { id, name });
    const updated = registerUserSkin(payload);
    if (!updated) throw new Error("invalid_user_skin");
    renamingSkinId = null;
    renameModal.hidden = true;
    renderCharacters();
  } catch (error) {
    console.warn("failed to rename skin", error);
    renameError.hidden = false;
    renameError.textContent = manageErrorText(error, "settings.manage.errRename");
    renameInput.focus();
  } finally {
    renameInFlight = false;
    renameInput.disabled = false;
    renameCancel.disabled = false;
    renameConfirm.disabled = false;
  }
}

function openDeleteModal(id: string) {
  const pack = skinById(id);
  if (!pack) return;
  deletingSkinId = id;
  const name = characterName(pack, current.resolved);
  const active = effectiveSkinId(current.skin) === id;
  const key = active ? "settings.manage.deleteActiveLead" : "settings.manage.deleteLead";
  deleteLead.classList.remove("is-error");
  deleteLead.textContent = translate(current.resolved, key).replace("{name}", name);
  deleteModal.hidden = false;
  deletePanel.focus();
  deleteCancel.focus();
}

function closeDeleteModal() {
  if (deleteInFlight) return;
  deletingSkinId = null;
  deleteModal.hidden = true;
}

async function confirmDelete() {
  if (!isTauri || deleteInFlight || !deletingSkinId) return;
  const id = deletingSkinId;
  deleteInFlight = true;
  deleteCancel.disabled = true;
  deleteConfirm.disabled = true;
  try {
    const view = await invoke<SettingsView>("delete_user_skin", { id });
    unregisterUserSkin(id);
    deletingSkinId = null;
    deleteModal.hidden = true;
    render(view);
  } catch (error) {
    console.warn("failed to delete skin", error);
    const code = String(error).split(":")[0];
    if (code === "not_found") {
      unregisterUserSkin(id);
      deletingSkinId = null;
      deleteModal.hidden = true;
      renderCharacters();
      return;
    }
    deleteLead.classList.add("is-error");
    deleteLead.textContent = manageErrorText(error, "settings.manage.errDelete");
  } finally {
    deleteInFlight = false;
    deleteCancel.disabled = false;
    deleteConfirm.disabled = false;
  }
}

function openImportPage() {
  switchPage("create");
  document.querySelector<HTMLButtonElement>("#create-mode-import")?.click();
}

function accessoryName(entry: AccessoryEntry, language: Language) {
  const { zh, en } = entry.name;
  if (language === "zh" && zh) return zh;
  return en || zh || entry.id;
}

// An unknown saved id means "nothing equipped"; there is no default accessory.
function equippedAccessoryId(accessory: string) {
  return listAccessories().some((entry) => entry.id === accessory) ? accessory : "";
}

function renderAccessories() {
  const entries = [...listAccessories()].sort((a, b) => a.id.localeCompare(b.id));
  const equipped = equippedAccessoryId(current.accessory);
  accessoryList.replaceChildren(
    ...entries.map((entry) => {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "accessory";
      button.setAttribute("aria-pressed", String(entry.id === equipped));
      button.addEventListener("click", () => void chooseAccessory(entry.id));

      const art = document.createElement("img");
      art.className = "accessory-art";
      art.src = entry.url;
      art.alt = "";

      const name = accessoryName(entry, current.resolved);
      const label = document.createElement("span");
      label.className = "accessory-name";
      label.textContent = name;
      label.title = name;

      button.append(art, label);
      return button;
    }),
  );
  accessoriesEmpty.hidden = entries.length > 0;
  renderPreviewAccessory();
}

async function chooseAccessory(id: string) {
  const accessory = current.accessory === id ? "" : id;
  if (!isTauri) {
    current = { ...current, accessory };
    renderAccessories();
    return;
  }
  try {
    render(await invoke<SettingsView>("set_accessory", { accessory }));
  } catch (error) {
    console.warn("failed to set accessory", error);
    renderAccessories();
  }
}

function displayVersion(version: string) {
  const trimmed = version.trim();
  return trimmed.startsWith("v") ? trimmed : `v${trimmed}`;
}

function isUpdateBusy() {
  return (
    updateState === "checking" || updateState === "downloading" || updateState === "installing"
  );
}

function updateMessage(key: string, version: string) {
  return translate(current.resolved, key).replace("{version}", displayVersion(version));
}

function renderUpdate() {
  const language = current.resolved;
  checkUpdateButton.disabled = isUpdateBusy();
  checkUpdateButton.textContent = translate(
    language,
    updateState === "available"
      ? canSelfUpdate
        ? "settings.updateNow"
        : "settings.viewUpdate"
      : "settings.checkUpdate",
  );
  updateStatus.hidden = updateState === "idle";
  updateSpinner.hidden = updateState !== "checking" && updateState !== "downloading";
  if (updateState === "checking") {
    updateStatusText.textContent = translate(language, "settings.checkingUpdate");
  } else if (updateState === "latest") {
    updateStatusText.textContent = updateMessage("settings.upToDate", appVersion);
  } else if (updateState === "available") {
    updateStatusText.textContent = updateMessage("settings.updateAvailable", availableVersion);
  } else if (updateState === "downloading") {
    const progress =
      updateContentLength > 0
        ? `${Math.min(100, Math.round((downloadedBytes / updateContentLength) * 100))}%`
        : `${(downloadedBytes / (1024 * 1024)).toFixed(1)} MB`;
    updateStatusText.textContent = updateMessage(
      "settings.updateDownloading",
      availableVersion,
    ).replace("{progress}", progress);
  } else if (updateState === "installing") {
    updateStatusText.textContent = translate(language, "settings.updateInstalling");
  } else if (updateState === "error") {
    updateStatusText.textContent = translate(language, updateErrorKey);
  } else {
    updateStatusText.textContent = "";
  }
}

async function checkForUpdates() {
  if (isUpdateBusy()) return;
  updateState = "checking";
  availableVersion = "";
  pendingUpdate = null;
  renderUpdate();
  try {
    if (isTauri) {
      const update = await check({ timeout: 20000 });
      if (update) {
        pendingUpdate = update;
        availableVersion = update.version;
        updateState = "available";
      } else {
        updateState = "latest";
      }
    } else {
      await new Promise<void>((resolve) => window.setTimeout(resolve, 650));
      updateState = "latest";
    }
  } catch (error) {
    console.warn("failed to check for updates", error);
    updateErrorKey = "settings.checkFailed";
    updateState = "error";
  }
  renderUpdate();
}

async function installUpdate() {
  if (!pendingUpdate || updateState !== "available" || !canSelfUpdate) return;
  updateState = "downloading";
  downloadedBytes = 0;
  updateContentLength = 0;
  renderUpdate();
  try {
    await pendingUpdate.downloadAndInstall((event) => {
      if (event.event === "Started") {
        updateContentLength = event.data.contentLength ?? 0;
      } else if (event.event === "Progress") {
        downloadedBytes += event.data.chunkLength;
      }
      renderUpdate();
    });
  } catch (error) {
    console.warn("failed to install update", error);
    updateErrorKey = "settings.updateFailed";
    updateState = "error";
    pendingUpdate = null;
    renderUpdate();
    return;
  }
  // On Windows the process exits inside downloadAndInstall and the installer
  // restarts it; other platforms relaunch into the freshly installed build.
  updateState = "installing";
  renderUpdate();
  try {
    await relaunch();
  } catch (error) {
    console.warn("failed to relaunch after update", error);
  }
}

function render(view: SettingsView) {
  current = view;
  applyTranslations(document, view.resolved);
  for (const tab of tabs) {
    const label = tab.querySelector("span")?.textContent?.trim();
    if (label) tab.title = label;
  }
  playground.refreshLanguage();
  createGuide.refreshLanguage();
  document.title = translate(view.resolved, "settings.title");
  closeButton.setAttribute("aria-label", translate(view.resolved, "settings.close"));
  closeButton.title = translate(view.resolved, "settings.close");
  licensesClose.setAttribute("aria-label", translate(view.resolved, "settings.close"));
  licensesClose.title = translate(view.resolved, "settings.close");
  aboutClose.setAttribute("aria-label", translate(view.resolved, "settings.close"));
  aboutClose.title = translate(view.resolved, "settings.close");
  for (const input of inputs) {
    input.checked = input.value === view.language;
  }

  scaleInput.min = String(percentage(view.scale_min));
  scaleInput.max = String(percentage(view.scale_max));
  if (!scaleEditing) {
    scaleInput.value = String(percentage(view.scale));
    scaleValue.textContent = percent(view.scale);
    updateScaleProgress();
  }

  dragDisabledInput.checked = view.drag_disabled;
  hidePetInput.checked = view.hidden;
  taskbarIconInput.checked = view.taskbar_icon;
  autoStartInput.checked = view.auto_start;
  renderShortcut();
  renderShortcutStatus();
  const opacityPercent = Math.round(view.opacity * 100);
  opacityInput.value = String(opacityPercent);
  opacityValue.textContent = `${opacityPercent}%`;
  updateOpacityProgress();

  renderCharacters();
  renderAccessories();
  renderUpdate();
}

async function changeDragDisabled(disabled: boolean) {
  if (!isTauri) {
    render({ ...current, drag_disabled: disabled });
    return;
  }
  try {
    render(await invoke<SettingsView>("set_drag_disabled", { disabled }));
  } catch (error) {
    console.warn("failed to update dragging", error);
    render(current);
  }
}

async function changePetHidden(hidden: boolean) {
  if (!isTauri) {
    render({ ...current, hidden });
    return;
  }
  try {
    render(await invoke<SettingsView>("set_pet_hidden", { hidden }));
  } catch (error) {
    console.warn("failed to update pet visibility", error);
    render(current);
  }
}

async function changeTaskbarIcon(enabled: boolean) {
  if (!isTauri) {
    render({ ...current, taskbar_icon: enabled });
    return;
  }
  try {
    render(await invoke<SettingsView>("set_taskbar_icon", { enabled }));
  } catch (error) {
    console.warn("failed to update taskbar icon", error);
    render(current);
  }
}

async function changeAutoStart(enabled: boolean) {
  if (!isTauri) {
    render({ ...current, auto_start: enabled });
    return;
  }
  try {
    render(await invoke<SettingsView>("set_auto_start", { enabled }));
  } catch (error) {
    console.warn("failed to update launch at login", error);
    render(current);
  }
}

// ---- Toggle shortcut recorder ----
// Accelerators are stored canonically as modifier tokens in a fixed order plus
// the uppercased KeyboardEvent.code ("Ctrl+Shift+KEYH"); the Rust side parses
// the same grammar through global-hotkey before registering it. F1-F24 may be
// bound without a modifier (F9 is the default); other bare keys are rejected
// because they would swallow typing system-wide. Focusing empties the field
// for a fresh capture; leaving without capturing keeps the stored value, so ×
// stays the only way to actually clear it.

const FUNCTION_KEY_CODE = /^F([1-9]|1[0-9]|2[0-4])$/;

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta"]);
const MAC_MODIFIER_LABELS: Record<string, string> = {
  Ctrl: "⌃",
  Alt: "⌥",
  Shift: "⇧",
  Super: "⌘",
};
const WINDOWS_MODIFIER_LABELS: Record<string, string> = {
  Ctrl: "Ctrl",
  Alt: "Alt",
  Shift: "Shift",
  Super: "Win",
};
const KEY_LABELS: Record<string, string> = {
  SPACE: "Space",
  ENTER: "Enter",
  TAB: "Tab",
  BACKSPACE: "Backspace",
  DELETE: "Delete",
  ESCAPE: "Esc",
  HOME: "Home",
  END: "End",
  PAGEUP: "PageUp",
  PAGEDOWN: "PageDown",
  INSERT: "Insert",
  ARROWUP: "↑",
  ARROWDOWN: "↓",
  ARROWLEFT: "←",
  ARROWRIGHT: "→",
  MINUS: "-",
  EQUAL: "=",
  BACKQUOTE: "`",
  BRACKETLEFT: "[",
  BRACKETRIGHT: "]",
  BACKSLASH: "\\",
  SEMICOLON: ";",
  QUOTE: "'",
  COMMA: ",",
  PERIOD: ".",
  SLASH: "/",
};

let shortcutEditing = false;
let shortcutDraft = "";
let shortcutSaveInFlight = false;
let shortcutSavePending: string | undefined;
let shortcutFlashTimer: number | undefined;
let shortcutHintTimer: number | undefined;
// Accelerator the user must be warned about: either the saved binding failed
// to register at startup or the attempt that just got rejected. Rendered as a
// persistent line under the row so a dead binding is never silent.
let unavailableShortcut = "";

function shortcutText(): string {
  return shortcutInput.textContent ?? "";
}

function setShortcutText(text: string) {
  if (shortcutText() !== text) shortcutInput.textContent = text;
}

function codeFromEvent(event: KeyboardEvent): string | undefined {
  if (event.code) return event.code;
  // WebView2 can drop `code` when the IME eats the keydown; recover the
  // physical key from `key` for printable keys and F-keys.
  if (/^[a-zA-Z]$/.test(event.key)) return `Key${event.key.toUpperCase()}`;
  if (/^[0-9]$/.test(event.key)) return `Digit${event.key}`;
  if (FUNCTION_KEY_CODE.test(event.key)) return event.key.toUpperCase();
  return undefined;
}

function heldModifiers(event: KeyboardEvent): string[] {
  const modifiers: string[] = [];
  if (event.ctrlKey) modifiers.push("Ctrl");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  if (event.metaKey) modifiers.push("Super");
  return modifiers;
}

function keyLabel(token: string): string {
  if (/^KEY[A-Z]$/.test(token)) return token.slice(3);
  if (/^DIGIT[0-9]$/.test(token)) return token.slice(5);
  if (/^NUMPAD[0-9]$/.test(token)) return `Num ${token.slice(6)}`;
  return KEY_LABELS[token] ?? token;
}

function prettyAccelerator(accelerator: string): string {
  if (!accelerator) return "";
  const tokens = accelerator.split("+");
  const key = tokens.pop() ?? "";
  return isWindows
    ? [...tokens.map((token) => WINDOWS_MODIFIER_LABELS[token] ?? token), keyLabel(key)].join("+")
    : `${tokens.map((token) => MAC_MODIFIER_LABELS[token] ?? token).join("")}${keyLabel(key)}`;
}

function prettyModifiers(modifiers: string[]): string {
  return isWindows
    ? modifiers.join("+")
    : modifiers.map((token) => MAC_MODIFIER_LABELS[token] ?? token).join("");
}

const SHORTCUT_WIDTH_MIN = 74;
const SHORTCUT_WIDTH_MAX = 190;
const SHORTCUT_WIDTH_RECORDING = 140;
const SHORTCUT_WIDTH_WARNING = 190;
let shortcutMeasure: CanvasRenderingContext2D | null = null;

// The idle field hugs its content (half the old fixed width) and only grows
// for long combos; recording widens it so the caret and hint fit comfortably.
function shortcutFieldWidth(text: string, emptyText: string): number {
  if (shortcutEditing) return SHORTCUT_WIDTH_RECORDING;
  if (!shortcutMeasure) shortcutMeasure = document.createElement("canvas").getContext("2d");
  if (!shortcutMeasure) return SHORTCUT_WIDTH_MIN;
  const style = getComputedStyle(shortcutInput);
  shortcutMeasure.font = style.font || `${style.fontSize} ${style.fontFamily}`;
  const measured = shortcutMeasure.measureText(text === "" ? emptyText : text).width;
  const chrome = text === "" ? 24 : 38; // borders and paddings around the ×
  return Math.min(
    SHORTCUT_WIDTH_MAX,
    Math.max(SHORTCUT_WIDTH_MIN, Math.ceil(measured + chrome)),
  );
}

function syncShortcutRecording() {
  shortcutField.classList.toggle(
    "shortcut-recording",
    shortcutEditing && shortcutText() === "",
  );
}

function renderShortcut() {
  shortcutField.classList.remove("shortcut-warning");
  const value = shortcutEditing ? shortcutDraft : current.toggle_shortcut;
  const text = prettyAccelerator(value);
  const placeholder = translate(
    current.resolved,
    shortcutEditing ? "settings.shortcut.listening" : "settings.shortcut.idle",
  );
  setShortcutText(text);
  shortcutInput.dataset.placeholder = placeholder;
  window.clearTimeout(shortcutHintTimer);
  shortcutHint.textContent = translate(current.resolved, "settings.shortcut.listening");
  shortcutClear.disabled = current.toggle_shortcut === "";
  shortcutField.classList.toggle("shortcut-no-clear", current.toggle_shortcut === "");
  shortcutField.style.width = `${shortcutFieldWidth(text, placeholder)}px`;
  syncShortcutRecording();
}

function hintShortcutNeedsModifier() {
  flashShortcutError();
  shortcutHint.textContent = translate(current.resolved, "settings.shortcut.modifierRequired");
  shortcutField.style.width = `${SHORTCUT_WIDTH_WARNING}px`;
  window.clearTimeout(shortcutHintTimer);
  shortcutHintTimer = window.setTimeout(() => {
    shortcutHint.textContent = translate(current.resolved, "settings.shortcut.listening");
    if (shortcutEditing && shortcutText() === "") {
      shortcutField.style.width = `${SHORTCUT_WIDTH_RECORDING}px`;
    }
  }, 1600);
}

function renderShortcutStatus() {
  if (!unavailableShortcut) {
    shortcutStatus.hidden = true;
    shortcutStatus.textContent = "";
    return;
  }
  shortcutStatus.textContent = translate(
    current.resolved,
    "settings.shortcut.unavailable",
  ).replace("{shortcut}", prettyAccelerator(unavailableShortcut));
  shortcutStatus.hidden = false;
}

function hintShortcutTaken() {
  flashShortcutError();
  shortcutField.classList.add("shortcut-warning");
  shortcutHint.textContent = translate(current.resolved, "settings.shortcut.taken");
  shortcutField.style.width = `${SHORTCUT_WIDTH_WARNING}px`;
  window.clearTimeout(shortcutHintTimer);
  shortcutHintTimer = window.setTimeout(() => {
    shortcutField.classList.remove("shortcut-warning");
    renderShortcut();
  }, 2400);
}

function flashShortcutError() {
  shortcutInput.classList.remove("shortcut-error");
  void shortcutInput.offsetWidth;
  shortcutInput.classList.add("shortcut-error");
  window.clearTimeout(shortcutFlashTimer);
  shortcutFlashTimer = window.setTimeout(
    () => shortcutInput.classList.remove("shortcut-error"),
    900,
  );
}

async function saveShortcut(accelerator: string) {
  shortcutSavePending = accelerator;
  if (shortcutSaveInFlight) return;
  shortcutSaveInFlight = true;
  try {
    while (shortcutSavePending !== undefined) {
      const next = shortcutSavePending;
      shortcutSavePending = undefined;
      if (next === current.toggle_shortcut) continue;
      const before = current.toggle_shortcut;
      // Show the new binding right away; a rejected registration reverts it.
      render({ ...current, toggle_shortcut: next });
      if (!isTauri) continue;
      try {
        const view = await invoke<SettingsView>("set_toggle_shortcut", { shortcut: next });
        unavailableShortcut = "";
        render(view);
      } catch (error) {
        console.warn("failed to set toggle shortcut", error);
        render({ ...current, toggle_shortcut: before });
        unavailableShortcut = next;
        renderShortcutStatus();
        hintShortcutTaken();
      }
    }
  } finally {
    shortcutSaveInFlight = false;
  }
}

shortcutInput.addEventListener("focus", () => {
  shortcutEditing = true;
  shortcutDraft = "";
  renderShortcut();
});

shortcutInput.addEventListener("blur", () => {
  if (!shortcutEditing) return;
  shortcutEditing = false;
  const next = shortcutDraft;
  renderShortcut();
  if (next !== "" && next !== current.toggle_shortcut) void saveShortcut(next);
});

shortcutInput.addEventListener("keydown", (event) => {
  if (!shortcutEditing) return;
  if (event.isComposing) return;
  if (event.key === "Escape") {
    event.preventDefault();
    shortcutEditing = false;
    shortcutDraft = "";
    renderShortcut();
    shortcutInput.blur();
    return;
  }
  if (event.key === "Tab") return;
  event.preventDefault();
  const modifiers = heldModifiers(event);
  if (MODIFIER_KEYS.has(event.key)) {
    setShortcutText(prettyModifiers(modifiers));
    syncShortcutRecording();
    return;
  }
  if ((event.key === "Backspace" || event.key === "Delete") && modifiers.length === 0) {
    shortcutDraft = "";
    renderShortcut();
    return;
  }
  const code = codeFromEvent(event);
  if (!code || (modifiers.length === 0 && !FUNCTION_KEY_CODE.test(code))) {
    hintShortcutNeedsModifier();
    return;
  }
  shortcutDraft = [...modifiers, code.toUpperCase()].join("+");
  setShortcutText(prettyAccelerator(shortcutDraft));
  shortcutInput.blur();
});

shortcutInput.addEventListener("keyup", (event) => {
  if (!shortcutEditing || !MODIFIER_KEYS.has(event.key)) return;
  setShortcutText(prettyModifiers(heldModifiers(event)));
  syncShortcutRecording();
});

// Keep the focus (and edit state) on the input; the click below then clears.
shortcutClear.addEventListener("pointerdown", (event) => event.preventDefault());
shortcutClear.addEventListener("click", () => {
  shortcutEditing = false;
  shortcutDraft = "";
  if (document.activeElement === shortcutInput) shortcutInput.blur();
  unavailableShortcut = "";
  renderShortcut();
  renderShortcutStatus();
  void saveShortcut("");
});

function previewOpacity() {
  const percent = opacityInput.valueAsNumber;
  opacityValue.textContent = `${percent}%`;
  updateOpacityProgress();
  if (!isTauri) return;
  void invoke("preview_opacity", { opacity: percent / 100 }).catch((error) =>
    console.warn("failed to preview opacity", error),
  );
}

async function saveOpacity() {
  const opacity = opacityInput.valueAsNumber / 100;
  if (!isTauri) {
    render({ ...current, opacity });
    return;
  }
  try {
    render(await invoke<SettingsView>("set_opacity", { opacity }));
  } catch (error) {
    console.warn("failed to update opacity", error);
    render(current);
  }
}

async function changeLanguage(language: LanguageSetting) {
  if (!isTauri) {
    render({ ...current, language, resolved: resolveLanguage(language) });
    return;
  }
  try {
    const view = await invoke<SettingsView>("set_language", { language });
    render(view);
  } catch (error) {
    console.warn("failed to set language", error);
    render(current);
  }
}

function scheduleScale() {
  if (scaleInFlight || previewFrame !== undefined || !pendingScale) {
    return;
  }
  if (pendingScale.save) {
    void flushScale();
  } else {
    previewFrame = requestAnimationFrame(() => {
      previewFrame = undefined;
      void flushScale();
    });
  }
}

async function flushScale() {
  if (scaleInFlight || !pendingScale) {
    return;
  }
  const request = pendingScale;
  pendingScale = undefined;
  scaleInFlight = true;
  try {
    if (request.save) {
      const view = await invoke<SettingsView>("set_scale", { scale: request.scale });
      if (!pendingScale) {
        scaleEditing = false;
      }
      render(view);
    } else {
      await invoke("preview_scale", { scale: request.scale });
    }
  } catch (error) {
    console.warn("failed to update scale", error);
    if (!pendingScale) {
      scaleEditing = false;
      render(current);
    }
  } finally {
    scaleInFlight = false;
    scheduleScale();
  }
}

function previewScale() {
  const scale = (scaleInput.valueAsNumber * DEFAULT_SCALE) / 100;
  scaleValue.textContent = percent(scale);
  updateScaleProgress();
  if (!isTauri) {
    return;
  }
  scaleEditing = true;
  pendingScale = { scale, save: false };
  scheduleScale();
}

function saveScale() {
  const scale = (scaleInput.valueAsNumber * DEFAULT_SCALE) / 100;
  if (!isTauri) {
    render({ ...current, scale });
    return;
  }
  scaleEditing = true;
  pendingScale = { scale, save: true };
  if (previewFrame !== undefined) {
    cancelAnimationFrame(previewFrame);
    previewFrame = undefined;
  }
  scheduleScale();
}

for (const input of inputs) {
  input.addEventListener("change", () => {
    if (input.checked) {
      void changeLanguage(input.value as LanguageSetting);
    }
  });
}

for (const tab of tabs) {
  tab.addEventListener("click", () => switchPage(tab.dataset.page as PageId));
  tab.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const index = tabs.indexOf(tab);
    const next = tabs[(index + (event.key === "ArrowDown" ? 1 : tabs.length - 1)) % tabs.length];
    next.focus();
    switchPage(next.dataset.page as PageId);
  });
}

// 导入区用自己的 <label>+<input> 原生触发选择器，不走共享输入的 JS click()，
// 避免 WKWebView 里连续导入时第二次点击被吞。
draftInput.addEventListener("change", () => {
  const file = draftInput.files?.[0];
  draftInput.value = "";
  if (file) void loadDraft({ kind: "file", file });
});

if (isTauri && isWindows) {
  // WebView2's renderer runs without the elevated token, so its file input cannot
  // open a picker while the pet is elevated; the host process shows the dialog.
  draftSlot.addEventListener("click", (event) => {
    event.preventDefault();
    if (creatingSkin || draftPicking) return;
    draftPicking = true;
    void invoke<string | null>("pick_skin_package")
      .then((path) => {
        if (path) void loadDraft({ kind: "path", path });
      })
      .catch((error) => {
        console.warn("failed to open skin package picker", error);
        if (draftSlot.dataset.state === "loaded") return;
        draftSlot.dataset.state = "error";
        setDraftHint("settings.create.err.pick");
        updateCreateState();
      })
      .finally(() => {
        draftPicking = false;
      });
  });
}

const PACKAGE_MAX_BYTES = 64 * 1024 * 1024;
// Rust 侧错误码带的是槽位，界面按包内文件名报缺。
const SLOT_FILES: Record<string, string> = {
  default: "default.png",
  "body-open": "default-without-body.png",
  "body-closed": "close-eyes-without-body.png",
  rise: "rise.png",
  "left-hand": "left-hand.png",
  "right-hand": "right-hand.png",
};

interface PackageInspection {
  present: string[];
  missing: string[];
}

interface DroppedPackage {
  name: string;
  size: number;
  package: string;
}

type DraftSource =
  | { kind: "file"; file: File }
  | { kind: "path"; path: string };

function fileNameFromPath(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? "";
}

function setDraftHintText(text: string) {
  delete draftHint.dataset.i18n;
  draftHint.textContent = text;
}

function setDraftHint(key: string) {
  setDraftHintText(translate(current.resolved, key));
}

function autoNameFromFile(fileName: string): string {
  const base = fileName.replace(/\.[^.]+$/, "").trim();
  return Array.from(base).slice(0, 40).join("").trim();
}

function formatFileSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function missingLayersText(files: string[]): string {
  const separator = current.resolved === "zh" ? "、" : ", ";
  return `${translate(current.resolved, "settings.create.packageMissing")} ${files.join(separator)}`;
}

// Rust 错误码 → 文案；`:后面是给控制台看的细节，界面上按包内文件名展开。
function packageErrorText(raw: unknown): string {
  const [code, ...rest] = String(raw).split(":");
  const detail = rest.join(":");
  switch (code) {
    case "missing_draft":
      return missingLayersText([SLOT_FILES[detail] ?? detail]);
    case "not_zip":
      return translate(current.resolved, "settings.create.err.notZip");
    case "too_large_package":
      return translate(current.resolved, "settings.create.err.packageLarge");
    case "canvas_mismatch":
      return translate(current.resolved, "settings.create.err.canvas");
    case "same_eyes":
      return translate(current.resolved, "settings.create.err.eyes");
    case "empty_layer":
      return translate(current.resolved, "settings.create.err.empty");
    case "not_png":
    case "interlaced":
      return translate(current.resolved, "settings.create.err.notPng");
    case "invalid_name":
      return translate(current.resolved, "settings.create.err.name");
    case "too_large":
      return translate(current.resolved, "settings.create.err.large");
    case "read_failed":
      return translate(current.resolved, "settings.create.err.read");
    default:
      return translate(current.resolved, "settings.create.err.generic");
  }
}

async function loadDraft(source: DraftSource) {
  const token = ++draftLoadToken;
  draftLoadedName = "";
  draftPackage = "";
  draftFileLabel.textContent = "";
  updateCreateState();

  const initialName =
    source.kind === "file" ? source.file.name : fileNameFromPath(source.path);
  if (!initialName.toLowerCase().endsWith(".zip")) {
    draftSlot.dataset.state = "error";
    setDraftHint("settings.create.err.notZip");
    return;
  }
  if (source.kind === "file" && source.file.size > PACKAGE_MAX_BYTES) {
    draftSlot.dataset.state = "error";
    setDraftHint("settings.create.err.packageLarge");
    return;
  }

  draftSlot.dataset.state = "loading";
  setDraftHint("settings.create.loading");
  try {
    const loaded =
      source.kind === "file"
        ? {
            name: source.file.name,
            size: source.file.size,
            package: bytesToBase64(new Uint8Array(await source.file.arrayBuffer())),
          }
        : await invoke<DroppedPackage>("read_dropped_package", { path: source.path });
    if (token !== draftLoadToken) return;
    draftPackage = loaded.package;
    if (isTauri) {
      const inspection = await invoke<PackageInspection>("inspect_user_skin_package", {
        package: draftPackage,
      });
      if (token !== draftLoadToken) return;
      if (inspection.missing.length) {
        draftSlot.dataset.state = "error";
        draftPackage = "";
        setDraftHintText(missingLayersText(inspection.missing));
        return;
      }
    }
    draftSlot.dataset.state = "loaded";
    draftLoadedName = loaded.name;
    draftFileLabel.textContent = `${loaded.name} · ${formatFileSize(loaded.size)}`;
    setDraftHint("settings.create.packageReady");
    const auto = autoNameFromFile(loaded.name);
    if (!draftNameInput.value.trim() || draftNameInput.value === draftAutoName) {
      draftNameInput.value = auto;
    }
    draftAutoName = auto;
  } catch (error) {
    if (token !== draftLoadToken) return;
    console.warn("failed to inspect skin package", error);
    draftSlot.dataset.state = "error";
    draftPackage = "";
    setDraftHintText(packageErrorText(error));
  } finally {
    if (token === draftLoadToken) updateCreateState();
  }
}

let draftDragDepth = 0;
let draftDragHint: { text: string; i18n: string | null } | null = null;

function canDropDraft(): boolean {
  return !creatingSkin && !pages.create.hidden && !createImportPanel.hidden;
}

function dragHasFiles(event: DragEvent): boolean {
  return Array.from(event.dataTransfer?.types ?? []).includes("Files");
}

function setDraftDragging(active: boolean) {
  if (active) {
    draftSlot.dataset.dragging = "true";
    if (!draftDragHint) {
      draftDragHint = {
        text: draftHint.textContent ?? "",
        i18n: draftHint.dataset.i18n ?? null,
      };
    }
    delete draftHint.dataset.i18n;
    draftHint.textContent = translate(current.resolved, "settings.create.dropHint");
    return;
  }
  delete draftSlot.dataset.dragging;
  if (!draftDragHint) return;
  const hint = draftDragHint;
  draftDragHint = null;
  if (hint.i18n) {
    draftHint.dataset.i18n = hint.i18n;
    draftHint.textContent = translate(current.resolved, hint.i18n);
  } else {
    delete draftHint.dataset.i18n;
    draftHint.textContent = hint.text;
  }
}

function clearDraftDrag() {
  draftDragDepth = 0;
  setDraftDragging(false);
}

createImportPanel.addEventListener("dragenter", (event) => {
  if (!dragHasFiles(event) || !canDropDraft()) return;
  event.preventDefault();
  draftDragDepth += 1;
  setDraftDragging(true);
});

createImportPanel.addEventListener("dragover", (event) => {
  if (!dragHasFiles(event)) return;
  if (!canDropDraft()) {
    clearDraftDrag();
    return;
  }
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
  setDraftDragging(true);
});

createImportPanel.addEventListener("dragleave", () => {
  if (draftDragDepth === 0) return;
  draftDragDepth -= 1;
  if (draftDragDepth === 0) setDraftDragging(false);
});

createImportPanel.addEventListener("drop", (event) => {
  if (!dragHasFiles(event)) return;
  event.preventDefault();
  clearDraftDrag();
  if (!canDropDraft()) return;
  const files = Array.from(event.dataTransfer?.files ?? []);
  const file =
    files.find((item) => item.name.toLowerCase().endsWith(".zip")) ?? files[0];
  if (file) void loadDraft({ kind: "file", file });
});

document.addEventListener("dragover", (event) => {
  if (!dragHasFiles(event)) return;
  event.preventDefault();
  const inside =
    event.target instanceof Node &&
    createImportPanel.contains(event.target) &&
    canDropDraft();
  if (!inside && event.dataTransfer) event.dataTransfer.dropEffect = "none";
});

document.addEventListener("drop", (event) => {
  if (!dragHasFiles(event)) return;
  event.preventDefault();
  const inside =
    event.target instanceof Node && createImportPanel.contains(event.target);
  if (!inside) clearDraftDrag();
});

window.addEventListener("blur", clearDraftDrag);
document.addEventListener("dragend", clearDraftDrag);

function pickDroppedPath(paths: string[]): string | undefined {
  return (
    paths.find((path) => fileNameFromPath(path).toLowerCase().endsWith(".zip")) ??
    paths[0]
  );
}

function initNativeDrop() {
  void getCurrentWebview()
    .onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "leave") {
        clearDraftDrag();
        return;
      }
      if (payload.type === "drop") {
        clearDraftDrag();
        if (!canDropDraft()) return;
        const path = pickDroppedPath(payload.paths);
        if (path) void loadDraft({ kind: "path", path });
        return;
      }
      if (!canDropDraft()) {
        clearDraftDrag();
        return;
      }
      setDraftDragging(true);
    })
    .catch((error) => console.warn("failed to listen for native file drops", error));
}

draftNameInput.addEventListener("input", updateCreateState);
createButton.addEventListener("click", () => void createCharacter());

function updateCreateState() {
  const loaded =
    draftSlot.dataset.state === "loaded" && Boolean(draftLoadedName) && Boolean(draftPackage);
  const named = draftNameInput.value.trim().length > 0;
  createButton.disabled = creatingSkin || !loaded || !named;
  draftInput.disabled = creatingSkin;
}

function setCreateStatus(state: "idle" | "busy" | "error", text?: string) {
  delete createStatus.dataset.i18n;
  if (state === "idle") {
    delete createStatus.dataset.state;
    createStatus.textContent = "";
    createStatus.hidden = true;
    return;
  }
  createStatus.hidden = false;
  createStatus.dataset.state = state;
  createStatus.textContent = text ?? "";
}

function resetCreateForm() {
  draftLoadToken += 1;
  draftLoadedName = "";
  draftPackage = "";
  draftAutoName = "";
  clearDraftDrag();
  delete draftSlot.dataset.state;
  draftInput.value = "";
  draftFileLabel.textContent = "";
  draftHint.dataset.i18n = "settings.create.importHint";
  draftHint.textContent = translate(current.resolved, "settings.create.importHint");
  draftNameInput.value = "";
  setCreateStatus("idle");
  updateCreateState();
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let index = 0; index < bytes.length; index += 1) {
    binary += String.fromCharCode(bytes[index]);
  }
  return btoa(binary);
}

async function createCharacter() {
  if (!isTauri || creatingSkin) return;
  const name = draftNameInput.value.trim();
  if (!name || !draftLoadedName || !draftPackage) return;
  creatingSkin = true;
  updateCreateState();
  setCreateStatus("busy", translate(current.resolved, "settings.create.reading"));
  try {
    const payload = await invoke<UserSkinPayload>("create_user_skin", {
      name,
      package: draftPackage,
    });
    const pack = registerUserSkin(payload);
    if (!pack) throw new Error("invalid_user_skin");
    const view = await invoke<SettingsView>("set_skin", { skin: pack.id });
    render(view);
    resetCreateForm();
    createGuide.resetProgress();
    switchPage("characters");
  } catch (error) {
    console.warn("failed to create skin", error);
    setCreateStatus("error", packageErrorText(error));
  } finally {
    creatingSkin = false;
    updateCreateState();
  }
}

manageImportButton.addEventListener("click", openImportPage);
manageEmptyImportButton.addEventListener("click", openImportPage);
renameClose.addEventListener("click", closeRenameModal);
renameCancel.addEventListener("click", closeRenameModal);
renameConfirm.addEventListener("click", () => void confirmRename());
renameInput.addEventListener("input", () => {
  if (!renameError.hidden) renameError.hidden = true;
});
renameInput.addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    event.preventDefault();
    void confirmRename();
  }
});
renameModal.addEventListener("click", (event) => {
  if (event.target === renameModal) closeRenameModal();
});
deleteClose.addEventListener("click", closeDeleteModal);
deleteCancel.addEventListener("click", closeDeleteModal);
deleteConfirm.addEventListener("click", () => void confirmDelete());
deleteModal.addEventListener("click", (event) => {
  if (event.target === deleteModal) closeDeleteModal();
});

for (const item of menuItems) {
  item.addEventListener("click", () => switchMenu(item.dataset.menu ?? "characters"));
  item.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    const index = menuItems.indexOf(item);
    const next =
      menuItems[
        (index + (event.key === "ArrowRight" ? 1 : menuItems.length - 1)) % menuItems.length
      ];
    next.focus();
    switchMenu(next.dataset.menu ?? "characters");
  });
}

scaleInput.addEventListener("input", previewScale);
scaleInput.addEventListener("change", () => void saveScale());

dragDisabledInput.addEventListener("change", () =>
  void changeDragDisabled(dragDisabledInput.checked),
);
hidePetInput.addEventListener("change", () => void changePetHidden(hidePetInput.checked));
taskbarIconInput.addEventListener("change", () =>
  void changeTaskbarIcon(taskbarIconInput.checked),
);
autoStartInput.addEventListener("change", () => void changeAutoStart(autoStartInput.checked));
opacityInput.addEventListener("input", previewOpacity);
opacityInput.addEventListener("change", () => void saveOpacity());

checkUpdateButton.addEventListener("click", () => {
  if (updateState === "available") {
    if (canSelfUpdate && pendingUpdate) {
      void installUpdate();
      return;
    }
    if (isTauri) {
      void invoke("open_latest_release").catch((error) =>
        console.warn("failed to open release page", error),
      );
    } else {
      window.open(RELEASES_URL, "_blank", "noopener");
    }
    return;
  }
  void checkForUpdates();
});

closeButton.addEventListener("click", () => {
  if (isTauri) {
    void getCurrentWindow().close();
  }
});

const logsButton = document.querySelector<HTMLButtonElement>("#view-logs")!;
logsButton.addEventListener("click", () => {
  if (!isTauri) return;
  void invoke("reveal_log_file")
    .then(() => void getCurrentWindow().close())
    .catch((error) => console.warn("failed to reveal logs", error));
});

const quitButton = document.querySelector<HTMLButtonElement>("#quit-app")!;
quitButton.addEventListener("click", () => {
  if (!isTauri) return;
  void invoke("quit_app").catch((error) => console.warn("failed to quit app", error));
});

const emailLink = document.querySelector<HTMLAnchorElement>(".legal-email a")!;
emailLink.addEventListener("click", (event) => {
  if (!isTauri) return;
  event.preventDefault();
  void invoke("open_author_email").catch((error) => console.warn("failed to open email", error));
});

const LICENSES: ReadonlyArray<readonly [string, string]> = [
  ["@tauri-apps/api", "(Apache-2.0 OR MIT)"],
  ["@tauri-apps/plugin-updater", "(Apache-2.0 OR MIT)"],
  ["@tauri-apps/plugin-process", "(Apache-2.0 OR MIT)"],
  ["tauri", "(Apache-2.0 OR MIT)"],
  ["tauri-plugin-updater", "(Apache-2.0 OR MIT)"],
  ["tauri-plugin-process", "(Apache-2.0 OR MIT)"],
  ["serde", "(MIT OR Apache-2.0)"],
  ["serde_json", "(MIT OR Apache-2.0)"],
  ["sys-locale", "(MIT OR Apache-2.0)"],
  ["gilrs", "(Apache-2.0 OR MIT)"],
  ["objc2-app-kit", "(Zlib OR Apache-2.0 OR MIT)"],
  ["objc2-core-graphics", "(Zlib OR Apache-2.0 OR MIT)"],
  ["objc2-foundation", "MIT"],
  ["windows-sys", "(MIT OR Apache-2.0)"],
];

licenseRows.replaceChildren(
  ...LICENSES.map(([name, license]) => {
    const row = document.createElement("tr");
    const nameCell = document.createElement("td");
    nameCell.className = "license-name";
    nameCell.textContent = name;
    const colonCell = document.createElement("td");
    colonCell.className = "license-colon";
    colonCell.textContent = ":";
    const licenseCell = document.createElement("td");
    licenseCell.className = "license-text";
    licenseCell.textContent = license;
    row.append(nameCell, colonCell, licenseCell);
    return row;
  }),
);

function openLicenses() {
  licensesModal.hidden = false;
  licensesPanel.focus();
}

function closeLicenses() {
  licensesModal.hidden = true;
}

function openAbout() {
  aboutModal.hidden = false;
  aboutPanel.focus();
}

function closeAbout() {
  aboutModal.hidden = true;
}

openLicensesLink.addEventListener("click", openLicenses);
licensesClose.addEventListener("click", closeLicenses);
licensesModal.addEventListener("click", (event) => {
  if (event.target === licensesModal) {
    closeLicenses();
  }
});
openAboutLink.addEventListener("click", openAbout);
aboutClose.addEventListener("click", closeAbout);
aboutModal.addEventListener("click", (event) => {
  if (event.target === aboutModal) {
    closeAbout();
  }
});
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape") return;
  if (!renameModal.hidden) {
    closeRenameModal();
    return;
  }
  if (!deleteModal.hidden) {
    closeDeleteModal();
    return;
  }
  if (!licensesModal.hidden) closeLicenses();
  if (!aboutModal.hidden) closeAbout();
});

async function init() {
  const requestedPage = new URLSearchParams(window.location.search).get("page");
  if (
    requestedPage === "general" ||
    requestedPage === "characters" ||
    requestedPage === "create" ||
    requestedPage === "playground"
  ) {
    switchPage(requestedPage);
  }
  if (isTauri) {
    try {
      appVersion = await getVersion();
    } catch (error) {
      console.warn("failed to read app version", error);
    }
  }
  currentVersion.textContent = displayVersion(appVersion);
  renderUpdate();
  if (!isTauri) {
    render({ ...current, language: "system", resolved: resolveLanguage("system") });
    return;
  }
  await ensureUserSkinsLoaded();
  try {
    render(await invoke<SettingsView>("get_settings"));
  } catch (error) {
    console.warn("failed to load settings", error);
    render(current);
  }
  try {
    const available = await invoke<boolean>("toggle_shortcut_available");
    if (!available && current.toggle_shortcut) {
      unavailableShortcut = current.toggle_shortcut;
      renderShortcutStatus();
    }
  } catch (error) {
    console.warn("failed to read shortcut availability", error);
  }
  await listen<SettingsView>("settings:changed", (event) => render(event.payload));
  await listen<string>("settings:navigate", (event) => {
    const page = event.payload;
    if (page === "general" || page === "characters" || page === "create" || page === "playground") {
      switchPage(page);
    }
  });
  void getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (!focused) return;
    armPointerIdle();
  });
}

const playground = initPlayground({
  getLanguage: () => current.resolved,
});
const createGuide = initCreateGuide({
  getLanguage: () => current.resolved,
});
if (isTauri) initNativeDrop();
void init();
