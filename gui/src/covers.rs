//! Cover art. The views ask for `item/tag` while they are on screen; a miss is
//! loaded in the background and the `Covers.revision` bump asks again. Shares
//! the file names of the WebView app's `jfimg` cache.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use tokio::sync::Semaphore;

use crate::backend::core;
use crate::ui::{on_ui, Ui};

/// Fetched size in pixels; the tiles are 150 logical pixels.
const SIZE: u32 = 300;
/// Decoded covers kept in memory (about 360 KB each).
const KEPT: usize = 300;

#[derive(Default)]
struct Cache {
    images: HashMap<String, Image>,
    order: VecDeque<String>,
    /// Loading, or failed: not asked for again.
    pending: HashSet<String>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

pub fn get(key: &str) -> Image {
    CACHE.with_borrow_mut(|cache| {
        if let Some(image) = cache.images.get(key) {
            return image.clone();
        }
        if cache.pending.insert(key.to_string()) {
            load(key.to_string());
        }
        Image::default()
    })
}

/// Another account may see other art under the same ids.
pub fn clear() {
    CACHE.with_borrow_mut(|cache| *cache = Cache::default());
}

fn decode(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let mut image = image::load_from_memory(bytes).ok()?;
    if image.width() > SIZE || image.height() > SIZE {
        image = image.thumbnail(SIZE, SIZE);
    }
    let rgba = image.into_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

fn read(path: &Path) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let bytes = std::fs::read(path).ok().filter(|b| !b.is_empty())?;
    decode(&bytes)
}

/// The pixels of one cover, from the cache file or else the server.
async fn pixels(key: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let (item, tag) = key.split_once('/')?;
    let path = sonarune_core::cache::cover_file_name(item, tag, SIZE)
        .map(|name| core().covers.dir().join(name));
    let cached = match path.clone() {
        Some(path) => sonarune_core::rt::spawn_blocking(move || read(&path))
            .await
            .ok()
            .flatten(),
        None => None,
    };
    if cached.is_some() {
        return cached;
    }
    // Not held across the fetch: see proto.rs in the WebView shell.
    let client = { core().state.session.read().await.clone() };
    match client?.fetch_image(item, tag, SIZE).await {
        Ok(bytes) => sonarune_core::rt::spawn_blocking(move || {
            let pixels = decode(&bytes);
            if let (Some(path), Some(_)) = (path, &pixels) {
                if sonarune_core::cache::write_file_atomic(&path, &bytes).is_ok() {
                    core().covers.schedule_eviction();
                }
            }
            pixels
        })
        .await
        .ok()
        .flatten(),
        Err(e) => {
            tracing::debug!("cover fetch failed for {item}: {e}");
            None
        }
    }
}

/// A cover's size and RGBA pixels, for what draws outside the window. The
/// answer comes on the UI thread.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn rgba(key: String, then: impl FnOnce(Option<(u32, u32, Vec<u8>)>) + Send + 'static) {
    sonarune_core::rt::spawn(async move {
        let loaded = pixels(&key)
            .await
            .map(|p| (p.width(), p.height(), p.as_bytes().to_vec()));
        on_ui(move |_| then(loaded));
    });
}

/// A small, heavily blurred copy: stretched behind a view, it is a wash of
/// the artwork's colours.
fn blur(pixels: &SharedPixelBuffer<Rgba8Pixel>) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let full =
        image::RgbaImage::from_raw(pixels.width(), pixels.height(), pixels.as_bytes().to_vec())?;
    let small = image::imageops::thumbnail(&full, 48, 48);
    let soft = image::imageops::blur(&small, 5.0);
    let wide = image::imageops::resize(&soft, 192, 192, image::imageops::FilterType::Triangle);
    Some(SharedPixelBuffer::clone_from_slice(
        wide.as_raw(),
        wide.width(),
        wide.height(),
    ))
}

pub fn backdrop(key: String, then: impl FnOnce(&Ui, Image) + Send + 'static) {
    sonarune_core::rt::spawn(async move {
        let Some(pixels) = pixels(&key).await else {
            return;
        };
        let blurred = sonarune_core::rt::spawn_blocking(move || blur(&pixels))
            .await
            .ok()
            .flatten();
        if let Some(blurred) = blurred {
            on_ui(move |ui| then(ui, Image::from_rgba8(blurred)));
        }
    });
}

/// The color of a cover, for the accent.
pub fn hue(key: String, then: impl FnOnce(Option<(f32, f32)>) + Send + 'static) {
    sonarune_core::rt::spawn(async move {
        let hue = match pixels(&key).await {
            Some(p) => crate::look::cover_hue(p.as_bytes(), p.width() as usize),
            None => None,
        };
        then(hue);
    });
}

fn load(key: String) {
    static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| Arc::new(Semaphore::new(6))).clone();
    sonarune_core::rt::spawn(async move {
        let _slot = slots.acquire_owned().await;
        let Some(pixels) = pixels(&key).await else {
            return;
        };
        on_ui(move |ui| {
            CACHE.with_borrow_mut(|cache| {
                cache.pending.remove(&key);
                cache.images.insert(key.clone(), Image::from_rgba8(pixels));
                cache.order.push_back(key);
                while cache.order.len() > KEPT {
                    if let Some(old) = cache.order.pop_front() {
                        cache.images.remove(&old);
                    }
                }
            });
            ui.covers_changed();
        });
    });
}
