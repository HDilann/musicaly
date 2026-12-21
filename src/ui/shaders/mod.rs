use bytemuck::{Pod, Zeroable};
use iced::mouse;
use iced::widget::shader::{self, wgpu};
use iced::Rectangle;

use crate::library::artwork::AmbientPalette;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct AmbientUniforms {
    pub resolution_time_intensity: [f32; 4],
    pub pointer_xy: [f32; 4],
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
    pub color_c: [f32; 4],
    pub color_deep: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct AmbientMeshProgram {
    pub time: f32,
    pub intensity: f32,
    pub pointer: [f32; 2],
    pub palette: AmbientPalette,
}

impl<Message> shader::Program<Message> for AmbientMeshProgram {
    type State = ();
    type Primitive = AmbientMeshPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        AmbientMeshPrimitive {
            time: self.time,
            intensity: self.intensity,
            pointer: self.pointer,
            palette: self.palette,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AmbientMeshPrimitive {
    time: f32,
    intensity: f32,
    pointer: [f32; 2],
    palette: AmbientPalette,
}

struct AmbientPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    format: wgpu::TextureFormat,
}

impl AmbientPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        crate::diagnostics::breadcrumb(&format!(
            "ambient_mesh shader creating (format={format:?})"
        ));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ambient_mesh_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ambient_mesh.wgsl").into()),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ambient_uniform_buffer"),
            size: std::mem::size_of::<AmbientUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ambient_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ambient_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ambient_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ambient_pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        crate::diagnostics::breadcrumb("ambient_mesh shader created");
        Self {
            pipeline,
            uniform_buffer,
            bind_group,
            format,
        }
    }
}

impl shader::Primitive for AmbientMeshPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut shader::Storage,
        bounds: &Rectangle,
        _viewport: &shader::Viewport,
    ) {
        let needs_rebuild = storage
            .get::<AmbientPipeline>()
            .map(|p| p.format != format)
            .unwrap_or(true);

        if needs_rebuild {
            storage.store(AmbientPipeline::new(device, format));
        }

        if let Some(pipeline) = storage.get::<AmbientPipeline>() {
            let uniforms = AmbientUniforms {
                resolution_time_intensity: [
                    bounds.width.max(1.0),
                    bounds.height.max(1.0),
                    self.time,
                    self.intensity,
                ],
                pointer_xy: [self.pointer[0], self.pointer[1], 0.0, 0.0],
                color_a: [
                    self.palette.primary[0],
                    self.palette.primary[1],
                    self.palette.primary[2],
                    1.0,
                ],
                color_b: [
                    self.palette.secondary[0],
                    self.palette.secondary[1],
                    self.palette.secondary[2],
                    1.0,
                ],
                color_c: [
                    self.palette.tertiary[0],
                    self.palette.tertiary[1],
                    self.palette.tertiary[2],
                    1.0,
                ],
                color_deep: [
                    self.palette.deep[0],
                    self.palette.deep[1],
                    self.palette.deep[2],
                    1.0,
                ],
            };
            queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        }
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &shader::Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(pipeline) = storage.get::<AmbientPipeline>() else {
            return;
        };

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ambient_mesh_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width.max(1),
            clip_bounds.height.max(1),
        );
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &pipeline.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    fn validate_wgsl(name: &str, src: &str) {
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("WGSL parse failed for {name}:\n{}", e.emit_to_string(src)));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        );
        validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("WGSL validation failed for {name}: {e:?}"));
    }

    #[test]
    fn ambient_mesh_wgsl_is_valid() {
        validate_wgsl("ambient_mesh.wgsl", include_str!("ambient_mesh.wgsl"));
    }

    #[test]
    fn liquid_glass_wgsl_is_valid() {
        validate_wgsl("liquid_glass.wgsl", include_str!("liquid_glass.wgsl"));
    }
}
