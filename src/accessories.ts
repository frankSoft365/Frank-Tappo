// Side accessories: a directory under src/assets/accessories/ = manifest.json + one static PNG.
// The accessory itself never animates. Placement resolves in order: the active skin's manual
// mount (mounts.side) wins; otherwise the accessory's relative anchor `attach` is measured
// against the character's opaque bounds, so one pack can sit on every skin (including user
// packs) without per-skin numbers. No mount and no attach simply hides it.
// The equipped id comes from settings.

import { getActiveSkin } from "./skins";
import type { SideMount, SkinPack } from "./skins";

/// 相对锚点：u 从主体 alpha 包围盒左边缘向右、v 从顶边缘向下，取值 0–1。
export type AccessoryAttach = { u: number; v: number };

export type SideAccessoryManifest = {
  format: number;
  id: string;
  name: { zh?: string; en?: string };
  kind: "side";
  side: "left" | "right";
  file: string;
  width: number;
  layer: "front" | "behind";
  attach?: AccessoryAttach;
  sha256: string;
};

type SideAccessoryPack = {
  manifest: SideAccessoryManifest;
  url: string;
};

export type AccessoryEntry = {
  id: string;
  name: SideAccessoryManifest["name"];
  url: string;
  width: number;
  side: SideAccessoryManifest["side"];
  layer: SideAccessoryManifest["layer"];
  attach: SideAccessoryManifest["attach"];
};

const manifestModules = import.meta.glob<SideAccessoryManifest>(
  "./assets/accessories/*/manifest.json",
  { eager: true, import: "default" },
);
const imageUrls = import.meta.glob<string>("./assets/accessories/*/*.png", {
  eager: true,
  query: "?url",
  import: "default",
});

function isUsable(manifest: SideAccessoryManifest | undefined): manifest is SideAccessoryManifest {
  return (
    !!manifest &&
    manifest.format === 0 &&
    manifest.kind === "side" &&
    (manifest.side === "left" || manifest.side === "right") &&
    (manifest.layer === "front" || manifest.layer === "behind") &&
    Number.isFinite(manifest.width) &&
    manifest.width > 0 &&
    typeof manifest.id === "string" &&
    typeof manifest.file === "string"
  );
}

const packs = new Map<string, SideAccessoryPack>();
for (const [path, manifest] of Object.entries(manifestModules)) {
  const [dir] = path.split("/").slice(-2);
  if (!isUsable(manifest)) {
    console.warn(`配件包 "${dir}" 的 manifest 不完整，已跳过`);
    continue;
  }
  const url = imageUrls[`./assets/accessories/${dir}/${manifest.file}`];
  if (!url) {
    console.warn(`配件包 "${dir}" 缺少文件 ${manifest.file}，已跳过`);
    continue;
  }
  if (manifest.id !== dir) {
    console.warn(`配件包目录 "${dir}" 与 manifest.id "${manifest.id}" 不一致`);
  }
  packs.set(manifest.id, { manifest, url });
}

export function listAccessories(): AccessoryEntry[] {
  return [...packs.values()].map(({ manifest, url }) => ({
    id: manifest.id,
    name: manifest.name,
    url,
    width: manifest.width,
    side: manifest.side,
    layer: manifest.layer,
    attach: manifest.attach,
  }));
}

type OpaqueBox = { x: number; y: number; w: number; h: number };
export type MountRequest = { side: "left" | "right"; attach?: AccessoryAttach };

// Measured once per layer URL; failed measurements cache as null so a broken pack does not
// re-scan on every skin switch. User-pack Blob URLs change on re-register, so the key is safe.
const opaqueBoxes = new Map<string, Promise<OpaqueBox | null>>();

function measureOpaqueBox(url: string): Promise<OpaqueBox | null> {
  let measured = opaqueBoxes.get(url);
  if (!measured) {
    measured = (async () => {
      try {
        const image = new Image();
        image.src = url;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (!context || canvas.width === 0 || canvas.height === 0) return null;
        context.drawImage(image, 0, 0);
        const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
        let minX = canvas.width;
        let minY = canvas.height;
        let maxX = -1;
        let maxY = -1;
        for (let y = 0; y < canvas.height; y += 1) {
          for (let x = 0; x < canvas.width; x += 1) {
            if (data[(y * canvas.width + x) * 4 + 3] === 0) continue;
            if (x < minX) minX = x;
            if (x > maxX) maxX = x;
            if (y < minY) minY = y;
            if (y > maxY) maxY = y;
          }
        }
        if (maxX < 0) return null;
        return { x: minX, y: minY, w: maxX - minX + 1, h: maxY - minY + 1 };
      } catch (error) {
        console.warn(`配件锚点测量失败：${url}`, error);
        return null;
      }
    })();
    opaqueBoxes.set(url, measured);
  }
  return measured;
}

// head1 is the stable bust (arms live in body1-3), so the anchor does not drift between
// hand states; frames packs use the whole up|open frame instead.
function anchorUrl(pack: SkinPack): string | undefined {
  return pack.mode === "layers"
    ? pack.layers.head1 ?? pack.layers.image
    : pack.frames["up|open"];
}

/// Manual per-skin mount beats the accessory's relative anchor; both absent means "hide".
export async function resolveMount(skin: SkinPack, accessory: MountRequest): Promise<SideMount | null> {
  const manual = skin.manifest.mounts?.side?.[accessory.side];
  if (manual) return manual;
  const attach = accessory.attach;
  if (!attach || !Number.isFinite(attach.u) || !Number.isFinite(attach.v)) return null;
  const url = anchorUrl(skin);
  if (!url) return null;
  const box = await measureOpaqueBox(url);
  if (!box) return null;
  const clamp01 = (value: number) => Math.min(1, Math.max(0, value));
  return {
    x: box.x + clamp01(attach.u) * box.w,
    y: box.y + clamp01(attach.v) * box.h,
    align: accessory.side === "right" ? "bottom-right" : "bottom-left",
  };
}

let equippedId: string | null = null;
// Measuring the anchor is async, so overlapping skin switches could otherwise land in
// measurement order. Only the newest apply may touch the DOM.
let applyGeneration = 0;

function apply() {
  const generation = ++applyGeneration;
  const img = document.querySelector<HTMLImageElement>("#side-accessory");
  if (!img) return;
  const pack = equippedId ? packs.get(equippedId) : undefined;
  const skin = pack ? getActiveSkin() : null;
  if (!pack || !skin) {
    img.hidden = true;
    return;
  }
  void place(img, pack, skin, generation);
}

async function place(
  img: HTMLImageElement,
  pack: SideAccessoryPack,
  skin: SkinPack,
  generation: number,
) {
  const mount = await resolveMount(skin, pack.manifest);
  if (generation !== applyGeneration) return;
  if (!mount) {
    img.hidden = true;
    return;
  }
  if (img.getAttribute("src") !== pack.url) img.src = pack.url;
  img.hidden = false;
  img.style.setProperty("--acc-width", String(pack.manifest.width));
  img.style.setProperty("--acc-x", String(mount.x));
  img.style.setProperty("--acc-y", String(mount.y));
  img.dataset.align = mount.align;
  img.dataset.layer = pack.manifest.layer;
  img.alt = pack.manifest.name.zh ?? pack.manifest.name.en ?? pack.manifest.id;
}

export function initAccessories() {
  document.addEventListener("tappo:skin", apply);
  apply();
}

export function equipAccessory(id?: string | null) {
  const wanted = id?.trim();
  if (wanted && wanted !== "none") {
    if (!packs.has(wanted)) {
      console.warn(`配件 "${wanted}" 不可用，已保持不装备`);
      equippedId = null;
      apply();
      return;
    }
    equippedId = wanted;
  } else {
    equippedId = null;
  }
  apply();
}