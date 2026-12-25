//! Belgilar saqlanadigan tekstura: oddiy "javon" usulida joylash.

pub struct Atlas {
    pub texture: wgpu::Texture,
    size: u32,
    bytes_per_pixel: u32,
    packer: Packer,
}

impl Atlas {
    pub fn new(device: &wgpu::Device, size: u32, format: wgpu::TextureFormat) -> Atlas {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            texture_binding_view_dimension: None,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Atlas {
            texture,
            size,
            bytes_per_pixel: format.block_copy_size(None).unwrap_or(1),
            packer: Packer::new(size),
        }
    }

    pub fn clear(&mut self) {
        self.packer = Packer::new(self.size);
    }

    /// Joy qolmagan bo'lsa `None`.
    pub fn insert(&mut self, queue: &wgpu::Queue, w: u32, h: u32, px: &[u8]) -> Option<[u16; 2]> {
        let (x, y) = self.packer.place(w, h)?;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            px,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * self.bytes_per_pixel),
                rows_per_image: None,
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        Some([x as u16, y as u16])
    }
}

struct Packer {
    size: u32,
    x: u32,
    y: u32,
    row: u32,
}

impl Packer {
    fn new(size: u32) -> Packer {
        Packer { size, x: 0, y: 0, row: 0 }
    }

    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w > self.size || h > self.size {
            return None;
        }
        if self.x + w > self.size {
            self.y += self.row;
            self.x = 0;
            self.row = 0;
        }
        if self.y + h > self.size {
            return None;
        }
        let at = (self.x, self.y);
        self.x += w;
        self.row = self.row.max(h);
        Some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_without_overlap_until_full() {
        let mut p = Packer::new(10);
        assert_eq!(p.place(6, 4), Some((0, 0)));
        assert_eq!(p.place(4, 2), Some((6, 0)));
        assert_eq!(p.place(1, 6), Some((0, 4)));
        assert_eq!(p.place(10, 1), None);
        assert_eq!(p.place(11, 1), None);
    }
}
