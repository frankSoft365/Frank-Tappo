//! 创作页的「导入角色包 → 生成角色」管线。
//!
//! 画师把六张设计稿按固定文件名打成一个 ZIP，前端把整包以 base64 传进来
//! （不碰文件系统，省掉 Tauri 文件选择插件）；这里解包后仍走原来的六图契约：
//! 解码、校验、alpha 并集裁剪、显示参数计算，然后把六层 + manifest 落到
//! `<app_data>/skins/<id>/`。运行时由前端 `list_user_skins` 读回并注册。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// 与内置包一致的角色显示宽度（392 设计空间的 px），新角色按裁剪后的画布宽等比缩放。
const DISPLAY_WIDTH: u32 = 300;
/// `#pet-controls` 用 margin-top: -2u 压进舞台 2px，站线要抬这 2px 才贴板顶。
const BOARD_OVERLAP_PX: f64 = 2.0;
const MAX_SIDE: u32 = 2048;
const NAME_MAX_CHARS: usize = 40;
/// 角色包（ZIP）与单张图层的读取上限，挡住压缩炸弹与超长 IPC。
const MAX_PACKAGE_BYTES: usize = 64 * 1024 * 1024;
const MAX_LAYER_BYTES: u64 = 32 * 1024 * 1024;

/// (前端槽位, manifest 图层名, 落盘文件名) —— 顺序即设计稿规定的六个文件。
const SLOTS: [(&str, &str, &str); 6] = [
    ("default", "image", "default.png"),
    ("body-open", "head1", "default-without-body.png"),
    ("body-closed", "head2", "close-eyes-without-body.png"),
    ("rise", "body1", "rise.png"),
    ("left-hand", "body2", "left-hand.png"),
    ("right-hand", "body3", "right-hand.png"),
];

#[derive(Deserialize)]
pub struct DraftInput {
    slot: String,
    data: String,
}

#[derive(Serialize)]
pub struct UserSkin {
    manifest: serde_json::Value,
    /// 图层名 → 解码后的 PNG base64；前端转 Blob URL 交给渲染层。
    images: HashMap<String, String>,
}

#[derive(Serialize)]
pub struct PackageInspection {
    /// 已找到的图层文件名。
    pub present: Vec<&'static str>,
    /// 缺少的图层文件名。
    pub missing: Vec<&'static str>,
}

fn entry_base_name(name: &str) -> Option<&str> {
    name.rsplit(|c| c == '/' || c == '\\')
        .next()
        .filter(|name| !name.is_empty())
}

/// 按固定文件名从 ZIP 里取出六个槽位的原始 PNG 字节。
/// 允许整包套一层目录（Finder 压缩文件夹的产物），其它文件一律忽略。
fn read_package(package_b64: &str) -> Result<HashMap<&'static str, Vec<u8>>, String> {
    let bytes = BASE64
        .decode(package_b64)
        .map_err(|_| "not_zip".to_string())?;
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("too_large_package".into());
    }
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "not_zip".to_string())?;
    let mut found: HashMap<&'static str, Vec<u8>> = HashMap::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| "not_zip".to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(base) = entry_base_name(entry.name()).map(str::to_string) else {
            continue;
        };
        let Some(&(slot, _, _)) = SLOTS.iter().find(|(_, _, file)| *file == base.as_str()) else {
            continue;
        };
        if found.contains_key(slot) {
            return Err(format!("duplicate_draft:{slot}"));
        }
        if entry.size() > MAX_LAYER_BYTES {
            return Err(format!("too_large:{slot}"));
        }
        let mut data = Vec::new();
        entry
            .take(MAX_LAYER_BYTES + 1)
            .read_to_end(&mut data)
            .map_err(|_| format!("not_png:{slot}"))?;
        if data.len() as u64 > MAX_LAYER_BYTES {
            return Err(format!("too_large:{slot}"));
        }
        found.insert(slot, data);
    }
    Ok(found)
}

/// 解包后转回旧的六图输入，后续校验/裁剪/落盘完全复用原管线。
fn drafts_from_package(package_b64: &str) -> Result<Vec<DraftInput>, String> {
    let mut found = read_package(package_b64)?;
    let mut drafts = Vec::with_capacity(SLOTS.len());
    for (slot, _, _) in SLOTS {
        let Some(data) = found.remove(slot) else {
            return Err(format!("missing_draft:{slot}"));
        };
        drafts.push(DraftInput {
            slot: slot.to_string(),
            data: BASE64.encode(data),
        });
    }
    Ok(drafts)
}

/// 选包后的即时检查：只关心六张图层是否齐全，尺寸等契约留到创建时校验。
#[tauri::command]
pub fn inspect_user_skin_package(package: String) -> Result<PackageInspection, String> {
    let found = read_package(&package)?;
    let mut present = Vec::new();
    let mut missing = Vec::new();
    for (slot, _, file) in SLOTS {
        if found.contains_key(slot) {
            present.push(file);
        } else {
            missing.push(file);
        }
    }
    Ok(PackageInspection { present, missing })
}

#[derive(Serialize)]
pub struct DroppedPackage {
    pub name: String,
    pub size: u64,
    pub package: String,
}

fn read_dropped_package_file(path: &Path) -> Result<DroppedPackage, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "not_zip".to_string())?;
    let is_zip = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
    if !is_zip {
        return Err("not_zip".into());
    }
    let metadata = fs::metadata(path).map_err(|_| "not_zip".to_string())?;
    if !metadata.is_file() {
        return Err("not_zip".into());
    }
    if metadata.len() > MAX_PACKAGE_BYTES as u64 {
        return Err("too_large_package".into());
    }
    let file = fs::File::open(path).map_err(|_| "read_failed".to_string())?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_PACKAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "read_failed".to_string())?;
    if bytes.len() > MAX_PACKAGE_BYTES {
        return Err("too_large_package".into());
    }
    Ok(DroppedPackage {
        name,
        size: bytes.len() as u64,
        package: BASE64.encode(bytes),
    })
}

/// 桌面拖入给的是文件路径而不是浏览器 File；读成 base64 后复用选包校验与创建流程。
#[tauri::command]
pub async fn read_dropped_package(path: String) -> Result<DroppedPackage, String> {
    tauri::async_runtime::spawn_blocking(move || read_dropped_package_file(Path::new(&path)))
        .await
        .map_err(|_| "read_failed".to_string())?
}

struct LayerImage {
    w: u32,
    h: u32,
    px: Vec<[u8; 4]>,
}

struct PlannedSkin {
    id: String,
    manifest: serde_json::Value,
    /// (图层名, 文件名, 裁剪后的 PNG 字节)
    layers: Vec<(&'static str, &'static str, Vec<u8>)>,
}

fn decode(data_b64: &str, slot: &str) -> Result<LayerImage, String> {
    let bytes = BASE64
        .decode(data_b64)
        .map_err(|_| format!("not_png:{slot}"))?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // ALPHA 让调色板/灰度/RGB 输入统一下沉为 8 bit + 带 alpha 的两种输出。
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().map_err(|_| format!("not_png:{slot}"))?;
    if reader.info().interlaced {
        return Err(format!("interlaced:{slot}"));
    }
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("too_large:{slot}"))?;
    let mut buffer = vec![0u8; buffer_size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|_| format!("not_png:{slot}"))?;
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(format!("too_large:{slot}"));
    }
    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::GrayscaleAlpha => 2,
        _ => return Err(format!("not_png:{slot}")),
    };
    let mut px = vec![[0u8; 4]; (w * h) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let src = y * info.line_size + x * bpp;
            px[y * w as usize + x] = if bpp == 4 {
                [buffer[src], buffer[src + 1], buffer[src + 2], buffer[src + 3]]
            } else {
                [buffer[src], buffer[src], buffer[src], buffer[src + 1]]
            };
        }
    }
    Ok(LayerImage { w, h, px })
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(std::io::Cursor::new(&mut out), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("io:{e}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| format!("io:{e}"))?;
    }
    Ok(out)
}

fn crop(image: &LayerImage, x0: u32, y0: u32, width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            out.extend_from_slice(&image.px[(y * image.w + x) as usize]);
        }
    }
    out
}

fn unique_id(name: &str, existing: &HashSet<String>) -> String {
    let mut base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while base.contains("--") {
        base = base.replace("--", "-");
    }
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "user".to_string() } else { base };
    if !existing.contains(&base) {
        return base;
    }
    for suffix in 2.. {
        let candidate = format!("{base}-{suffix}");
        if !existing.contains(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

/// 纯计算：校验六张稿 → 裁剪框与显示参数 → 输出待落盘的图层和 manifest。
fn plan(
    name: &str,
    drafts: Vec<DraftInput>,
    existing_ids: &HashSet<String>,
) -> Result<PlannedSkin, String> {
    let name = name.trim();
    let name_chars = name.chars().count();
    if name_chars == 0 || name_chars > NAME_MAX_CHARS {
        return Err("invalid_name".into());
    }

    let mut by_slot: HashMap<String, LayerImage> = HashMap::new();
    for draft in drafts {
        if !SLOTS.iter().any(|(slot, _, _)| *slot == draft.slot) {
            return Err(format!("unknown_slot:{}", draft.slot));
        }
        if by_slot.contains_key(&draft.slot) {
            return Err(format!("duplicate_slot:{}", draft.slot));
        }
        let image = decode(&draft.data, &draft.slot)?;
        by_slot.insert(draft.slot, image);
    }

    let mut layers: Vec<(&'static str, &'static str, &'static str, LayerImage)> = Vec::new();
    for (slot, layer, file) in SLOTS {
        let Some(image) = by_slot.remove(slot) else {
            return Err(format!("missing_draft:{slot}"));
        };
        layers.push((slot, layer, file, image));
    }

    let (w, h) = (layers[0].3.w, layers[0].3.h);
    for (slot, _, _, image) in &layers {
        if image.w != w || image.h != h {
            return Err(format!(
                "canvas_mismatch:{slot}:{}x{}:{}x{}",
                image.w, image.h, w, h
            ));
        }
    }

    for (slot, _, _, image) in &layers {
        if image.px.iter().all(|p| p[3] == 0) {
            return Err(format!("empty_layer:{slot}"));
        }
    }

    let open = &layers.iter().find(|(slot, ..)| *slot == "body-open").unwrap().3;
    let closed = &layers.iter().find(|(slot, ..)| *slot == "body-closed").unwrap().3;
    if open.px == closed.px {
        return Err("same_eyes".into());
    }

    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for (_, _, _, image) in &layers {
        for y in 0..h {
            for x in 0..w {
                if image.px[(y * w + x) as usize][3] == 0 {
                    continue;
                }
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);

    let body1 = &layers.iter().find(|(slot, ..)| *slot == "rise").unwrap().3;
    let mut body1_bottom = 0;
    for y in 0..h {
        if (0..w).any(|x| body1.px[(y * w + x) as usize][3] != 0) {
            body1_bottom = y;
        }
    }
    // 站线在并集框底边之上 gap 行；drop 把站线压到板顶，再让出画板压进舞台的 2px。
    let gap_rows = y1 - body1_bottom;
    let drop_rows = (gap_rows as f64 - BOARD_OVERLAP_PX * cw as f64 / DISPLAY_WIDTH as f64).round();
    let drop_rows = drop_rows.max(0.0) as u32;

    let id = unique_id(name, existing_ids);

    let mut encoded = Vec::with_capacity(layers.len());
    for (_, layer, file, image) in &layers {
        let body = crop(image, x0, y0, cw, ch);
        encoded.push((*layer, *file, encode_png(cw, ch, &body)?));
    }

    let manifest = serde_json::json!({
        "format": 1,
        "id": id,
        "name": { "zh": name, "en": name },
        "canvas": { "width": cw, "height": ch },
        "display": { "width": DISPLAY_WIDTH, "drop": drop_rows },
        "layers": {
            "image": "default.png",
            "head1": "default-without-body.png",
            "head2": "close-eyes-without-body.png",
            "body1": "rise.png",
            "body2": "left-hand.png",
            "body3": "right-hand.png"
        }
    });

    Ok(PlannedSkin {
        id,
        manifest,
        layers: encoded,
    })
}

fn skins_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|dir| dir.join("skins"))
        .map_err(|error| format!("io:{error}"))
}

fn existing_ids(root: &Path) -> HashSet<String> {
    fs::read_dir(root)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn create_in(root: &Path, name: &str, drafts: Vec<DraftInput>) -> Result<UserSkin, String> {
    let planned = plan(name, drafts, &existing_ids(root))?;
    let dir = root.join(&planned.id);
    fs::create_dir_all(&dir).map_err(|error| format!("io:{error}"))?;
    for (_, file, png) in &planned.layers {
        if let Err(error) = fs::write(dir.join(file), png) {
            let _ = fs::remove_dir_all(&dir);
            return Err(format!("io:{error}"));
        }
    }
    let manifest_text = serde_json::to_string_pretty(&planned.manifest)
        .map_err(|error| format!("io:{error}"))?;
    if let Err(error) = fs::write(dir.join("manifest.json"), manifest_text) {
        let _ = fs::remove_dir_all(&dir);
        return Err(format!("io:{error}"));
    }
    Ok(UserSkin {
        manifest: planned.manifest,
        images: planned
            .layers
            .iter()
            .map(|(layer, _, png)| ((*layer).to_string(), BASE64.encode(png)))
            .collect(),
    })
}

fn load_skin_dir(dir: &Path) -> Option<UserSkin> {
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    let layers = manifest.get("layers").and_then(|value| value.as_object())?;
    let mut images = HashMap::new();
    for (layer, file) in layers {
        let Some(file) = file.as_str() else { continue };
        if file.contains('/') || file.contains('\\') {
            continue;
        }
        let Ok(bytes) = fs::read(dir.join(file)) else {
            continue;
        };
        images.insert(layer.clone(), BASE64.encode(bytes));
    }
    if images.is_empty() {
        return None;
    }
    Some(UserSkin { manifest, images })
}

fn list_in(root: &Path) -> Vec<UserSkin> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut skins: Vec<UserSkin> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|dir| dir.is_dir())
        .filter_map(|dir| load_skin_dir(&dir))
        .collect();
    skins.sort_by(|a, b| {
        let id = |skin: &UserSkin| {
            skin.manifest
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string()
        };
        id(a).cmp(&id(b))
    });
    skins
}

fn valid_skin_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && id.chars().all(|c| c != '/' && c != '\\' && c != '\0')
        && Path::new(id).file_name().and_then(|name| name.to_str()) == Some(id)
}

fn rename_in(root: &Path, id: &str, name: &str) -> Result<UserSkin, String> {
    if !valid_skin_id(id) {
        return Err("not_found".into());
    }
    let name = name.trim();
    let name_chars = name.chars().count();
    if name_chars == 0 || name_chars > NAME_MAX_CHARS {
        return Err("invalid_name".into());
    }
    let dir = root.join(id);
    if !dir.is_dir() {
        return Err("not_found".into());
    }
    let manifest_path = dir.join("manifest.json");
    let text = fs::read_to_string(&manifest_path).map_err(|_| "not_found".to_string())?;
    let mut manifest: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "not_found".to_string())?;
    let object = manifest
        .as_object_mut()
        .ok_or_else(|| "not_found".to_string())?;
    object.insert(
        "name".into(),
        serde_json::json!({ "zh": name, "en": name }),
    );
    let updated =
        serde_json::to_string_pretty(&manifest).map_err(|error| format!("io:{error}"))?;
    fs::write(&manifest_path, updated).map_err(|error| format!("io:{error}"))?;
    load_skin_dir(&dir).ok_or_else(|| "not_found".into())
}

fn delete_in(root: &Path, id: &str) -> Result<(), String> {
    if !valid_skin_id(id) {
        return Err("not_found".into());
    }
    let dir = root.join(id);
    match fs::symlink_metadata(&dir) {
        Ok(meta) if meta.is_dir() => {}
        _ => return Err("not_found".into()),
    }
    fs::remove_dir_all(&dir).map_err(|_| "delete_failed".to_string())
}

#[tauri::command]
pub fn create_user_skin(
    app: AppHandle,
    name: String,
    package: String,
) -> Result<UserSkin, String> {
    create_in(&skins_root(&app)?, &name, drafts_from_package(&package)?)
}

#[tauri::command]
pub fn list_user_skins(app: AppHandle) -> Vec<UserSkin> {
    skins_root(&app)
        .map(|root| list_in(&root))
        .unwrap_or_default()
}

#[tauri::command]
pub fn rename_user_skin(app: AppHandle, id: String, name: String) -> Result<UserSkin, String> {
    rename_in(&skins_root(&app)?, &id, &name)
}

pub fn delete_user_skin_dir(app: &AppHandle, id: &str) -> Result<(), String> {
    delete_in(&skins_root(app)?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    const SIDE: u32 = 16;

    fn solid(w: u32, h: u32, rect: (u32, u32, u32, u32), color: [u8; 4]) -> LayerImage {
        let mut px = vec![[0u8; 4]; (w * h) as usize];
        for y in rect.1..=rect.3 {
            for x in rect.0..=rect.2 {
                px[(y * w + x) as usize] = color;
            }
        }
        LayerImage { w, h, px }
    }

    fn draft(slot: &str, image: &LayerImage) -> DraftInput {
        let png = encode_png(image.w, image.h, &image.px.concat()).unwrap();
        DraftInput {
            slot: slot.to_string(),
            data: BASE64.encode(png),
        }
    }

    fn fixture_drafts() -> Vec<DraftInput> {
        let head = solid(SIDE, SIDE, (2, 0, 9, 9), [40, 60, 80, 255]);
        let mut closed = head.px.clone();
        closed[(3 * SIDE + 4) as usize] = [200, 10, 10, 255];
        let closed = LayerImage { w: SIDE, h: SIDE, px: closed };
        let mut rise = solid(SIDE, SIDE, (3, 10, 6, 11), [90, 90, 90, 255]);
        let mut left = solid(SIDE, SIDE, (3, 10, 6, 13), [90, 90, 90, 255]);
        left.px[(13 * SIDE + 3) as usize] = [250, 200, 40, 255];
        let mut right = solid(SIDE, SIDE, (6, 9, 8, 12), [90, 90, 90, 255]);
        right.px[(9 * SIDE + 8) as usize] = [250, 200, 40, 255];
        // default 只是占位：管线不校验它和「主体 + 手臂」的合成关系。
        let default = LayerImage {
            w: SIDE,
            h: SIDE,
            px: head.px.clone(),
        };
        rise.px[(10 * SIDE + 3) as usize] = [90, 90, 90, 255];
        vec![
            draft("default", &default),
            draft("body-open", &head),
            draft("body-closed", &closed),
            draft("rise", &rise),
            draft("left-hand", &left),
            draft("right-hand", &right),
        ]
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tappo-user-skin-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fixture_package_entries() -> Vec<(String, Vec<u8>)> {
        fixture_drafts()
            .into_iter()
            .map(|draft| {
                let (_, _, file) = SLOTS
                    .iter()
                    .find(|(slot, ..)| *slot == draft.slot.as_str())
                    .unwrap();
                ((*file).to_string(), BASE64.decode(&draft.data).unwrap())
            })
            .collect()
    }

    fn package_from(entries: &[(String, Vec<u8>)]) -> String {
        let mut buffer = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, data) in entries {
                writer.start_file(name.as_str(), options).unwrap();
                writer.write_all(data).unwrap();
            }
            writer.finish().unwrap();
        }
        BASE64.encode(buffer)
    }

    #[test]
    fn creates_from_a_packaged_zip() {
        let root = temp_root("zip");
        let package = package_from(&fixture_package_entries());
        let inspection = inspect_user_skin_package(package.clone()).unwrap();
        assert_eq!(inspection.present.len(), 6);
        assert!(inspection.missing.is_empty());

        let skin = create_in(&root, "Test Hero", drafts_from_package(&package).unwrap()).unwrap();
        assert_eq!(skin.manifest["canvas"]["width"], 8);
        assert_eq!(skin.manifest["display"]["drop"], 2);
        assert_eq!(list_in(&root)[0].images.len(), 6);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_dropped_zip_paths_only() {
        let root = temp_root("dropped");
        let package = package_from(&fixture_package_entries());
        let raw = BASE64.decode(&package).unwrap();
        let zip_path = root.join("My Hero.ZIP");
        fs::write(&zip_path, &raw).unwrap();

        let dropped = read_dropped_package_file(&zip_path).unwrap();
        assert_eq!(dropped.name, "My Hero.ZIP");
        assert_eq!(dropped.size, raw.len() as u64);
        assert_eq!(dropped.package, package);

        let text_path = root.join("notes.txt");
        fs::write(&text_path, b"not a zip").unwrap();
        assert!(read_dropped_package_file(&text_path).is_err_and(|e| e == "not_zip"));

        let dir_path = root.join("folder.zip");
        fs::create_dir_all(&dir_path).unwrap();
        assert!(read_dropped_package_file(&dir_path).is_err_and(|e| e == "not_zip"));

        let missing = root.join("missing.zip");
        assert!(read_dropped_package_file(&missing).is_err_and(|e| e == "not_zip"));

        let large = root.join("large.zip");
        let file = fs::File::create(&large).unwrap();
        file.set_len(MAX_PACKAGE_BYTES as u64 + 1).unwrap();
        assert!(
            read_dropped_package_file(&large).is_err_and(|e| e == "too_large_package")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn packages_may_sit_in_a_folder_with_extra_files() {
        let mut entries = fixture_package_entries();
        for (name, _) in &mut entries {
            *name = format!("初雪/{name}");
        }
        entries.push(("初雪/readme.txt".into(), b"six layers".to_vec()));
        let package = package_from(&entries);

        let root = temp_root("zip-folder");
        let skin = create_in(&root, "初雪", drafts_from_package(&package).unwrap()).unwrap();
        assert_eq!(skin.manifest["id"], "user");
        assert_eq!(list_in(&root).len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_bad_or_incomplete_packages() {
        assert!(drafts_from_package("!!!").is_err_and(|e| e == "not_zip"));
        let plain = BASE64.encode(b"plain text");
        assert!(drafts_from_package(&plain).is_err_and(|e| e == "not_zip"));

        let entries = fixture_package_entries();
        let mut missing = entries.clone();
        missing.retain(|(name, _)| !name.ends_with("right-hand.png"));
        let missing_package = package_from(&missing);
        assert!(
            drafts_from_package(&missing_package)
                .is_err_and(|e| e == "missing_draft:right-hand")
        );
        let inspection = inspect_user_skin_package(missing_package).unwrap();
        assert_eq!(inspection.missing, vec!["right-hand.png"]);

        let mut duplicate = entries.clone();
        duplicate.push(("backup/default.png".into(), entries[0].1.clone()));
        assert!(
            drafts_from_package(&package_from(&duplicate))
                .is_err_and(|e| e == "duplicate_draft:default")
        );
    }

    #[test]
    fn plans_crop_drop_and_manifest() {
        let root = temp_root("plan");
        let skin = create_in(&root, "Test Hero", fixture_drafts()).unwrap();
        assert_eq!(skin.manifest["id"], "test-hero");
        // 并集：x 2..9、y 0..13 → 8×14；站线（rise 底边）在 y 11，gap = 2 行。
        assert_eq!(skin.manifest["canvas"]["width"], 8);
        assert_eq!(skin.manifest["canvas"]["height"], 14);
        assert_eq!(skin.manifest["display"]["width"], 300);
        assert_eq!(skin.manifest["display"]["drop"], 2);
        assert_eq!(skin.manifest["format"], 1);
        assert_eq!(skin.manifest["name"]["zh"], "Test Hero");

        let listed = list_in(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].manifest["id"], "test-hero");
        assert_eq!(listed[0].images.len(), 6);
        for layer in ["image", "head1", "head2", "body1", "body2", "body3"] {
            let bytes = BASE64.decode(listed[0].images.get(layer).unwrap()).unwrap();
            let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
            let reader = decoder.read_info().unwrap();
            assert_eq!(reader.info().width, 8);
            assert_eq!(reader.info().height, 14);
        }

        let again = create_in(&root, "Test Hero", fixture_drafts()).unwrap();
        assert_eq!(again.manifest["id"], "test-hero-2");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_broken_drafts() {
        let root = temp_root("reject");

        let mut drafts = fixture_drafts();
        drafts[3].data = BASE64.encode(b"not a png");
        assert!(
            create_in(&root, "x", drafts).is_err_and(|e| e.starts_with("not_png:rise"))
        );

        let mut drafts = fixture_drafts();
        let bigger = solid(20, 20, (0, 0, 19, 19), [1, 2, 3, 255]);
        drafts[0] = draft("default", &bigger);
        assert!(
            create_in(&root, "x", drafts).is_err_and(|e| e.starts_with("canvas_mismatch:"))
        );

        let mut drafts = fixture_drafts();
        drafts[2].data = drafts[1].data.clone();
        assert!(create_in(&root, "x", drafts).is_err_and(|e| e == "same_eyes"));

        let mut drafts = fixture_drafts();
        drafts[3] = draft("rise", &solid(SIDE, SIDE, (0, 0, 0, 0), [0; 4]));
        assert!(
            create_in(&root, "x", drafts).is_err_and(|e| e == "empty_layer:rise")
        );

        let mut drafts = fixture_drafts();
        drafts.pop();
        assert!(
            create_in(&root, "x", drafts).is_err_and(|e| e == "missing_draft:right-hand")
        );

        assert!(
            create_in(&root, "  ", fixture_drafts()).is_err_and(|e| e == "invalid_name")
        );

        // 失败路径都不该留下半个包。
        assert!(list_in(&root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn chinese_names_fall_back_to_a_stable_id() {
        let root = temp_root("cjk");
        let skin = create_in(&root, "初雪", fixture_drafts()).unwrap();
        assert_eq!(skin.manifest["id"], "user");
        assert_eq!(skin.manifest["name"]["zh"], "初雪");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn renames_and_deletes_managed_skins() {
        let root = temp_root("manage");
        let created = create_in(&root, "Original", fixture_drafts()).unwrap();
        let id = created.manifest["id"].as_str().unwrap().to_string();

        let renamed = rename_in(&root, &id, "  新名字  ").unwrap();
        assert_eq!(renamed.manifest["id"], id);
        assert_eq!(renamed.manifest["name"]["zh"], "新名字");
        assert_eq!(renamed.manifest["name"]["en"], "新名字");
        assert_eq!(renamed.images.len(), 6);
        assert_eq!(list_in(&root)[0].manifest["name"]["zh"], "新名字");

        assert!(rename_in(&root, &id, "").is_err_and(|e| e == "invalid_name"));
        assert!(
            rename_in(&root, &id, &"长".repeat(NAME_MAX_CHARS + 1))
                .is_err_and(|e| e == "invalid_name")
        );
        assert!(rename_in(&root, "../outside", "X").is_err_and(|e| e == "not_found"));
        assert!(rename_in(&root, "missing", "X").is_err_and(|e| e == "not_found"));
        assert_eq!(list_in(&root)[0].manifest["name"]["zh"], "新名字");

        delete_in(&root, &id).unwrap();
        assert!(list_in(&root).is_empty());
        assert!(!root.join(&id).exists());
        assert!(delete_in(&root, &id).is_err_and(|e| e == "not_found"));
        assert!(delete_in(&root, "../outside").is_err_and(|e| e == "not_found"));
        let _ = fs::remove_dir_all(&root);
    }

    /// 手工验证用：TAPPO_DRAFT_DIR 指向六张真实设计稿目录。
    #[test]
    #[ignore = "manual: set TAPPO_DRAFT_DIR to a folder with the six draft PNGs"]
    fn plans_a_real_draft_folder() {
        let dir = std::env::var("TAPPO_DRAFT_DIR").expect("TAPPO_DRAFT_DIR");
        let drafts: Vec<DraftInput> = SLOTS
            .iter()
            .map(|(slot, _, file)| DraftInput {
                slot: slot.to_string(),
                data: BASE64.encode(fs::read(Path::new(&dir).join(file)).unwrap()),
            })
            .collect();
        let skin = plan("初雪", drafts, &HashSet::new()).unwrap();
        println!("{}", serde_json::to_string_pretty(&skin.manifest).unwrap());
        for (layer, _, png) in &skin.layers {
            println!("{layer}: {} bytes", png.len());
        }
        // 视觉验证用：把裁剪结果落成一个临时皮肤包目录。
        if let Ok(out) = std::env::var("TAPPO_DRAFT_OUT") {
            let dir = Path::new(&out);
            fs::create_dir_all(dir).unwrap();
            for (_, file, png) in &skin.layers {
                fs::write(dir.join(file), png).unwrap();
            }
            fs::write(
                dir.join("manifest.json"),
                serde_json::to_string_pretty(&skin.manifest).unwrap(),
            )
            .unwrap();
            println!("written to {}", dir.display());
        }
    }
}
