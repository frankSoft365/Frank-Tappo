// Skin packs: a directory under src/assets/skins/. Two contract formats:
//   format 0 = six whole-frame PNGs (hand × eyes matrix), switched by visibility;
//   format 1 = layer stack: image + head1/head2 + body1/body2/body3 on one canvas.
// The state machine in main.ts only flips #stage[data-hand][data-eyes]; this module is
// the socket between those states and a pack's pixels and display numbers, so adding a
// character never touches blink/tap code.
//
// User packs created in the 创作 page live in the app data dir instead of the bundle;
// the Rust side reads them back as base64 and we turn each layer into a Blob URL at
// runtime (no asset-protocol scope changes).

import { invoke } from "@tauri-apps/api/core";

export type Hand = "up" | "left" | "right";
export type Eyes = "open" | "closed";
export type FrameKey = `${Hand}|${Eyes}`;
export type LayerName = "image" | "head1" | "head2" | "body1" | "body2" | "body3";

export type SideMount = { x: number; y: number; align: "bottom-left" | "bottom-right" };

export type SkinManifest = {
  format: number;
  id: string;
  name: { zh?: string; en?: string };
  canvas: { width: number; height: number };
  display: {
    width: number;
    drop: number;
  };
  mounts?: {
    side?: {
      left?: SideMount;
      right?: SideMount;
    };
  };
  frames?: {
    state: { hand: Hand; eyes: Eyes };
    file: string;
    md5?: string;
    sha256: string;
  }[];
  layers?: Partial<Record<LayerName, string>>;
};

export type SkinPack = {
  id: string;
  manifest: SkinManifest;
  origin: "builtin" | "user";
  mode: "frames" | "layers";
  frames: Partial<Record<FrameKey, string>>;
  layers: Partial<Record<LayerName, string>>;
  /// Layers mode only: head1 + body1 present, so blink/hand states can actually change.
  animated: boolean;
  previewUrl: string;
};

export const DEFAULT_SKIN_ID = "xigerika";

const FRAME_SLOTS: Record<FrameKey, string> = {
  "up|open": "pet-art",
  "left|open": "pet-art-left",
  "right|open": "pet-art-right",
  "up|closed": "pet-art-eyes",
  "left|closed": "pet-art-eyes-left",
  "right|closed": "pet-art-eyes-right",
};

const LAYER_NAMES: LayerName[] = ["image", "head1", "head2", "body1", "body2", "body3"];

const LAYER_SLOTS: Record<LayerName, string> = {
  image: "pet-image",
  head1: "pet-head-1",
  head2: "pet-head-2",
  body1: "pet-body-1",
  body2: "pet-body-2",
  body3: "pet-body-3",
};

const ALL_FRAMES = Object.keys(FRAME_SLOTS) as FrameKey[];

const manifestModules = import.meta.glob<SkinManifest>("./assets/skins/*/manifest.json", {
  eager: true,
  import: "default",
});
const imageUrls = import.meta.glob<string>("./assets/skins/*/*.png", {
  eager: true,
  query: "?url",
  import: "default",
});

function buildPack(dir: string, manifest: SkinManifest): SkinPack | null {
  if (!manifest.display) {
    console.warn(`skin pack "${dir}" 不完整，已跳过：缺 display`);
    return null;
  }

  if (manifest.format === 1) {
    const layers: Partial<Record<LayerName, string>> = {};
    for (const name of LAYER_NAMES) {
      const file = manifest.layers?.[name];
      if (!file) continue;
      const url = imageUrls[`./assets/skins/${dir}/${file}`];
      if (url) layers[name] = url;
      else console.warn(`skin pack "${dir}" 声明了图层 ${name}（${file}）但文件不存在，按缺层处理`);
    }
    if (!layers.image) {
      console.warn(`skin pack "${dir}" 缺完整图 image 图层，已跳过`);
      return null;
    }
    return {
      id: manifest.id,
      manifest,
      origin: "builtin",
      mode: "layers",
      frames: {},
      layers,
      animated: Boolean(layers.head1 && layers.body1),
      previewUrl: layers.image,
    };
  }

  if (manifest.format === 0) {
    const frames: Partial<Record<FrameKey, string>> = {};
    for (const frame of manifest.frames ?? []) {
      const url = imageUrls[`./assets/skins/${dir}/${frame.file}`];
      if (url) frames[`${frame.state.hand}|${frame.state.eyes}` as FrameKey] = url;
    }
    const missing = ALL_FRAMES.filter((key) => !frames[key]);
    if (missing.length > 0) {
      console.warn(`skin pack "${dir}" 不完整，已跳过：缺 ${missing.join(", ")}`);
      return null;
    }
    return {
      id: manifest.id,
      manifest,
      origin: "builtin",
      mode: "frames",
      frames,
      layers: {},
      animated: false,
      previewUrl: frames["up|open"]!,
    };
  }

  console.warn(`skin pack "${dir}" 的 format = ${manifest.format} 不认识，已跳过`);
  return null;
}

const builtinPacks = new Map<string, SkinPack>();
const packs = new Map<string, SkinPack>();
for (const [path, manifest] of Object.entries(manifestModules)) {
  const [dir] = path.split("/").slice(-2);
  const pack = buildPack(dir, manifest);
  if (pack) {
    builtinPacks.set(pack.id, pack);
    packs.set(pack.id, pack);
  }
}

export function listSkins(): SkinPack[] {
  return [...packs.values()];
}

export type UserSkinPayload = {
  manifest: SkinManifest;
  /// Layer name → base64 PNG bytes (as written by the Rust import pipeline).
  images: Record<string, string>;
};

const isTauriWindow = "__TAURI_INTERNALS__" in window;
// Blob URLs we mint for user packs, kept so a re-register can revoke the old set.
const userSkinUrls = new Map<string, string[]>();

function base64ToBytes(text: string): Uint8Array<ArrayBuffer> {
  const binary = atob(text);
  const buffer = new ArrayBuffer(binary.length);
  const bytes = new Uint8Array(buffer);
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return bytes;
}

export function registerUserSkin(payload: UserSkinPayload): SkinPack | null {
  const { manifest } = payload;
  if (!manifest || manifest.format !== 1 || !manifest.display || !manifest.canvas) {
    console.warn("user skin 载荷不完整，已跳过", manifest?.id);
    return null;
  }
  const previous = userSkinUrls.get(manifest.id);
  if (previous) for (const url of previous) URL.revokeObjectURL(url);
  const urls: string[] = [];
  userSkinUrls.set(manifest.id, urls);
  const layers: Partial<Record<LayerName, string>> = {};
  for (const name of LAYER_NAMES) {
    const data = payload.images?.[name];
    if (!data) continue;
    const url = URL.createObjectURL(new Blob([base64ToBytes(data)], { type: "image/png" }));
    urls.push(url);
    layers[name] = url;
  }
  if (!layers.image) {
    console.warn(`user skin "${manifest.id}" 缺 image 图层，已跳过`);
    return null;
  }
  const pack: SkinPack = {
    id: manifest.id,
    manifest,
    origin: "user",
    mode: "layers",
    frames: {},
    layers,
    animated: Boolean(layers.head1 && layers.body1),
    previewUrl: layers.image,
  };
  packs.set(pack.id, pack);
  return pack;
}

export function unregisterUserSkin(id: string): void {
  const pack = packs.get(id);
  if (!pack || pack.origin !== "user") return;
  const urls = userSkinUrls.get(id);
  if (urls) {
    for (const url of urls) URL.revokeObjectURL(url);
    userSkinUrls.delete(id);
  }
  const builtin = builtinPacks.get(id);
  if (builtin) packs.set(id, builtin);
  else packs.delete(id);
}

let userSkinsLoaded = false;
let userSkinsPromise: Promise<void> | null = null;

/// Pulls every user pack from the app data dir once per window; unknown ids in
/// applySkin pass force so a skin created in the settings window lands here too.
export function ensureUserSkinsLoaded(force = false): Promise<void> {
  if (!isTauriWindow) return Promise.resolve();
  if (userSkinsLoaded && !force) return Promise.resolve();
  userSkinsPromise ??= invoke<UserSkinPayload[]>("list_user_skins")
    .then((list) => {
      const keep = new Set(
        list
          .map((payload) => payload.manifest?.id)
          .filter((id): id is string => typeof id === "string" && id.length > 0),
      );
      for (const id of [...userSkinUrls.keys()]) {
        if (!keep.has(id)) unregisterUserSkin(id);
      }
      for (const payload of list) registerUserSkin(payload);
      userSkinsLoaded = true;
    })
    .catch((error) => console.warn("failed to load user skins", error))
    .finally(() => {
      userSkinsPromise = null;
    });
  return userSkinsPromise;
}

let currentSkinId: string | null = null;
// Swaps decode before touching the DOM, so two overlapping switches could otherwise finish
// in decode-completion order. Only the newest call may apply; older ones abandon their swap.
let applyGeneration = 0;

function packUrls(pack: SkinPack): string[] {
  return Object.values(pack.mode === "frames" ? pack.frames : pack.layers).filter(
    (url): url is string => typeof url === "string",
  );
}

export async function applySkin(id?: string | null): Promise<string | null> {
  const requested = id ?? DEFAULT_SKIN_ID;
  if (!packs.has(requested)) await ensureUserSkinsLoaded(true);
  const generation = ++applyGeneration;
  if (requested === currentSkinId) return requested;
  const pack = packs.get(requested) ?? packs.get(DEFAULT_SKIN_ID) ?? listSkins()[0];
  if (!pack) {
    console.warn("没有任何可用的皮肤包");
    return null;
  }
  if (pack.id !== requested) {
    console.warn(`skin "${requested}" 不可用，回退到 "${pack.id}"`);
  }

  // Decode before swapping so the stage never shows half old / half new frames.
  await Promise.allSettled(
    packUrls(pack).map(async (url) => {
      const img = new Image();
      img.src = url;
      await img.decode();
    }),
  );
  if (generation !== applyGeneration) return currentSkinId;

  const root = document.documentElement;
  if (pack.mode === "frames") {
    for (const key of ALL_FRAMES) {
      const el = document.getElementById(FRAME_SLOTS[key]);
      if (el instanceof HTMLImageElement) el.src = pack.frames[key]!;
    }
    root.dataset.skinFormat = "0";
    delete root.dataset.skinAnimated;
    delete root.dataset.layerHead2;
    delete root.dataset.layerBody2;
    delete root.dataset.layerBody3;
  } else {
    for (const name of LAYER_NAMES) {
      const el = document.getElementById(LAYER_SLOTS[name]);
      if (!(el instanceof HTMLImageElement)) continue;
      const url = pack.layers[name];
      if (url) el.src = url;
      else el.removeAttribute("src");
    }
    root.dataset.skinFormat = "1";
    root.dataset.skinAnimated = pack.animated ? "1" : "0";
    root.dataset.layerHead2 = pack.layers.head2 ? "1" : "0";
    root.dataset.layerBody2 = pack.layers.body2 ? "1" : "0";
    root.dataset.layerBody3 = pack.layers.body3 ? "1" : "0";
  }

  const pet = document.querySelector<HTMLElement>("#pet");
  if (pet) {
    const { canvas, display } = pack.manifest;
    const set = (name: string, value: string | number) => pet.style.setProperty(name, String(value));
    set("--skin-width", display.width);
    set("--skin-canvas-w", canvas.width);
    set("--skin-canvas-h", canvas.height);
    set("--skin-drop", display.drop);
    // Pixel art scaled up past its canvas must stay crisp; downscaled packs keep
    // the browser's smoothing (matches the built-in 459-wide pack at 300).
    root.dataset.skinUpscale = display.width > canvas.width ? "1" : "0";
  }

  currentSkinId = pack.id;
  document.documentElement.dataset.skin = pack.id;
  // Accessories hang off the active skin's mounts, so they re-place whenever this fires.
  document.dispatchEvent(new CustomEvent<string>("tappo:skin", { detail: pack.id }));
  return pack.id;
}

export function getActiveSkin(): SkinPack | null {
  return currentSkinId ? packs.get(currentSkinId) ?? null : null;
}
