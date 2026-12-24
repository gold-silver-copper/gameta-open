//! A post pass's parts, one way in every game: a pass over the whole
//! picture that reads what the scene drew (and a uniform of its own) and
//! writes the frame. The shader is the game's, joined to the prelude
//! ([`crate::wgsl`]), its vertex stage `vs` returning `fullscreen(i)`.
//! Also what any such pass begins with: [`pass`] into one picture, and
//! [`bind`] for its bind group.

/// What a shader reads, for its bind group layout: a uniform buffer visible
/// to `visibility`.
pub fn uniform_in(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    entry_in(
        binding,
        visibility,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

/// What a post shader reads, for its bind group layout: a uniform buffer.
pub fn uniform(binding: u32) -> wgpu::BindGroupLayoutEntry {
    uniform_in(binding, wgpu::ShaderStages::FRAGMENT)
}

/// A picture the scene drew (a float 2D texture), sampled with filtering
/// or read texel by texel.
pub fn picture(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

/// A 2D depth texture compared by a fragment shader. (One read texel by
/// texel is a [`picture`] without filtering: WebGL2 loads no depth texture.)
pub fn depth(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

/// A filtering sampler.
pub fn sampler(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    )
}

/// One thing a shader stage reads.
fn entry_in(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

/// One thing the fragment stage reads.
fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    entry_in(binding, wgpu::ShaderStages::FRAGMENT, ty)
}

/// A bind group of `resources`, bound 0, 1, 2, ... in that order (the
/// order of the layout's entries).
pub fn bind(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

/// A linear filtering sampler clamped to the texture's edge.
pub fn sampler_linear(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    let clamp = wgpu::AddressMode::ClampToEdge;
    let linear = wgpu::FilterMode::Linear;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: clamp,
        address_mode_v: clamp,
        mag_filter: linear,
        min_filter: linear,
        ..Default::default()
    })
}

/// A uniform buffer of `size` bytes, updated from the CPU (`COPY_DST`).
pub fn uniform_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

/// A pass's colour attachment into `view`: cleared to `clear`, or drawn
/// over what `view` already holds, and kept.
pub fn color(
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    let load = match clear {
        Some(color) => wgpu::LoadOp::Clear(color),
        None => wgpu::LoadOp::Load,
    };
    let store = wgpu::StoreOp::Store;
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load, store },
    }
}

/// Begins a pass that draws into `view` and nothing else (no depth): over
/// `clear`, or over what the picture holds.
pub fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(color(view, clear))],
        ..Default::default()
    })
}

/// A pass over the whole picture: `module`'s `vs` (three vertices, no
/// buffers) and its fragment entry `fs`, into `target`, reading `layout`.
pub fn pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    fs: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(target)],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// A storage buffer visible to `visibility`, read-only or read-write.
pub fn storage_in(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    entry_in(
        binding,
        visibility,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

/// A 2D float texture visible to `visibility`, sampled or read texel by texel.
pub fn texture_in(
    binding: u32,
    visibility: wgpu::ShaderStages,
    filterable: bool,
) -> wgpu::BindGroupLayoutEntry {
    entry_in(
        binding,
        visibility,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    )
}

/// A filtering sampler visible to `visibility`.
pub fn sampler_in(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    entry_in(
        binding,
        visibility,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    )
}

/// A bind group layout made of `entries`.
pub fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

/// A nearest-neighbour sampler clamped to the texture's edge.
pub fn sampler_nearest(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    let clamp = wgpu::AddressMode::ClampToEdge;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: clamp,
        address_mode_v: clamp,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    })
}

/// A bind group of `(binding, resource)` pairs (for non-contiguous bindings).
pub fn bind_at(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    entries: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let list: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &list,
    })
}

/// A buffer of `size` bytes with `usage`, unmapped at creation.
pub fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

/// A buffer initialised with `contents` and `usage`.
pub fn buffer_init(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    use wgpu::util::DeviceExt;
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage,
    })
}

/// A uniform buffer initialised with `contents`, updatable from the CPU (`COPY_DST`).
pub fn uniform_init(device: &wgpu::Device, label: &str, contents: &[u8]) -> wgpu::Buffer {
    buffer_init(
        device,
        label,
        contents,
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    )
}

/// A storage buffer of `size` bytes (`STORAGE | extra`), unmapped at creation.
pub fn storage_buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    extra: wgpu::BufferUsages,
) -> wgpu::Buffer {
    buffer(device, label, size, wgpu::BufferUsages::STORAGE | extra)
}

/// A storage buffer initialised with `contents` (`STORAGE | extra`).
pub fn storage_init(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    extra: wgpu::BufferUsages,
) -> wgpu::Buffer {
    buffer_init(device, label, contents, wgpu::BufferUsages::STORAGE | extra)
}

/// A linear filtering sampler wrapping on both axes.
pub fn sampler_repeat(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    let repeat = wgpu::AddressMode::Repeat;
    let linear = wgpu::FilterMode::Linear;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: repeat,
        address_mode_v: repeat,
        mag_filter: linear,
        min_filter: linear,
        ..Default::default()
    })
}

/// A nearest-neighbour sampler wrapping on both axes.
pub fn sampler_repeat_nearest(device: &wgpu::Device, label: &str) -> wgpu::Sampler {
    let repeat = wgpu::AddressMode::Repeat;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: repeat,
        address_mode_v: repeat,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    })
}

/// A linear comparison sampler clamped to the texture's edge (for shadow maps).
pub fn sampler_compare(
    device: &wgpu::Device,
    label: &str,
    compare: wgpu::CompareFunction,
) -> wgpu::Sampler {
    let clamp = wgpu::AddressMode::ClampToEdge;
    let linear = wgpu::FilterMode::Linear;
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: clamp,
        address_mode_v: clamp,
        mag_filter: linear,
        min_filter: linear,
        compare: Some(compare),
        ..Default::default()
    })
}

/// A compute pipeline reading `layouts` with entry point `entry`.
pub fn compute_pipeline(
    device: &wgpu::Device,
    label: &str,
    layouts: &[&wgpu::BindGroupLayout],
    module: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    let bgls: Vec<Option<&wgpu::BindGroupLayout>> = layouts.iter().copied().map(Some).collect();
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &bgls,
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}
