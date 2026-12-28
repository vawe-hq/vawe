//! The GPU textures kept between frames, and the limit on the memory of those that no frame draws any more.

use std::collections::HashMap;

use wgpu::{Device, Queue, Texture, TextureUsages, TextureView};

#[derive(Clone, Copy)]
pub struct Held {
    /// The last frame that drew it.
    pub used: u64,
    pub bytes: u64,
}

/// The keys to drop, oldest first, so that at most `budget` bytes stay. What frame `now` drew always stays.
pub fn stale<K: Copy + Ord>(held: impl Iterator<Item = (K, Held)>, now: u64, budget: u64) -> Vec<K> {
    let mut held: Vec<(K, Held)> = held.collect();
    let mut total: u64 = held.iter().map(|(_, h)| h.bytes).sum();
    held.retain(|(_, h)| h.used != now);
    held.sort_by_key(|(k, h)| (h.used, *k));
    let mut out = Vec::new();
    for (k, h) in held {
        if total <= budget {
            break;
        }
        total -= h.bytes;
        out.push(k);
    }
    out
}

pub fn rgba_bytes(w: u32, h: u32) -> u64 {
    u64::from(w) * u64::from(h) * 4
}

/// Decoded pictures on the GPU, premultiplied, one texture per picture however many layers draw it.
#[derive(Default)]
pub struct Pictures {
    held: HashMap<u64, (TextureView, Held)>,
}

const PICTURE_BUDGET: u64 = 128 << 20;

impl Pictures {
    pub fn view(&mut self, (device, queue): (&Device, &Queue), image: &ve_image::RasterImage, now: u64) -> TextureView {
        let (view, held) = self.held.entry(image.id).or_insert_with(|| {
            let texture = super::gpu::storage_texture(device, image.width, image.height, TextureUsages::COPY_DST);
            write(queue, &texture, (image.width, image.height), &premultiplied(&image.rgba));
            (texture.create_view(&Default::default()), Held { used: now, bytes: rgba_bytes(image.width, image.height) })
        });
        held.used = now;
        view.clone()
    }

    /// Drops the oldest pictures over the budget and returns their ids.
    pub fn trim(&mut self, now: u64) -> Vec<u64> {
        let dropped = stale(self.held.iter().map(|(&k, (_, h))| (k, *h)), now, PICTURE_BUDGET);
        for id in &dropped {
            self.held.remove(id);
        }
        dropped
    }
}

/// Writes `w` x `h` tight RGBA pixels at the origin of the texture.
pub fn write(queue: &Queue, texture: &Texture, (w, h): (u32, u32), rgba: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for [r, g, b, a] in out.as_chunks_mut::<4>().0 {
        if *a != 255 {
            for c in [r, g, b] {
                *c = ((u32::from(*c) * u32::from(*a) + 127) / 255) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(items: &[(u64, u64, u64)]) -> impl Iterator<Item = (u64, Held)> {
        items.iter().map(|&(k, used, bytes)| (k, Held { used, bytes }))
    }

    #[test]
    fn the_oldest_textures_go_first_until_the_rest_fit() {
        assert_eq!(stale(held(&[(1, 4, 50), (2, 2, 50), (3, 3, 50), (4, 9, 50)]), 9, 100), vec![2, 3]);
        assert_eq!(stale(held(&[(1, 4, 50), (2, 9, 50)]), 9, 100), Vec::<u64>::new());
    }

    #[test]
    fn what_this_frame_draws_stays_over_the_budget() {
        assert_eq!(stale(held(&[(1, 9, 500), (2, 9, 500), (3, 8, 1)]), 9, 100), vec![3]);
    }

    #[test]
    fn premultiplied_rounds_and_keeps_opaque_pixels() {
        assert_eq!(premultiplied(&[10, 200, 255, 255, 255, 100, 1, 128, 9, 9, 9, 0]), [10, 200, 255, 255, 128, 50, 1, 128, 0, 0, 0, 0]);
    }
}
