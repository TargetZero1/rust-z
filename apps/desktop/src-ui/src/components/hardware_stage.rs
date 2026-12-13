use crate::components::glb_loader::{
    self, GlbMaterial, decode_image_bytes, fetch_glb, mat4_identity, mat4_mul,
};
use crate::components::hardware_meshes::HardwareModel;
use crate::state::NavTab;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{
    WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlShader, WebGlTexture,
    WebGlVertexArrayObject,
};

type RafSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

const VERT_SRC: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec2 a_uv;

uniform mat4 u_mvp;
uniform mat4 u_model;

out vec3 v_world_pos;
out vec3 v_normal;
out vec2 v_uv;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    mat3 norm_mat = transpose(inverse(mat3(u_model)));
    vec3 wn = norm_mat * a_norm;
    v_normal = length(wn) > 1e-6 ? normalize(wn) : vec3(0.0, 1.0, 0.0);
    v_uv = a_uv;
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

const FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec3 v_world_pos;
in vec3 v_normal;
in vec2 v_uv;

uniform vec3 u_cam_pos;
uniform float u_pulse;
uniform vec4 u_base_color;
uniform float u_metallic;
uniform float u_roughness;
uniform vec3 u_emissive;
uniform float u_normal_scale;
uniform int u_has_tex;
uniform int u_has_norm;
uniform int u_has_orm;
uniform int u_has_emissive_tex;
uniform sampler2D u_tex;
uniform sampler2D u_norm_tex;
uniform sampler2D u_orm_tex;
uniform sampler2D u_emissive_tex;

out vec4 frag_color;

const float PI = 3.14159265359;

float dist_ggx(vec3 N, vec3 H, float roughness) {
    float a = roughness * roughness;
    float a2 = a * a;
    float ndh = max(dot(N, H), 0.0);
    float d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 0.0001);
}

float geom_smith(float ndv, float ndl, float r) {
    float k = ((r + 1.0) * (r + 1.0)) * 0.125;
    float gv = ndv / (ndv * (1.0 - k) + k);
    float gl = ndl / (ndl * (1.0 - k) + k);
    return gv * gl;
}

vec3 fresnel_schlick(float cos_theta, vec3 F0) {
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

vec3 eval_light(vec3 L, vec3 radiance, vec3 N, vec3 V, vec3 albedo, float metallic, float roughness, vec3 F0) {
    vec3 H = normalize(V + L);
    float ndl = max(dot(N, L), 0.0);
    float ndv = max(dot(N, V), 0.001);
    float NDF = dist_ggx(N, H, roughness);
    float G = geom_smith(ndv, ndl, roughness);
    vec3 F = fresnel_schlick(max(dot(H, V), 0.0), F0);

    vec3 spec = (NDF * G * F) / max(4.0 * ndv * ndl, 0.001);
    vec3 kD = (vec3(1.0) - F) * (1.0 - metallic);
    return (kD * albedo / PI + spec) * radiance * ndl;
}

// Screen-space cotangent frame for OpenGL Y+ normal maps without tangent vertex attributes
vec3 perturb_normal(vec3 N, vec3 V, vec2 uv, vec3 map_n) {
    vec3 dp1 = dFdx(v_world_pos);
    vec3 dp2 = dFdy(v_world_pos);
    vec2 duv1 = dFdx(uv);
    vec2 duv2 = dFdy(uv);

    vec3 dp2perp = cross(dp2, N);
    vec3 dp1perp = cross(N, dp1);
    vec3 T = dp2perp * duv1.x + dp1perp * duv2.x;
    vec3 B = dp2perp * duv1.y + dp1perp * duv2.y;
    float max_len2 = max(dot(T, T), dot(B, B));
    if (max_len2 < 1e-10) {
        return N;
    }
    float invmax = inversesqrt(max_len2);
    mat3 TBN = mat3(T * invmax, B * invmax, N);
    vec3 perturbed = TBN * map_n;
    return length(perturbed) > 1e-6 ? normalize(perturbed) : N;
}

// High-contrast dark studio softbox IBL (keeps obsidian blacks deep & metallic bevels razor-crisp)
vec3 eval_studio_ibl(vec3 R, float roughness) {
    float sharp = mix(22.0, 2.2, roughness);
    float top_box = pow(clamp(dot(R, normalize(vec3(-0.28, 0.90, 0.34))), 0.0, 1.0), sharp);
    float left_strip = pow(clamp(dot(R, normalize(vec3(-0.84, 0.34, 0.42))), 0.0, 1.0), sharp * 0.85);
    float copper_rim = pow(clamp(dot(R, normalize(vec3(0.84, 0.28, -0.46))), 0.0, 1.0), sharp * 0.80);
    float floor_fill = pow(clamp(dot(R, normalize(vec3(0.28, -0.84, 0.46))), 0.0, 1.0), sharp * 0.55);

    vec3 base_env = mix(vec3(0.022, 0.026, 0.036), vec3(0.115, 0.130, 0.165), smoothstep(-0.35, 0.85, R.y));
    vec3 studio = base_env
        + vec3(0.95, 1.00, 1.12) * top_box * mix(1.20, 0.36, roughness)
        + vec3(0.48, 0.58, 0.78) * left_strip * mix(0.85, 0.28, roughness)
        + vec3(1.12, 0.50, 0.22) * copper_rim * mix(0.92, 0.34, roughness)
        + vec3(0.24, 0.28, 0.35) * floor_fill * 0.45;
    return studio;
}

// Official Khronos PBR Neutral tone mapper (matches Blender Khronos PBR Neutral view transform)
vec3 pbr_neutral_tonemap(vec3 color) {
    const float start_comp = 0.8 - 0.04;
    const float desat = 0.15;
    float x = min(color.r, min(color.g, color.b));
    float offset = x < 0.08 ? x - 6.25 * x * x : 0.04;
    color -= offset;
    float peak = max(color.r, max(color.g, color.b));
    if (peak < start_comp) return color;
    float d = 1.0 - start_comp;
    float new_peak = 1.0 - d * d / (peak + d - start_comp);
    color *= new_peak / peak;
    float g = 1.0 - 1.0 / (desat * (peak - new_peak) + 1.0);
    return mix(color, vec3(new_peak), g);
}

void main() {
    vec3 N = length(v_normal) > 1e-6 ? normalize(v_normal) : vec3(0.0, 1.0, 0.0);
    if (!gl_FrontFacing) N = -N;
    vec3 V = normalize(u_cam_pos - v_world_pos);

    if (u_has_norm == 1) {
        vec3 n_sample = texture(u_norm_tex, v_uv).rgb * 2.0 - 1.0;
        n_sample.xy *= u_normal_scale;
        if (length(n_sample) > 1e-5) {
            N = perturb_normal(N, V, v_uv, normalize(n_sample));
        }
    }

    vec3 albedo = u_base_color.rgb;
    if (u_has_tex == 1) {
        vec3 tex_srgb = texture(u_tex, v_uv).rgb;
        albedo *= pow(tex_srgb, vec3(2.2));
    }

    float ao = 1.0;
    float roughness = u_roughness;
    float metallic = u_metallic;
    if (u_has_orm == 1) {
        vec3 orm = texture(u_orm_tex, v_uv).rgb;
        ao = mix(0.35, 1.0, orm.r);
        roughness = clamp(roughness * orm.g, 0.08, 0.96);
        metallic = clamp(metallic * orm.b, 0.0, 1.0);
    } else {
        roughness = clamp(roughness, 0.08, 0.96);
        metallic = clamp(metallic, 0.0, 1.0);
    }

    vec3 F0 = mix(vec3(0.04), albedo, metallic);

    // Calibrated 4-point dark studio lighting (high contrast, zero silver washout)
    vec3 Lo = vec3(0.0);
    Lo += eval_light(normalize(vec3(-2.4, 4.6, 3.6)), vec3(2.15, 2.22, 2.38), N, V, albedo, metallic, roughness, F0);
    Lo += eval_light(normalize(vec3(4.0, 2.2, -2.6)), vec3(1.95, 0.92, 0.42), N, V, albedo, metallic, roughness, F0);
    Lo += eval_light(normalize(vec3(2.8, -2.4, 3.4)), vec3(0.72, 0.88, 1.10), N, V, albedo, metallic, roughness, F0);
    Lo += eval_light(normalize(vec3(-2.5, -3.2, -2.5)), vec3(0.68, 0.72, 0.82), N, V, albedo, metallic, roughness, F0);

    vec3 R = reflect(-V, N);
    float ndv = max(dot(N, V), 0.0);
    vec3 F_env = fresnel_schlick(ndv, F0);
    vec3 env_spec = eval_studio_ibl(R, roughness);
    vec3 env_diff = mix(vec3(0.085, 0.092, 0.115), vec3(0.24, 0.26, 0.31), N.y * 0.5 + 0.5);
    vec3 ambient = ((1.0 - metallic) * albedo * env_diff + F_env * env_spec * (1.12 - roughness * 0.65)) * ao;

    vec3 color = ambient + Lo;

    if (u_has_emissive_tex == 1) {
        vec3 em_tex = pow(texture(u_emissive_tex, v_uv).rgb, vec3(2.2));
        vec3 em_mult = length(u_emissive) > 0.01 ? u_emissive : vec3(1.0);
        color += em_tex * em_mult * (0.92 + u_pulse * 0.22);
    } else if (length(u_emissive) > 0.01) {
        color += u_emissive * (0.85 + u_pulse * 0.35);
    }

    // Khronos PBR Neutral tone mapping + sRGB gamma
    color = pbr_neutral_tonemap(color * 0.95);
    color = pow(clamp(color, 0.0, 1.0), vec3(1.0 / 2.2));
    frag_color = vec4(color, 1.0);
}
"#;

fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-6 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn quat_axis_angle(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_nlerp(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    quat_norm([
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ])
}

fn quat_to_mat4(q: [f32; 4]) -> [f32; 16] {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let x2 = x + x;
    let y2 = y + y;
    let z2 = z + z;
    let xx = x * x2;
    let xy = x * y2;
    let xz = x * z2;
    let yy = y * y2;
    let yz = y * z2;
    let zz = z * z2;
    let wx = w * x2;
    let wy = w * y2;
    let wz = w * z2;
    [
        1.0 - (yy + zz),
        xy + wz,
        xz - wy,
        0.0,
        xy - wz,
        1.0 - (xx + zz),
        yz + wx,
        0.0,
        xz + wy,
        yz - wx,
        1.0 - (xx + yy),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

fn quat_from_studio_orbit(yaw: f32, pitch: f32) -> [f32; 4] {
    let qx = quat_axis_angle([1.0, 0.0, 0.0], pitch);
    let qy = quat_axis_angle([0.0, 1.0, 0.0], -yaw);
    quat_norm(quat_mul(qx, qy))
}

#[derive(Clone, Copy)]
struct OrbitState {
    rot: [f32; 4],
    target_rot: [f32; 4],
    default_rot: [f32; 4],
    dist: f32,
    target_dist: f32,
    default_dist: f32,
    vel_x: f32,
    vel_y: f32,
    dragging: bool,
    last_x: f64,
    last_y: f64,
    user_interacted: bool,
}

impl OrbitState {
    fn new(yaw: f32, pitch: f32, dist: f32) -> Self {
        let default_rot = quat_from_studio_orbit(yaw, pitch);
        Self {
            rot: default_rot,
            target_rot: default_rot,
            default_rot,
            dist,
            target_dist: dist,
            default_dist: dist,
            vel_x: 0.0,
            vel_y: 0.0,
            dragging: false,
            last_x: 0.0,
            last_y: 0.0,
            user_interacted: false,
        }
    }

    fn apply_screen_drag(&mut self, dx: f32, dy: f32) {
        let sens = 0.0085f32;
        let qy = quat_axis_angle([0.0, 1.0, 0.0], dx * sens);
        let qx = quat_axis_angle([1.0, 0.0, 0.0], dy * sens);
        let delta = quat_mul(qx, qy);
        self.target_rot = quat_norm(quat_mul(delta, self.target_rot));
    }

    fn reset(&mut self) {
        self.target_rot = self.default_rot;
        self.target_dist = self.default_dist;
        self.vel_x = 0.0;
        self.vel_y = 0.0;
        self.user_interacted = false;
    }
}

struct GpuPrim {
    vao: WebGlVertexArrayObject,
    vbo: WebGlBuffer,
    ebo: WebGlBuffer,
    index_count: i32,
    material_idx: Option<usize>,
}

struct GpuNode {
    is_fan: bool,
    world_matrix: [f32; 16],
    prims: Vec<GpuPrim>,
}

struct GpuScene {
    nodes: Vec<GpuNode>,
    materials: Vec<GlbMaterial>,
    textures: Vec<Option<WebGlTexture>>,
    center: [f32; 3],
}

fn compile_shader(gl: &Gl, kind: u32, src: &str) -> Result<WebGlShader, String> {
    let sh = gl.create_shader(kind).ok_or("create_shader failed")?;
    gl.shader_source(&sh, src);
    gl.compile_shader(&sh);
    if gl
        .get_shader_parameter(&sh, Gl::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(sh)
    } else {
        Err(gl.get_shader_info_log(&sh).unwrap_or_default())
    }
}

fn link_program(gl: &Gl) -> Result<WebGlProgram, String> {
    let vs = compile_shader(gl, Gl::VERTEX_SHADER, VERT_SRC)?;
    let fs = match compile_shader(gl, Gl::FRAGMENT_SHADER, FRAG_SRC) {
        Ok(s) => s,
        Err(e) => {
            gl.delete_shader(Some(&vs));
            return Err(e);
        }
    };
    let prog = gl.create_program().ok_or("create_program failed")?;
    gl.attach_shader(&prog, &vs);
    gl.attach_shader(&prog, &fs);
    gl.link_program(&prog);
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));
    if gl
        .get_program_parameter(&prog, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(prog)
    } else {
        let log = gl.get_program_info_log(&prog).unwrap_or_default();
        gl.delete_program(Some(&prog));
        Err(log)
    }
}

fn upload_texture(gl: &Gl, img: &web_sys::HtmlImageElement) -> Option<WebGlTexture> {
    let tex = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
    let _ = gl.tex_image_2d_with_u32_and_u32_and_html_image_element(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        img,
    );
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::REPEAT as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::REPEAT as i32);
    gl.tex_parameteri(
        Gl::TEXTURE_2D,
        Gl::TEXTURE_MIN_FILTER,
        Gl::LINEAR_MIPMAP_LINEAR as i32,
    );
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.generate_mipmap(Gl::TEXTURE_2D);
    gl.bind_texture(Gl::TEXTURE_2D, None);
    Some(tex)
}

fn upload_prim(gl: &Gl, p: &glb_loader::GlbPrimitive) -> Option<GpuPrim> {
    let vao = gl.create_vertex_array()?;
    gl.bind_vertex_array(Some(&vao));

    let vbo = gl.create_buffer()?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
    let v_arr = js_sys::Float32Array::from(p.vertices.as_slice());
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &v_arr, Gl::STATIC_DRAW);

    let ebo = gl.create_buffer()?;
    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&ebo));
    let i_arr = js_sys::Uint32Array::from(p.indices.as_slice());
    gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &i_arr, Gl::STATIC_DRAW);

    let stride = 8 * 4;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_with_i32(1, 3, Gl::FLOAT, false, stride, 3 * 4);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_with_i32(2, 2, Gl::FLOAT, false, stride, 6 * 4);

    gl.bind_vertex_array(None);
    Some(GpuPrim {
        vao,
        vbo,
        ebo,
        index_count: p.indices.len() as i32,
        material_idx: p.material_idx,
    })
}

fn mat4_perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fov_y * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (far + near) * nf,
        -1.0,
        0.0,
        0.0,
        (2.0 * far * near) * nf,
        0.0,
    ]
}

fn mat4_look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 16] {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let norm = |v: [f32; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
        [v[0] / l, v[1] / l, v[2] / l]
    };

    let f = norm(sub(target, eye));
    let s = norm(cross(f, up));
    let u = cross(s, f);
    [
        s[0],
        u[0],
        -f[0],
        0.0,
        s[1],
        u[1],
        -f[1],
        0.0,
        s[2],
        u[2],
        -f[2],
        0.0,
        -dot(s, eye),
        -dot(u, eye),
        dot(f, eye),
        1.0,
    ]
}

fn mat4_translate(t: [f32; 3]) -> [f32; 16] {
    let mut m = mat4_identity();
    m[12] = t[0];
    m[13] = t[1];
    m[14] = t[2];
    m
}

fn mat4_rot_y(a: f32) -> [f32; 16] {
    let (s, c) = a.sin_cos();
    [
        c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn project_to_svg(mvp: [f32; 16], p: [f32; 3]) -> (f32, f32) {
    let x = mvp[0] * p[0] + mvp[4] * p[1] + mvp[8] * p[2] + mvp[12];
    let y = mvp[1] * p[0] + mvp[5] * p[1] + mvp[9] * p[2] + mvp[13];
    let w = (mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15]).max(0.001);
    let nx = (x / w) * 0.5 + 0.5;
    let ny = 0.5 - (y / w) * 0.5;
    (
        (nx * 1000.0).clamp(40.0, 960.0),
        (ny * 562.0).clamp(30.0, 532.0),
    )
}

#[component]
pub fn InteractiveHardware3D(
    model: HardwareModel,
    activity: Signal<f32>,
    #[prop(optional)] boost: Option<Signal<bool>>,
    #[prop(optional)] projected_anchors: Option<RwSignal<[(f32, f32); 4]>>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let (dy, dp, dd) = model.default_camera();
    let orbit = Rc::new(RefCell::new(OrbitState::new(dy, dp, dd)));
    let is_dragging = RwSignal::new(false);
    let has_interacted = RwSignal::new(false);

    let orbit_loop = orbit.clone();
    Effect::new(move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Ok(Some(ctx_obj)) = canvas.get_context("webgl2") else {
            return;
        };
        let Ok(gl) = ctx_obj.dyn_into::<Gl>() else {
            return;
        };
        let Ok(program) = link_program(&gl) else {
            return;
        };

        let alive = Arc::new(AtomicBool::new(true));
        let raf_id: Rc<RefCell<Option<i32>>> = Rc::new(RefCell::new(None));
        let scene_slot: Rc<RefCell<Option<GpuScene>>> = Rc::new(RefCell::new(None));
        let slot: RafSlot = Rc::new(RefCell::new(None));

        let cleanup_box = StoredValue::new_local((
            raf_id.clone(),
            scene_slot.clone(),
            slot.clone(),
            gl.clone(),
            program.clone(),
        ));
        let alive_cleanup = alive.clone();
        on_cleanup(move || {
            alive_cleanup.store(false, Ordering::Relaxed);
            let _ = cleanup_box.try_with_value(|(raf_c, scene_c, slot_c, gl_c, prog_c)| {
                if let Some(id) = raf_c.borrow_mut().take()
                    && let Some(win) = web_sys::window()
                {
                    let _ = win.cancel_animation_frame(id);
                }
                if let Some(sc) = scene_c.borrow_mut().take() {
                    for n in sc.nodes {
                        for p in n.prims {
                            gl_c.delete_vertex_array(Some(&p.vao));
                            gl_c.delete_buffer(Some(&p.vbo));
                            gl_c.delete_buffer(Some(&p.ebo));
                        }
                    }
                    for t in sc.textures.into_iter().flatten() {
                        gl_c.delete_texture(Some(&t));
                    }
                }
                gl_c.delete_program(Some(prog_c));
                *slot_c.borrow_mut() = None;
            });
        });

        let scene_load_slot = scene_slot.clone();
        let gl_loader = gl.clone();
        let alive_loader = alive.clone();
        let url = model.glb_url();

        wasm_bindgen_futures::spawn_local(async move {
            let Ok(parsed) = fetch_glb(url).await else {
                return;
            };
            if !alive_loader.load(Ordering::Relaxed) {
                return;
            }
            let mut textures = Vec::with_capacity(parsed.images.len());
            for img_data in &parsed.images {
                if let Ok(html_img) = decode_image_bytes(&img_data.bytes, &img_data.mime_type).await
                {
                    if !alive_loader.load(Ordering::Relaxed) {
                        for t in textures.into_iter().flatten() {
                            gl_loader.delete_texture(Some(&t));
                        }
                        return;
                    }
                    textures.push(upload_texture(&gl_loader, &html_img));
                } else {
                    textures.push(None);
                }
            }

            let mut nodes = Vec::with_capacity(parsed.draws.len());
            for d in &parsed.draws {
                let mut prims = Vec::with_capacity(d.primitives.len());
                for p in &d.primitives {
                    if let Some(gp) = upload_prim(&gl_loader, p) {
                        prims.push(gp);
                    }
                }
                nodes.push(GpuNode {
                    is_fan: d.is_fan,
                    world_matrix: d.world_matrix,
                    prims,
                });
            }

            if !alive_loader.load(Ordering::Relaxed) {
                for n in nodes {
                    for p in n.prims {
                        gl_loader.delete_vertex_array(Some(&p.vao));
                        gl_loader.delete_buffer(Some(&p.vbo));
                        gl_loader.delete_buffer(Some(&p.ebo));
                    }
                }
                for t in textures.into_iter().flatten() {
                    gl_loader.delete_texture(Some(&t));
                }
                return;
            }

            *scene_load_slot.borrow_mut() = Some(GpuScene {
                nodes,
                materials: parsed.materials.clone(),
                textures,
                center: parsed.center,
            });
        });

        let u_mvp = gl.get_uniform_location(&program, "u_mvp");
        let u_model = gl.get_uniform_location(&program, "u_model");
        let u_cam = gl.get_uniform_location(&program, "u_cam_pos");
        let u_pulse = gl.get_uniform_location(&program, "u_pulse");
        let u_base_color = gl.get_uniform_location(&program, "u_base_color");
        let u_metallic = gl.get_uniform_location(&program, "u_metallic");
        let u_roughness = gl.get_uniform_location(&program, "u_roughness");
        let u_emissive = gl.get_uniform_location(&program, "u_emissive");
        let u_normal_scale = gl.get_uniform_location(&program, "u_normal_scale");
        let u_has_tex = gl.get_uniform_location(&program, "u_has_tex");
        let u_has_norm = gl.get_uniform_location(&program, "u_has_norm");
        let u_has_orm = gl.get_uniform_location(&program, "u_has_orm");
        let u_has_emissive_tex = gl.get_uniform_location(&program, "u_has_emissive_tex");
        let u_tex = gl.get_uniform_location(&program, "u_tex");
        let u_norm_tex = gl.get_uniform_location(&program, "u_norm_tex");
        let u_orm_tex = gl.get_uniform_location(&program, "u_orm_tex");
        let u_emissive_tex = gl.get_uniform_location(&program, "u_emissive_tex");

        let slot_clone = slot.clone();
        let raf_clone = raf_id.clone();
        let fan_angle = Rc::new(RefCell::new(0.0f32));
        let last_ts = Rc::new(RefCell::new(0.0f64));
        let last_projected = Rc::new(RefCell::new([(0.0f32, 0.0f32); 4]));
        let anchors_3d = model.callout_anchors();
        let orbit_ref = orbit_loop.clone();

        let alive_frame = alive.clone();
        *slot.borrow_mut() = Some(Closure::new(move |ts: f64| {
            if !alive_frame.load(Ordering::Relaxed) {
                return;
            }

            let prev = *last_ts.borrow();
            let dt = if prev == 0.0 {
                0.016
            } else {
                ((ts - prev) / 1000.0).clamp(0.004, 0.05) as f32
            };
            *last_ts.borrow_mut() = ts;

            let act = activity.get_untracked().clamp(0.1, 1.0);
            let is_boost = boost.map(|b| b.get_untracked()).unwrap_or(false);
            let fan_speed = if is_boost { 18.0 } else { 3.2 + act * 5.8 };
            *fan_angle.borrow_mut() += dt * fan_speed;
            let fa = *fan_angle.borrow();

            let (rot, dist) = {
                let mut o = orbit_ref.borrow_mut();
                if !o.dragging && !o.user_interacted {
                    let sway = ((ts * 0.00045) as f32).sin() * 0.16;
                    o.target_rot = quat_norm(quat_mul(
                        o.default_rot,
                        quat_axis_angle([0.0, 1.0, 0.0], -sway),
                    ));
                } else if !o.dragging {
                    // Smooth trackball inertia after release
                    if o.vel_x.abs() > 0.02 || o.vel_y.abs() > 0.02 {
                        let step_dx = o.vel_x * dt * 60.0;
                        let step_dy = o.vel_y * dt * 60.0;
                        o.apply_screen_drag(step_dx, step_dy);
                        let decay = (-dt * 7.5).exp();
                        o.vel_x *= decay;
                        o.vel_y *= decay;
                    } else {
                        o.vel_x = 0.0;
                        o.vel_y = 0.0;
                    }
                }
                let lerp = (dt * 12.0).min(1.0);
                o.rot = quat_nlerp(o.rot, o.target_rot, lerp);
                o.dist += (o.target_dist - o.dist) * lerp;
                (o.rot, o.dist)
            };

            let dpr = web_sys::window()
                .map(|w| w.device_pixel_ratio())
                .unwrap_or(1.0)
                .clamp(1.0, 2.0);
            let rect = canvas.get_bounding_client_rect();
            let cw = if rect.width() > 40.0 {
                rect.width()
            } else {
                640.0
            };
            let ch = if rect.height() > 40.0 {
                rect.height()
            } else {
                360.0
            };
            let tw = (cw * dpr).round() as u32;
            let th = (ch * dpr).round() as u32;
            if canvas.width() != tw {
                canvas.set_width(tw);
            }
            if canvas.height() != th {
                canvas.set_height(th);
            }

            gl.viewport(0, 0, tw as i32, th as i32);
            gl.clear_color(0.043, 0.047, 0.063, 1.0);
            gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
            gl.enable(Gl::DEPTH_TEST);
            gl.depth_func(Gl::LEQUAL);

            let aspect = (cw / ch.max(1.0)) as f32;
            let proj = mat4_perspective(36.0f32.to_radians(), aspect, 0.15, 30.0);
            let cam_pos = [0.0, 0.0, dist];
            let view = mat4_look_at(cam_pos, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            let vp = mat4_mul(proj, view);

            let center = scene_slot
                .borrow()
                .as_ref()
                .map(|sc| sc.center)
                .unwrap_or([0.0, 0.0, 0.0]);
            let bob_y = ((ts * 0.0014) as f32).sin() * 0.018;
            let rot_mat = quat_to_mat4(rot);
            let center_shift = mat4_translate([-center[0], -center[1], -center[2]]);
            let root_model = mat4_mul(mat4_translate([0.0, bob_y, 0.0]), mat4_mul(rot_mat, center_shift));
            let root_mvp = mat4_mul(vp, root_model);

            if let (Some(sig), Some(pts)) = (projected_anchors, anchors_3d) {
                let next_pts = [
                    project_to_svg(root_mvp, pts[0]),
                    project_to_svg(root_mvp, pts[1]),
                    project_to_svg(root_mvp, pts[2]),
                    project_to_svg(root_mvp, pts[3]),
                ];
                let mut prev_pts = last_projected.borrow_mut();
                let moved = next_pts.iter().zip(prev_pts.iter()).any(|(a, b)| {
                    (a.0 - b.0).abs() > 0.35 || (a.1 - b.1).abs() > 0.35
                });
                if moved {
                    *prev_pts = next_pts;
                    sig.set(next_pts);
                }
            }

            if let Some(sc) = scene_slot.borrow().as_ref() {
                let pulse = (0.5 + 0.5 * ((ts * 0.0028) as f32).sin()) * (0.45 + act * 0.65);
                gl.use_program(Some(&program));
                gl.uniform3f(u_cam.as_ref(), cam_pos[0], cam_pos[1], cam_pos[2]);
                gl.uniform1f(u_pulse.as_ref(), pulse);
                gl.uniform1i(u_tex.as_ref(), 0);
                gl.uniform1i(u_norm_tex.as_ref(), 1);
                gl.uniform1i(u_orm_tex.as_ref(), 2);
                gl.uniform1i(u_emissive_tex.as_ref(), 3);

                for node in &sc.nodes {
                    // Fan rotors in glTF Y-up local space lie in XZ plane and spin around local +Y
                    let node_local = if node.is_fan {
                        mat4_mul(node.world_matrix, mat4_rot_y(-fa))
                    } else {
                        node.world_matrix
                    };
                    let world_m = mat4_mul(root_model, node_local);
                    let mvp = mat4_mul(vp, world_m);
                    gl.uniform_matrix4fv_with_f32_array(u_model.as_ref(), false, &world_m);
                    gl.uniform_matrix4fv_with_f32_array(u_mvp.as_ref(), false, &mvp);

                    for p in &node.prims {
                        if let Some(m) = p.material_idx.and_then(|i| sc.materials.get(i)) {
                            gl.uniform4f(
                                u_base_color.as_ref(),
                                m.base_color[0],
                                m.base_color[1],
                                m.base_color[2],
                                m.base_color[3],
                            );
                            gl.uniform1f(u_metallic.as_ref(), m.metallic);
                            gl.uniform1f(u_roughness.as_ref(), m.roughness);
                            gl.uniform3f(
                                u_emissive.as_ref(),
                                m.emissive[0],
                                m.emissive[1],
                                m.emissive[2],
                            );
                            gl.uniform1f(u_normal_scale.as_ref(), m.normal_scale);

                            if let Some(i) = m.base_color_image_idx
                                && let Some(Some(t)) = sc.textures.get(i)
                            {
                                gl.active_texture(Gl::TEXTURE0);
                                gl.bind_texture(Gl::TEXTURE_2D, Some(t));
                                gl.uniform1i(u_has_tex.as_ref(), 1);
                            } else {
                                gl.uniform1i(u_has_tex.as_ref(), 0);
                            }

                            if let Some(i) = m.normal_image_idx
                                && let Some(Some(t)) = sc.textures.get(i)
                            {
                                gl.active_texture(Gl::TEXTURE1);
                                gl.bind_texture(Gl::TEXTURE_2D, Some(t));
                                gl.uniform1i(u_has_norm.as_ref(), 1);
                            } else {
                                gl.uniform1i(u_has_norm.as_ref(), 0);
                            }

                            if let Some(i) = m.orm_image_idx
                                && let Some(Some(t)) = sc.textures.get(i)
                            {
                                gl.active_texture(Gl::TEXTURE2);
                                gl.bind_texture(Gl::TEXTURE_2D, Some(t));
                                gl.uniform1i(u_has_orm.as_ref(), 1);
                            } else {
                                gl.uniform1i(u_has_orm.as_ref(), 0);
                            }

                            if let Some(i) = m.emissive_image_idx
                                && let Some(Some(t)) = sc.textures.get(i)
                            {
                                gl.active_texture(Gl::TEXTURE3);
                                gl.bind_texture(Gl::TEXTURE_2D, Some(t));
                                gl.uniform1i(u_has_emissive_tex.as_ref(), 1);
                            } else {
                                gl.uniform1i(u_has_emissive_tex.as_ref(), 0);
                            }
                        } else {
                            gl.uniform4f(u_base_color.as_ref(), 0.16, 0.18, 0.21, 1.0);
                            gl.uniform1f(u_metallic.as_ref(), 0.0);
                            gl.uniform1f(u_roughness.as_ref(), 0.45);
                            gl.uniform3f(u_emissive.as_ref(), 0.0, 0.0, 0.0);
                            gl.uniform1f(u_normal_scale.as_ref(), 1.0);
                            gl.uniform1i(u_has_tex.as_ref(), 0);
                            gl.uniform1i(u_has_norm.as_ref(), 0);
                            gl.uniform1i(u_has_orm.as_ref(), 0);
                            gl.uniform1i(u_has_emissive_tex.as_ref(), 0);
                        }

                        gl.bind_vertex_array(Some(&p.vao));
                        gl.draw_elements_with_i32(
                            Gl::TRIANGLES,
                            p.index_count,
                            Gl::UNSIGNED_INT,
                            0,
                        );
                    }
                }
                gl.bind_vertex_array(None);
            }

            if let Some(win) = web_sys::window()
                && let Some(cb) = slot_clone.borrow().as_ref()
                && let Ok(id) = win.request_animation_frame(cb.as_ref().unchecked_ref())
            {
                *raf_clone.borrow_mut() = Some(id);
            }
        }));

        if let Some(win) = web_sys::window()
            && let Some(cb) = slot.borrow().as_ref()
            && let Ok(id) = win.request_animation_frame(cb.as_ref().unchecked_ref())
        {
            *raf_id.borrow_mut() = Some(id);
        }
    });

    let orbit_down = orbit.clone();
    let on_pointer_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 {
            return;
        }
        ev.prevent_default();
        if let Some(canvas) = canvas_ref.get() {
            let _ = canvas.set_pointer_capture(ev.pointer_id());
        }
        let mut o = orbit_down.borrow_mut();
        o.dragging = true;
        o.user_interacted = true;
        o.vel_x = 0.0;
        o.vel_y = 0.0;
        o.last_x = ev.client_x() as f64;
        o.last_y = ev.client_y() as f64;
        is_dragging.set(true);
        has_interacted.set(true);
    };

    let orbit_move = orbit.clone();
    let on_pointer_move = move |ev: web_sys::PointerEvent| {
        let mut o = orbit_move.borrow_mut();
        if !o.dragging {
            return;
        }
        let dx = (ev.client_x() as f64 - o.last_x) as f32;
        let dy = (ev.client_y() as f64 - o.last_y) as f32;
        o.last_x = ev.client_x() as f64;
        o.last_y = ev.client_y() as f64;
        o.apply_screen_drag(dx, dy);
        o.vel_x = o.vel_x * 0.45 + dx.clamp(-32.0, 32.0) * 0.55;
        o.vel_y = o.vel_y * 0.45 + dy.clamp(-32.0, 32.0) * 0.55;
    };

    let orbit_up = orbit.clone();
    let on_pointer_up = move |ev: web_sys::PointerEvent| {
        if let Some(canvas) = canvas_ref.get() {
            let _ = canvas.release_pointer_capture(ev.pointer_id());
        }
        orbit_up.borrow_mut().dragging = false;
        is_dragging.set(false);
    };

    let orbit_lost = orbit.clone();
    let on_lost_capture = move |_ev: web_sys::PointerEvent| {
        orbit_lost.borrow_mut().dragging = false;
        is_dragging.set(false);
    };

    let orbit_wheel = orbit.clone();
    let on_wheel = move |ev: web_sys::WheelEvent| {
        ev.prevent_default();
        let delta = ev.delta_y() as f32;
        let mut o = orbit_wheel.borrow_mut();
        o.user_interacted = true;
        let factor = if delta > 0.0 { 1.09 } else { 0.91 };
        o.target_dist =
            (o.target_dist * factor).clamp(o.default_dist * 0.42, o.default_dist * 2.15);
        has_interacted.set(true);
    };

    let orbit_dbl = orbit.clone();
    let on_dblclick = move |_| {
        orbit_dbl.borrow_mut().reset();
        has_interacted.set(false);
    };

    let orbit_reset_btn = orbit.clone();
    let on_reset_click = move |ev: web_sys::MouseEvent| {
        ev.stop_propagation();
        orbit_reset_btn.borrow_mut().reset();
        has_interacted.set(false);
    };

    view! {
        <canvas
            node_ref=canvas_ref
            class=move || if is_dragging.get() { "gl3d-canvas grabbing" } else { "gl3d-canvas" }
            on:pointerdown=on_pointer_down
            on:pointermove=on_pointer_move
            on:pointerup=on_pointer_up.clone()
            on:pointercancel=on_pointer_up
            on:lostpointercapture=on_lost_capture
            on:wheel=on_wheel
            on:dblclick=on_dblclick
        ></canvas>
        <button
            class="stage3d-reset-btn mono"
            style:display=move || if has_interacted.get() { "inline-flex" } else { "none" }
            title="Reset 3D camera (or double-click canvas)"
            on:click=on_reset_click
        >
            "↺ Reset View"
        </button>
    }
}

#[component]
pub fn RigOverviewStage(
    cpu_callout: Signal<String>,
    gpu_callout: Signal<String>,
    ram_callout: Signal<String>,
    nvme_callout: Signal<String>,
    activity: Signal<f32>,
    on_select_tab: Callback<NavTab>,
) -> impl IntoView {
    let hovered = RwSignal::new(Option::<NavTab>::None);
    let projected = RwSignal::new([
        (355.0f32, 245.0),
        (520.0, 200.0),
        (630.0, 270.0),
        (645.0, 345.0),
    ]);

    let line_cls = move |tab: NavTab| {
        if hovered.get() == Some(tab) {
            "callout-line active"
        } else {
            "callout-line"
        }
    };
    let dot_cls = move |tab: NavTab| {
        if hovered.get() == Some(tab) {
            "callout-anchor active"
        } else {
            "callout-anchor"
        }
    };

    view! {
        <div class="rig-stage">
            <InteractiveHardware3D
                model=HardwareModel::RigOverview
                activity=activity
                projected_anchors=projected
            />

            <svg
                viewBox="0 0 1000 562"
                preserveAspectRatio="none"
                class="rig-overlay-svg"
                aria-hidden="true"
            >
                {move || {
                    let [(gx, gy), (cx, cy), (rx, ry), (nx, ny)] = projected.get();
                    view! {
                        <polyline points=format!("{gx:.1},{gy:.1} 230,132 185,132") class=move || line_cls(NavTab::Graphics)/>
                        <circle cx=format!("{gx:.1}") cy=format!("{gy:.1}") r="4.5" class=move || dot_cls(NavTab::Graphics)/>

                        <polyline points=format!("{cx:.1},{cy:.1} 675,86 725,86") class=move || line_cls(NavTab::CpuBoard)/>
                        <circle cx=format!("{cx:.1}") cy=format!("{cy:.1}") r="4.5" class=move || dot_cls(NavTab::CpuBoard)/>

                        <polyline points=format!("{rx:.1},{ry:.1} 720,210 765,210") class=move || line_cls(NavTab::Memory)/>
                        <circle cx=format!("{rx:.1}") cy=format!("{ry:.1}") r="4.5" class=move || dot_cls(NavTab::Memory)/>

                        <polyline points=format!("{nx:.1},{ny:.1} 725,446 770,446") class=move || line_cls(NavTab::Storage)/>
                        <circle cx=format!("{nx:.1}") cy=format!("{ny:.1}") r="4.5" class=move || dot_cls(NavTab::Storage)/>
                    }
                }}
            </svg>

            <button
                class="rig-callout callout-gpu mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Graphics))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Graphics)
            >
                <span class="callout-pip"></span>
                <span>{move || gpu_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-cpu mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::CpuBoard))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::CpuBoard)
            >
                <span class="callout-pip"></span>
                <span>{move || cpu_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-ram mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Memory))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Memory)
            >
                <span class="callout-pip"></span>
                <span>{move || ram_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-nvme mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Storage))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Storage)
            >
                <span class="callout-pip"></span>
                <span>{move || nvme_callout.get()}</span>
            </button>
        </div>
    }
}

#[component]
pub fn HardwareHeroStage(
    model: HardwareModel,
    activity: Signal<f32>,
    #[prop(optional)] boost: Option<Signal<bool>>,
) -> impl IntoView {
    view! {
        <div class="hero-stage-viewport">
            {match boost {
                Some(b) => view! {
                    <InteractiveHardware3D model=model activity=activity boost=b/>
                }.into_any(),
                None => view! {
                    <InteractiveHardware3D model=model activity=activity/>
                }.into_any(),
            }}
        </div>
    }
}

#[component]
pub fn StudioArcGauge(
    pct: f32,
    value_text: String,
    #[prop(default = "")] unit: &'static str,
    subtitle: String,
    #[prop(default = "var(--accent)")] color: &'static str,
    #[prop(default = 160)] size: u32,
) -> impl IntoView {
    let clamped = pct.clamp(0.0, 100.0) as f64;
    let cx = 100.0f64;
    let cy = 100.0f64;
    let r = 74.0f64;
    let circ = 2.0 * std::f64::consts::PI * r;
    let sweep_frac = 0.84;
    let track_len = circ * sweep_frac;
    let active_len = track_len * (clamped / 100.0);

    let polar = |radius: f64, deg: f64| -> (f64, f64) {
        let rad = deg.to_radians();
        (cx + radius * rad.cos(), cy + radius * rad.sin())
    };

    let ticks: Vec<(f64, f64, f64, f64)> = (0..48)
        .map(|i| {
            let deg = -90.0 + (i as f64) * (360.0 / 48.0);
            let (x1, y1) = polar(84.0, deg);
            let (x2, y2) = polar(89.5, deg);
            (x1, y1, x2, y2)
        })
        .collect();

    view! {
        <div class="studio-dial-wrap" style=format!("width: {size}px; height: {size}px;")>
            <svg viewBox="0 0 200 200" class="studio-dial-svg" aria-hidden="true">
                <g stroke="var(--tick-off)" stroke-width="1.1" stroke-linecap="round">
                    {ticks.into_iter().map(|(x1, y1, x2, y2)| view! {
                        <line x1=format!("{x1:.1}") y1=format!("{y1:.1}") x2=format!("{x2:.1}") y2=format!("{y2:.1}")/>
                    }).collect_view()}
                </g>
                <circle
                    cx="100" cy="100" r="74"
                    fill="none"
                    stroke="var(--ring-track)"
                    stroke-width="9"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{track_len:.2} {circ:.2}")
                    transform="rotate(-90 100 100)"
                />
                <circle
                    cx="100" cy="100" r="74"
                    fill="none"
                    stroke=color
                    stroke-width="9"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{active_len:.2} {circ:.2}")
                    transform="rotate(-90 100 100)"
                    class="studio-dial-arc"
                />
            </svg>
            <div class="studio-dial-center">
                <div class="studio-dial-val-row">
                    <span class="studio-dial-val mono">{value_text}</span>
                    {(!unit.is_empty()).then(|| view! {
                        <span class="studio-dial-unit mono">{unit}</span>
                    })}
                </div>
                <span class="studio-dial-sub">{subtitle}</span>
            </div>
        </div>
    }
}
