/// Pure-Rust high-detail procedural 3D hardware geometry builder for WebGL2 PBR rendering.
/// Vertex format: 12 f32s per vertex -> [px, py, pz, nx, ny, nz, r, g, b, metallic, roughness, emissive]

#[derive(Debug, Clone, Copy)]
pub struct Mat {
    pub color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: f32,
}

impl Mat {
    pub const PCB: Self = Self {
        color: [0.075, 0.082, 0.102],
        metallic: 0.18,
        roughness: 0.62,
        emissive: 0.0,
    };
    pub const DARK_ALUM: Self = Self {
        color: [0.13, 0.145, 0.175],
        metallic: 0.78,
        roughness: 0.36,
        emissive: 0.0,
    };
    pub const GUNMETAL: Self = Self {
        color: [0.24, 0.26, 0.30],
        metallic: 0.88,
        roughness: 0.28,
        emissive: 0.0,
    };
    pub const TITANIUM: Self = Self {
        color: [0.46, 0.49, 0.54],
        metallic: 0.92,
        roughness: 0.24,
        emissive: 0.0,
    };
    pub const FIN_METAL: Self = Self {
        color: [0.20, 0.22, 0.26],
        metallic: 0.85,
        roughness: 0.34,
        emissive: 0.0,
    };
    pub const GOLD: Self = Self {
        color: [0.85, 0.67, 0.30],
        metallic: 0.96,
        roughness: 0.22,
        emissive: 0.0,
    };
    pub const FAN_BLADE: Self = Self {
        color: [0.11, 0.12, 0.145],
        metallic: 0.35,
        roughness: 0.42,
        emissive: 0.0,
    };
    pub const SILICON: Self = Self {
        color: [0.16, 0.19, 0.28],
        metallic: 0.94,
        roughness: 0.12,
        emissive: 0.12,
    };
    pub const COPPER_GLOW: Self = Self {
        color: [0.95, 0.42, 0.18],
        metallic: 0.25,
        roughness: 0.25,
        emissive: 1.0,
    };
    pub const STEEL_GLOW: Self = Self {
        color: [0.44, 0.66, 0.88],
        metallic: 0.25,
        roughness: 0.25,
        emissive: 0.85,
    };
    pub const GREEN_GLOW: Self = Self {
        color: [0.24, 0.78, 0.49],
        metallic: 0.25,
        roughness: 0.25,
        emissive: 0.9,
    };
    pub const CELL_DARK: Self = Self {
        color: [0.10, 0.11, 0.135],
        metallic: 0.42,
        roughness: 0.48,
        emissive: 0.0,
    };
}

#[derive(Default)]
pub struct MeshBuf {
    pub data: Vec<f32>,
}

impl MeshBuf {
    #[inline]
    fn push_v(&mut self, p: [f32; 3], n: [f32; 3], m: Mat) {
        self.data.extend_from_slice(&[
            p[0],
            p[1],
            p[2],
            n[0],
            n[1],
            n[2],
            m.color[0],
            m.color[1],
            m.color[2],
            m.metallic,
            m.roughness,
            m.emissive,
        ]);
    }

    pub fn push_tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], m: Mat) {
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = normalize([
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ]);
        self.push_v(a, n, m);
        self.push_v(b, n, m);
        self.push_v(c, n, m);
    }

    pub fn push_quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], m: Mat) {
        self.push_tri(a, b, c, m);
        self.push_tri(a, c, d, m);
    }

    /// Axis-aligned box centered at (cx, cy, cz) with size (sx, sy, sz).
    pub fn add_box(&mut self, c: [f32; 3], s: [f32; 3], m: Mat) {
        let hx = s[0] * 0.5;
        let hy = s[1] * 0.5;
        let hz = s[2] * 0.5;
        let (x0, x1) = (c[0] - hx, c[0] + hx);
        let (y0, y1) = (c[1] - hy, c[1] + hy);
        let (z0, z1) = (c[2] - hz, c[2] + hz);

        // +Z front
        self.push_quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], m);
        // -Z back
        self.push_quad([x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], m);
        // +Y top
        self.push_quad([x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0], m);
        // -Y bottom
        self.push_quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], m);
        // +X right
        self.push_quad([x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], m);
        // -X left
        self.push_quad([x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], m);
    }

    /// Chamfered box with crisp 45-degree beveled top & side catchlights for metallic studio glints.
    pub fn add_bevel_box(&mut self, c: [f32; 3], s: [f32; 3], bevel: f32, m: Mat) {
        let b = bevel.min(s[0] * 0.25).min(s[1] * 0.25).min(s[2] * 0.25);
        if b <= 0.0005 {
            self.add_box(c, s, m);
            return;
        }
        // Core slabs + chamfered top perimeter rim
        self.add_box([c[0], c[1] - b * 0.5, c[2]], [s[0], s[1] - b, s[2]], m);
        self.add_box(
            [c[0], c[1] + s[1] * 0.5 - b * 0.5, c[2]],
            [s[0] - b * 2.0, b, s[2] - b * 2.0],
            m,
        );

        let hx = s[0] * 0.5;
        let hy = s[1] * 0.5;
        let hz = s[2] * 0.5;
        let yt = c[1] + hy;
        let ym = yt - b;

        let (ox0, ox1) = (c[0] - hx, c[0] + hx);
        let (oz0, oz1) = (c[2] - hz, c[2] + hz);
        let (ix0, ix1) = (ox0 + b, ox1 - b);
        let (iz0, iz1) = (oz0 + b, oz1 - b);

        // 4 top chamfer slopes
        self.push_quad(
            [ox0, ym, oz1],
            [ox1, ym, oz1],
            [ix1, yt, iz1],
            [ix0, yt, iz1],
            m,
        );
        self.push_quad(
            [ox1, ym, oz0],
            [ox0, ym, oz0],
            [ix0, yt, iz0],
            [ix1, yt, iz0],
            m,
        );
        self.push_quad(
            [ox1, ym, oz1],
            [ox1, ym, oz0],
            [ix1, yt, iz0],
            [ix1, yt, iz1],
            m,
        );
        self.push_quad(
            [ox0, ym, oz0],
            [ox0, ym, oz1],
            [ix0, yt, iz1],
            [ix0, yt, iz0],
            m,
        );
    }

    /// Cylinder along Y axis (axis=1) or Z axis (axis=2).
    pub fn add_cylinder(
        &mut self,
        c: [f32; 3],
        radius: f32,
        height: f32,
        segs: usize,
        axis: u8,
        m: Mat,
    ) {
        let half = height * 0.5;
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (c0, s0) = (a0.cos(), a0.sin());
            let (c1, s1) = (a1.cos(), a1.sin());

            let pt = |ca: f32, sa: f32, h: f32| -> [f32; 3] {
                match axis {
                    2 => [c[0] + ca * radius, c[1] + sa * radius, c[2] + h],
                    _ => [c[0] + ca * radius, c[1] + h, c[2] + sa * radius],
                }
            };
            let center_hi = match axis {
                2 => [c[0], c[1], c[2] + half],
                _ => [c[0], c[1] + half, c[2]],
            };
            let center_lo = match axis {
                2 => [c[0], c[1], c[2] - half],
                _ => [c[0], c[1] - half, c[2]],
            };

            let p00 = pt(c0, s0, -half);
            let p10 = pt(c1, s1, -half);
            let p11 = pt(c1, s1, half);
            let p01 = pt(c0, s0, half);

            if axis == 2 {
                self.push_quad(p00, p10, p11, p01, m);
                self.push_tri(center_hi, p01, p11, m);
                self.push_tri(center_lo, p10, p00, m);
            } else {
                self.push_quad(p10, p00, p01, p11, m);
                self.push_tri(center_hi, p11, p01, m);
                self.push_tri(center_lo, p00, p10, m);
            }
        }
    }

    /// Hollow machined ring along Z axis (for GPU fan shrouds).
    pub fn add_ring_z(
        &mut self,
        c: [f32; 3],
        r_in: f32,
        r_out: f32,
        depth: f32,
        segs: usize,
        m: Mat,
    ) {
        let hz = depth * 0.5;
        for i in 0..segs {
            let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
            let (c0, s0) = (a0.cos(), a0.sin());
            let (c1, s1) = (a1.cos(), a1.sin());

            let i0f = [c[0] + c0 * r_in, c[1] + s0 * r_in, c[2] + hz];
            let i1f = [c[0] + c1 * r_in, c[1] + s1 * r_in, c[2] + hz];
            let o0f = [c[0] + c0 * r_out, c[1] + s0 * r_out, c[2] + hz];
            let o1f = [c[0] + c1 * r_out, c[1] + s1 * r_out, c[2] + hz];

            let i0b = [i0f[0], i0f[1], c[2] - hz];
            let i1b = [i1f[0], i1f[1], c[2] - hz];
            let o0b = [o0f[0], o0f[1], c[2] - hz];
            let o1b = [o1f[0], o1f[1], c[2] - hz];

            // Front face
            self.push_quad(i0f, o0f, o1f, i1f, m);
            // Back face
            self.push_quad(o0b, i0b, i1b, o1b, m);
            // Outer rim
            self.push_quad(o0b, o1b, o1f, o0f, m);
            // Inner bore
            self.push_quad(i1b, i0b, i0f, i1f, m);
        }
    }

    /// Detailed 9-blade 3D axial GPU fan rotor centered at origin (rotated dynamically per frame).
    pub fn add_fan_rotor_z(&mut self, radius: f32, depth: f32, blades: usize) {
        let hub_r = radius * 0.30;
        self.add_cylinder([0.0, 0.0, 0.0], hub_r, depth * 0.9, 24, 2, Mat::GUNMETAL);
        self.add_cylinder(
            [0.0, 0.0, depth * 0.44],
            hub_r * 0.72,
            depth * 0.08,
            24,
            2,
            Mat::TITANIUM,
        );

        for i in 0..blades {
            let base_a = (i as f32 / blades as f32) * std::f32::consts::TAU;
            let a_in_0 = base_a;
            let a_in_1 = base_a + 0.34;
            let a_out_0 = base_a + 0.24;
            let a_out_1 = base_a + 0.62;

            let r_in = hub_r * 0.92;
            let r_out = radius * 0.95;
            let z_lo = -depth * 0.32;
            let z_hi = depth * 0.36;

            let p0 = [a_in_0.cos() * r_in, a_in_0.sin() * r_in, z_lo];
            let p1 = [a_in_1.cos() * r_in, a_in_1.sin() * r_in, z_hi];
            let p2 = [a_out_1.cos() * r_out, a_out_1.sin() * r_out, z_hi * 0.85];
            let p3 = [a_out_0.cos() * r_out, a_out_0.sin() * r_out, z_lo * 0.85];

            // Double-sided twisted airfoil blade
            self.push_quad(p0, p3, p2, p1, Mat::FAN_BLADE);
            self.push_quad(p1, p2, p3, p0, Mat::FAN_BLADE);
        }
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Container holding static body mesh + optional independently spinning fan rotor meshes & centers.
pub struct HardwareScene {
    pub body: MeshBuf,
    pub fans: Vec<([f32; 3], MeshBuf)>,
    pub default_yaw: f32,
    pub default_pitch: f32,
    pub default_dist: f32,
    /// Optional 3D anchor points for Overview interactive callouts: (GPU, CPU, RAM, NVMe)
    pub callout_anchors: Option<[[f32; 3]; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareModel {
    RigOverview,
    Cpu,
    Gpu,
    Memory,
    Storage,
    Battery,
}

pub fn build_scene(kind: HardwareModel) -> HardwareScene {
    match kind {
        HardwareModel::RigOverview => build_rig_overview(),
        HardwareModel::Cpu => build_cpu_model(),
        HardwareModel::Gpu => build_gpu_model(),
        HardwareModel::Memory => build_memory_model(),
        HardwareModel::Storage => build_storage_model(),
        HardwareModel::Battery => build_battery_model(),
    }
}

/// 1. Full 3D Isometric Motherboard + Mounted Dual-Fan GPU + Copper CPU Cooler + DDR5 + NVMe
fn build_rig_overview() -> HardwareScene {
    let mut b = MeshBuf::default();

    // Main matte-black motherboard PCB
    b.add_bevel_box([0.0, -0.18, 0.0], [2.45, 0.08, 2.15], 0.02, Mat::PCB);

    // Rear Aluminum I/O Armor & Ports (back-left)
    b.add_bevel_box(
        [-0.92, 0.04, -0.58],
        [0.46, 0.36, 0.88],
        0.03,
        Mat::DARK_ALUM,
    );
    b.add_box([-1.14, 0.02, -0.78], [0.06, 0.16, 0.22], Mat::TITANIUM);
    b.add_box([-1.14, 0.02, -0.45], [0.06, 0.14, 0.24], Mat::TITANIUM);

    // Top VRM Finned Heatsink
    b.add_bevel_box(
        [-0.05, 0.01, -0.84],
        [1.05, 0.26, 0.28],
        0.025,
        Mat::GUNMETAL,
    );
    for i in 0..8 {
        let x = -0.48 + i as f32 * 0.125;
        b.add_box([x, 0.14, -0.84], [0.04, 0.06, 0.26], Mat::DARK_ALUM);
    }

    // Center-Top CPU Liquid Cooler Block + Glowing Copper Perimeter Ring
    let cpu_c = [-0.08, 0.08, -0.22];
    b.add_bevel_box(cpu_c, [0.64, 0.32, 0.64], 0.04, Mat::DARK_ALUM);
    b.add_box(
        [cpu_c[0], cpu_c[1] + 0.155, cpu_c[2]],
        [0.50, 0.03, 0.50],
        Mat::PCB,
    );
    // Glowing copper rim square around top of CPU block
    b.add_box(
        [cpu_c[0], cpu_c[1] + 0.165, cpu_c[2] + 0.265],
        [0.56, 0.026, 0.028],
        Mat::COPPER_GLOW,
    );
    b.add_box(
        [cpu_c[0], cpu_c[1] + 0.165, cpu_c[2] - 0.265],
        [0.56, 0.026, 0.028],
        Mat::COPPER_GLOW,
    );
    b.add_box(
        [cpu_c[0] + 0.265, cpu_c[1] + 0.165, cpu_c[2]],
        [0.028, 0.026, 0.56],
        Mat::COPPER_GLOW,
    );
    b.add_box(
        [cpu_c[0] - 0.265, cpu_c[1] + 0.165, cpu_c[2]],
        [0.028, 0.026, 0.56],
        Mat::COPPER_GLOW,
    );

    // Right-Middle Dual DDR5 RAM Sticks
    for idx in 0..2 {
        let rx = 0.54 + idx as f32 * 0.18;
        b.add_bevel_box([rx, 0.07, -0.18], [0.08, 0.36, 1.05], 0.015, Mat::GUNMETAL);
        b.add_box([rx, 0.26, -0.18], [0.05, 0.025, 0.98], Mat::COPPER_GLOW);
    }
    // 24-pin ATX power socket on far right
    b.add_box([1.02, -0.06, -0.18], [0.14, 0.16, 0.64], Mat::DARK_ALUM);

    // Lower-Right M.2 NVMe Ribbed Heatsink + Copper Stripe
    let nvme_c = [0.46, -0.07, 0.68];
    b.add_bevel_box(nvme_c, [0.92, 0.09, 0.28], 0.015, Mat::GUNMETAL);
    for r in 0..4 {
        let rz = nvme_c[2] - 0.09 + r as f32 * 0.06;
        b.add_box(
            [nvme_c[0], nvme_c[1] + 0.055, rz],
            [0.86, 0.025, 0.024],
            Mat::TITANIUM,
        );
    }
    b.add_box(
        [nvme_c[0], nvme_c[1] + 0.055, nvme_c[2] - 0.11],
        [0.86, 0.025, 0.022],
        Mat::COPPER_GLOW,
    );

    // Chipset Heatsink (bottom-center-right)
    b.add_bevel_box(
        [0.52, -0.07, 0.24],
        [0.52, 0.10, 0.36],
        0.02,
        Mat::DARK_ALUM,
    );

    // Left-Front Vertically Mounted Dual-Fan Sculpted GPU
    let gpu_c = [-0.42, 0.22, 0.44];
    b.add_bevel_box(gpu_c, [1.52, 0.64, 0.24], 0.035, Mat::GUNMETAL);
    b.add_box(
        [gpu_c[0], gpu_c[1], gpu_c[2] + 0.02],
        [1.38, 0.52, 0.22],
        Mat::DARK_ALUM,
    );
    // Copper accent bevel line across GPU top
    b.add_box(
        [gpu_c[0], gpu_c[1] + 0.325, gpu_c[2] + 0.04],
        [1.28, 0.022, 0.022],
        Mat::COPPER_GLOW,
    );
    // Dual recessed fan rings on GPU front (+Z face)
    let f1_pos = [gpu_c[0] - 0.38, gpu_c[1], gpu_c[2] + 0.125];
    let f2_pos = [gpu_c[0] + 0.38, gpu_c[1], gpu_c[2] + 0.125];
    b.add_ring_z(f1_pos, 0.22, 0.265, 0.05, 28, Mat::TITANIUM);
    b.add_ring_z(f2_pos, 0.22, 0.265, 0.05, 28, Mat::TITANIUM);
    b.add_cylinder(
        [f1_pos[0], f1_pos[1], f1_pos[2] - 0.03],
        0.22,
        0.02,
        24,
        2,
        Mat::PCB,
    );
    b.add_cylinder(
        [f2_pos[0], f2_pos[1], f2_pos[2] - 0.03],
        0.22,
        0.02,
        24,
        2,
        Mat::PCB,
    );

    let mut fan1 = MeshBuf::default();
    fan1.add_fan_rotor_z(0.215, 0.045, 9);
    let mut fan2 = MeshBuf::default();
    fan2.add_fan_rotor_z(0.215, 0.045, 9);

    HardwareScene {
        body: b,
        fans: vec![(f1_pos, fan1), (f2_pos, fan2)],
        default_yaw: -0.58,
        default_pitch: 0.48,
        default_dist: 4.15,
        callout_anchors: Some([
            [gpu_c[0] - 0.15, gpu_c[1] + 0.22, gpu_c[2] + 0.12], // GPU
            [cpu_c[0], cpu_c[1] + 0.20, cpu_c[2]],               // CPU
            [0.64, 0.28, -0.18],                                 // RAM
            [nvme_c[0], nvme_c[1] + 0.08, nvme_c[2]],            // NVMe
        ]),
    }
}

/// 2. Sculpted Dual-Fan Flagship GPU (Founders Edition Anodized Exoskeleton)
fn build_gpu_model() -> HardwareScene {
    let mut b = MeshBuf::default();

    // Main outer titanium/gunmetal exoskeleton frame
    b.add_bevel_box([0.0, 0.0, 0.0], [2.75, 1.12, 0.36], 0.055, Mat::GUNMETAL);
    // Inner dark shroud recess
    b.add_box([0.0, 0.0, 0.015], [2.56, 0.94, 0.35], Mat::DARK_ALUM);

    // Dense aluminum heatsink fins along top & bottom vented channels
    for i in 0..22 {
        let x = -1.16 + i as f32 * 0.11;
        b.add_box([x, 0.49, 0.0], [0.025, 0.14, 0.30], Mat::FIN_METAL);
        b.add_box([x, -0.49, 0.0], [0.025, 0.14, 0.30], Mat::FIN_METAL);
    }

    // Signature sculpted titanium X-bridge center divider + copper inner trim
    b.add_bevel_box([0.0, 0.0, 0.02], [0.36, 0.96, 0.36], 0.03, Mat::GUNMETAL);
    b.add_box([0.0, 0.0, 0.205], [0.22, 0.72, 0.02], Mat::TITANIUM);
    // Warm copper edge accents flanking center bridge
    b.add_box([-0.14, 0.0, 0.205], [0.022, 0.76, 0.025], Mat::COPPER_GLOW);
    b.add_box([0.14, 0.0, 0.205], [0.022, 0.76, 0.025], Mat::COPPER_GLOW);
    // Top copper edge accent bar
    b.add_box([0.0, 0.565, 0.06], [1.95, 0.024, 0.024], Mat::COPPER_GLOW);

    // Left machined I/O bracket
    b.add_bevel_box(
        [-1.41, -0.04, 0.0],
        [0.07, 1.28, 0.34],
        0.015,
        Mat::TITANIUM,
    );
    b.add_box([-1.44, 0.59, 0.0], [0.14, 0.05, 0.24], Mat::TITANIUM);

    // Bottom PCIe x16 connector PCB + gold fingers
    b.add_box([-0.42, -0.62, -0.04], [1.18, 0.14, 0.04], Mat::PCB);
    for i in 0..24 {
        let fx = -0.96 + i as f32 * 0.046;
        if (fx + 0.72).abs() < 0.04 {
            continue; // PCIe key notch
        }
        b.add_box([fx, -0.65, -0.04], [0.026, 0.075, 0.046], Mat::GOLD);
    }

    // 12VHPWR power socket on top-right
    b.add_box([0.92, 0.58, 0.0], [0.26, 0.09, 0.16], Mat::PCB);

    // Dual recessed axial fan housings
    let f1 = [-0.74, 0.0, 0.185];
    let f2 = [0.74, 0.0, 0.185];
    b.add_ring_z(f1, 0.41, 0.47, 0.09, 36, Mat::TITANIUM);
    b.add_ring_z(f2, 0.41, 0.47, 0.09, 36, Mat::TITANIUM);
    b.add_cylinder([f1[0], f1[1], f1[2] - 0.06], 0.41, 0.03, 32, 2, Mat::PCB);
    b.add_cylinder([f2[0], f2[1], f2[2] - 0.06], 0.41, 0.03, 32, 2, Mat::PCB);

    let mut fan1 = MeshBuf::default();
    fan1.add_fan_rotor_z(0.40, 0.075, 9);
    let mut fan2 = MeshBuf::default();
    fan2.add_fan_rotor_z(0.40, 0.075, 9);

    HardwareScene {
        body: b,
        fans: vec![(f1, fan1), (f2, fan2)],
        default_yaw: 0.36,
        default_pitch: 0.22,
        default_dist: 3.45,
        callout_anchors: None,
    }
}

/// 3. Flagship Exposed Silicon Die Processor with Multi-Stepped Titanium IHS & Gold Pads
fn build_cpu_model() -> HardwareScene {
    let mut b = MeshBuf::default();

    // Matte-black multi-layer PCB substrate
    b.add_bevel_box([0.0, -0.10, 0.0], [2.05, 0.10, 2.05], 0.025, Mat::PCB);

    // Pin-1 corner copper triangle marker
    b.add_box([-0.92, -0.045, 0.92], [0.12, 0.015, 0.12], Mat::GOLD);

    // Perimeter brushed-gold contact pads along all 4 substrate edges
    for i in 0..16 {
        let t = -0.82 + i as f32 * (1.64 / 15.0);
        b.add_box([t, -0.045, -0.94], [0.055, 0.016, 0.055], Mat::GOLD);
        b.add_box([t, -0.045, 0.94], [0.055, 0.016, 0.055], Mat::GOLD);
        b.add_box([-0.94, -0.045, t], [0.055, 0.016, 0.055], Mat::GOLD);
        b.add_box([0.94, -0.045, t], [0.055, 0.016, 0.055], Mat::GOLD);
    }

    // Multi-stepped brushed titanium Integrated Heat Spreader (IHS)
    b.add_bevel_box([0.0, 0.02, 0.0], [1.66, 0.14, 1.66], 0.04, Mat::GUNMETAL);
    b.add_bevel_box([0.0, 0.12, 0.0], [1.38, 0.10, 1.38], 0.035, Mat::TITANIUM);

    // Central cutaway recess revealing the exposed iridescent silicon die
    b.add_box([0.0, 0.165, 0.0], [0.84, 0.03, 0.96], Mat::PCB);
    b.add_bevel_box([0.0, 0.195, 0.0], [0.68, 0.06, 0.80], 0.015, Mat::SILICON);

    // Subtle micro-die cluster tiles glowing warm copper / steel inside the silicon
    for row in 0..4 {
        for col in 0..3 {
            let x = -0.20 + col as f32 * 0.20;
            let z = -0.27 + row as f32 * 0.18;
            let m = if row < 2 {
                Mat::COPPER_GLOW
            } else {
                Mat::STEEL_GLOW
            };
            b.add_box([x, 0.228, z], [0.14, 0.008, 0.12], m);
        }
    }

    // SMD capacitors flanking the silicon die
    for i in 0..6 {
        let z = -0.30 + i as f32 * 0.12;
        b.add_box([-0.39, 0.185, z], [0.035, 0.025, 0.055], Mat::GOLD);
        b.add_box([0.39, 0.185, z], [0.035, 0.025, 0.055], Mat::GOLD);
    }

    HardwareScene {
        body: b,
        fans: vec![],
        default_yaw: 0.62,
        default_pitch: 0.68,
        default_dist: 3.15,
        callout_anchors: None,
    }
}

/// 4. Staggered Dual DDR5 Anodized Aluminum RAM Modules with Diffused Copper Light-Bars
fn build_memory_model() -> HardwareScene {
    let mut b = MeshBuf::default();

    let sticks = [([-0.14, -0.06, 0.32]), ([0.14, 0.08, -0.32])];
    for pos in sticks {
        // Dark PCB core
        b.add_box(
            [pos[0], pos[1] - 0.36, pos[2]],
            [2.52, 0.18, 0.045],
            Mat::PCB,
        );
        // Fine gold edge-connector fingers along bottom edge
        for i in 0..32 {
            let fx = pos[0] - 1.18 + i as f32 * (2.36 / 31.0);
            if (fx - pos[0] - 0.12).abs() < 0.06 {
                continue; // DDR5 key notch
            }
            b.add_box([fx, pos[1] - 0.42, pos[2]], [0.042, 0.09, 0.054], Mat::GOLD);
        }
        // Sculpted chamfered aluminum heatspreader plates
        b.add_bevel_box(
            [pos[0], pos[1], pos[2]],
            [2.58, 0.68, 0.15],
            0.03,
            Mat::GUNMETAL,
        );
        // Geometric accent ridges
        b.add_bevel_box(
            [pos[0] - 0.45, pos[1] - 0.02, pos[2]],
            [1.15, 0.32, 0.175],
            0.02,
            Mat::DARK_ALUM,
        );
        b.add_bevel_box(
            [pos[0] + 0.58, pos[1] + 0.04, pos[2]],
            [0.92, 0.28, 0.175],
            0.02,
            Mat::TITANIUM,
        );
        // Glowing diffused copper light-bar along top edge
        b.add_bevel_box(
            [pos[0], pos[1] + 0.365, pos[2]],
            [2.42, 0.075, 0.11],
            0.015,
            Mat::COPPER_GLOW,
        );
    }

    HardwareScene {
        body: b,
        fans: vec![],
        default_yaw: 0.48,
        default_pitch: 0.30,
        default_dist: 3.40,
        callout_anchors: None,
    }
}

/// 5. M.2 2280 NVMe SSD with CNC-Ribbed Gunmetal Heatsink & Copper Thermal Groove
fn build_storage_model() -> HardwareScene {
    let mut b = MeshBuf::default();

    // Matte-black M.2 2280 PCB
    b.add_bevel_box([0.0, -0.06, 0.0], [2.75, 0.065, 0.86], 0.015, Mat::PCB);

    // Left M-Key gold edge connector pins
    for i in 0..10 {
        let fz = -0.34 + i as f32 * 0.076;
        if (fz - 0.12).abs() < 0.045 {
            continue; // M-key slot
        }
        b.add_box([-1.42, -0.06, fz], [0.16, 0.072, 0.044], Mat::GOLD);
    }

    // Right semicircular copper/gold mounting screw ring
    b.add_cylinder([1.34, -0.055, 0.0], 0.11, 0.075, 20, 1, Mat::GOLD);

    // Base heatsink block
    b.add_bevel_box(
        [-0.04, 0.04, 0.0],
        [2.28, 0.14, 0.78],
        0.025,
        Mat::DARK_ALUM,
    );

    // 9 longitudinal CNC-milled gunmetal aluminum cooling fins
    for i in 0..9 {
        let z = -0.32 + i as f32 * 0.08;
        let mat = if i == 1 {
            Mat::COPPER_GLOW
        } else if i % 2 == 0 {
            Mat::TITANIUM
        } else {
            Mat::GUNMETAL
        };
        b.add_bevel_box([-0.04, 0.15, z], [2.22, 0.09, 0.042], 0.01, mat);
    }

    HardwareScene {
        body: b,
        fans: vec![],
        default_yaw: 0.54,
        default_pitch: 0.56,
        default_dist: 3.35,
        callout_anchors: None,
    }
}

/// 6. Sculpted 4-Cell Anodized Laptop Battery Pack with Live Edge Status Strip
fn build_battery_model() -> HardwareScene {
    let mut b = MeshBuf::default();

    // Main outer chamfered aluminum enclosure
    b.add_bevel_box([0.0, 0.0, 0.0], [2.70, 0.24, 1.38], 0.045, Mat::DARK_ALUM);

    // 4 sculpted Li-Ion cell chambers separated by machined ribs
    for i in 0..4 {
        let x = -0.94 + i as f32 * 0.625;
        b.add_bevel_box([x, 0.13, 0.0], [0.55, 0.06, 1.18], 0.02, Mat::CELL_DARK);
        b.add_box([x, 0.162, 0.0], [0.46, 0.012, 1.06], Mat::GUNMETAL);
    }

    // Left metallic multi-pin power connector tab
    b.add_bevel_box([-1.42, -0.02, 0.0], [0.18, 0.14, 0.44], 0.02, Mat::TITANIUM);
    for i in 0..6 {
        let z = -0.15 + i as f32 * 0.06;
        b.add_box([-1.52, -0.02, z], [0.06, 0.05, 0.028], Mat::GOLD);
    }

    // Front glowing copper/emerald status edge bar
    b.add_box([0.0, 0.0, 0.695], [1.45, 0.048, 0.026], Mat::COPPER_GLOW);
    b.add_box([0.88, 0.0, 0.695], [0.22, 0.048, 0.026], Mat::GREEN_GLOW);

    HardwareScene {
        body: b,
        fans: vec![],
        default_yaw: 0.52,
        default_pitch: 0.58,
        default_dist: 3.45,
        callout_anchors: None,
    }
}
