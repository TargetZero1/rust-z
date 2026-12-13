#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareModel {
    RigOverview,
    Cpu,
    Gpu,
    Memory,
    Storage,
    Battery,
}

impl HardwareModel {
    pub fn glb_url(self) -> &'static str {
        match self {
            Self::RigOverview => "assets/models/rig.glb",
            Self::Cpu => "assets/models/cpu.glb",
            Self::Gpu => "assets/models/gpu.glb",
            Self::Memory => "assets/models/memory.glb",
            Self::Storage => "assets/models/storage.glb",
            Self::Battery => "assets/models/battery.glb",
        }
    }

    /// Default studio camera spherical coordinates: (yaw, pitch, distance)
    pub fn default_camera(self) -> (f32, f32, f32) {
        match self {
            Self::RigOverview => (-0.58, 0.52, 4.35),
            Self::Cpu => (0.56, 0.72, 3.25),
            Self::Gpu => (0.42, 0.24, 3.85),
            Self::Memory => (0.50, 0.28, 3.60),
            Self::Storage => (0.54, 0.56, 3.45),
            Self::Battery => (0.52, 0.58, 3.55),
        }
    }

    /// 3D world-space anchor points (glTF Y-up) for Overview interactive HUD callouts:
    /// (GPU, CPU, RAM, NVMe)
    pub fn callout_anchors(self) -> Option<[[f32; 3]; 4]> {
        match self {
            Self::RigOverview => Some([
                [-0.48, 0.56, 0.44],  // GPU top spine
                [-0.08, 0.24, -0.20], // CPU AIO OLED cap
                [0.66, 0.24, -0.18],  // DDR5 RAM bank
                [0.50, -0.01, 0.74],  // M.2 NVMe SSD
            ]),
            _ => None,
        }
    }
}
