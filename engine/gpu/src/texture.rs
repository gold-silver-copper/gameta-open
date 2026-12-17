//! Textures, made one way in every game: a target to draw into (and read
//! back in a later pass), or a texture holding bytes the game made.

use crate::{GpuError, error};
use wgpu::util::DeviceExt as _;

/// A 2D texture `size` pixels of `format`, `samples` per pixel, used as
/// `usage` says (`RENDER_ATTACHMENT` to draw into it, `TEXTURE_BINDING`
/// to read it in a shader), and its whole view. A size or sample count of 0 is made 1.
pub fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    samples: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    device
        .create_texture(&descriptor(label, size, 1, samples, format, usage))
        .create_view(&Default::default())
}

/// How every texture here is described: `size` pixels in `layers` layers,
/// `samples` per pixel, one mip. A size or sample count of 0 is made 1.
pub(crate) fn descriptor(
    label: &str,
    [width, height]: [u32; 2],
    layers: u32,
    samples: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: samples.max(1),
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    }
}

/// A 2D texture to read in a shader holding `bytes`: `size` pixels of
/// `format`, rows top first with no padding. An error naming the sizes
/// when the bytes are not exactly the texture's, or the format is not one
/// whose texels have a size, or the size is too big to count its bytes.
pub fn texture_with(
    gpu: &crate::Gpu,
    label: &str,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> Result<wgpu::TextureView, GpuError> {
    let texel = format
        .block_copy_size(None)
        .ok_or_else(|| GpuError(format!("{label}: {format:?} has no texel size")))?;
    let want = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|n| n.checked_mul(u64::from(texel)))
        .ok_or_else(|| {
            GpuError(format!(
                "{label}: a {width}x{height} {format:?} texture is too big"
            ))
        })?;
    if bytes.len() as u64 != want || width == 0 || height == 0 {
        return Err(GpuError(format!(
            "{label}: a {width}x{height} {format:?} texture is {want} bytes, not {}",
            bytes.len()
        )));
    }
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let texture = gpu.device.create_texture_with_data(
        &gpu.queue,
        &descriptor(label, [width, height], 1, 1, format, usage),
        wgpu::util::TextureDataOrder::LayerMajor,
        bytes,
    );
    gpu.check().map_err(|e| error(format!("{label}: {e}")))?;
    Ok(texture.create_view(&Default::default()))
}

/// A 2D texture a game fills with bytes of its own again and again (a
/// spectrogram's rows, a table a shader reads), and its whole view.
pub struct Texture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Texture {
    /// A texture of `size` pixels of `format` to read in a shader and to
    /// write to ([`Texture::write`]), holding zeros. A size of 0 is made 1.
    pub fn new(
        gpu: &crate::Gpu,
        label: &str,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> Texture {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let texture = (gpu.device).create_texture(&descriptor(label, size, 1, 1, format, usage));
        let view = texture.create_view(&Default::default());
        Texture { texture, view }
    }

    /// Its width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }

    /// Its whole picture is `bytes` from now on: rows top first, each
    /// `bytes_per_row` long (its width times its format's texel size:
    /// 4 a pixel for `R32Float` and `Rgba8Unorm`). Bytes that are not
    /// its size are a GPU error, reported at the next [`crate::Gpu::check`].
    pub fn write(&self, gpu: &crate::Gpu, bytes: &[u8], bytes_per_row: u32) {
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes_per_row),
            rows_per_image: None,
        };
        (gpu.queue).write_texture(
            self.texture.as_image_copy(),
            bytes,
            layout,
            self.texture.size(),
        );
    }
}
