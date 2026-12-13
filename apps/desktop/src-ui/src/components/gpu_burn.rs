#![allow(dead_code)]

use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{
    WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlShader, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

const VERT_SRC: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec2 a_pos;
out vec2 v_uv;

void main() {
    v_uv = a_pos * 0.5 + 0.5;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;

uniform float u_time;
uniform vec2 u_res;
uniform int u_steps;

out vec4 frag_color;

const float PI = 3.14159265359;

mat2 rot2(float a) {
    float s = sin(a);
    float c = cos(a);
    return mat2(c, -s, s, c);
}

// Orthonormal 3D rotation matrix for multi-octave FBM domain decorrelation
const mat3 FBM_ROT = mat3(
     0.00,  0.80,  0.60,
    -0.80,  0.36, -0.48,
    -0.60, -0.48,  0.64
);

float hash3(vec3 p) {
    p = fract(p * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
    vec3 i = floor(x);
    vec3 f = fract(x);
    vec3 u = f * f * (3.0 - 2.0 * f);

    float n000 = hash3(i + vec3(0.0, 0.0, 0.0));
    float n100 = hash3(i + vec3(1.0, 0.0, 0.0));
    float n010 = hash3(i + vec3(0.0, 1.0, 0.0));
    float n110 = hash3(i + vec3(1.0, 1.0, 0.0));
    float n001 = hash3(i + vec3(0.0, 0.0, 1.0));
    float n101 = hash3(i + vec3(1.0, 0.0, 1.0));
    float n011 = hash3(i + vec3(0.0, 1.0, 1.0));
    float n111 = hash3(i + vec3(1.0, 1.0, 1.0));

    float nx00 = mix(n000, n100, u.x);
    float nx10 = mix(n010, n110, u.x);
    float nx01 = mix(n001, n101, u.x);
    float nx11 = mix(n011, n111, u.x);

    float nxy0 = mix(nx00, nx10, u.y);
    float nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

// 5-octave 3D Fractional Brownian Motion for molten plasma & obsidian crust
float fbm3(vec3 p) {
    float v = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 5; i++) {
        v += amp * noise3(p);
        p = FBM_ROT * p * 2.04 + vec3(1.7, 9.2, 4.3);
        amp *= 0.5;
    }
    return v;
}

// Procedural braided 3-strand molten torus knot with FBM volcanic surface displacement
vec2 map_scene(vec3 p, float t) {
    vec3 q = p;
    q.xz *= rot2(t * 0.42);
    q.xy *= rot2(t * 0.27);

    // Toroidal coordinates around major radius R = 1.28
    float phi = atan(q.z, q.x);
    vec2 cp = vec2(length(q.xz) - 1.28, q.y);

    // Twist cross-section by 3/2 * phi + animated torque to form a braided torus knot
    cp *= rot2(phi * 1.5 + t * 0.55);

    // 3-fold rotational symmetry in the twisted tube cross-section
    float sec_a = atan(cp.y, cp.x);
    float sector = 2.0 * PI / 3.0;
    float local_a = mod(sec_a + sector * 0.5, sector) - sector * 0.5;
    float rad = length(cp);
    vec2 braid = vec2(cos(local_a), sin(local_a)) * rad - vec2(0.32, 0.0);

    float fbm_val = fbm3(q * 2.15 + vec3(0.0, t * 0.45, -t * 0.32));
    float vein = smoothstep(0.42, 0.72, fbm_val);

    float tube_r = 0.21 + 0.055 * sin(phi * 3.0 - t * 2.1) + (fbm_val - 0.5) * 0.14;
    float d_knot = (length(braid) - tube_r) * 0.62;

    // Inner incandescent core sphere pulsing at the center
    float pulse = 0.34 + 0.045 * sin(t * 3.2);
    float d_core = length(q) - pulse - (fbm_val - 0.5) * 0.08;

    float d = min(d_knot, d_core);
    float mat_heat = d_core < d_knot ? 1.0 : vein;
    return vec2(d, mat_heat);
}

vec3 calc_normal(vec3 p, float t) {
    const float eps = 0.0022;
    const vec2 k = vec2(1.0, -1.0);
    return normalize(
        k.xyy * map_scene(p + k.xyy * eps, t).x +
        k.yyx * map_scene(p + k.yyx * eps, t).x +
        k.yxy * map_scene(p + k.yxy * eps, t).x +
        k.xxx * map_scene(p + k.xxx * eps, t).x
    );
}

float calc_ao(vec3 p, vec3 n, float t) {
    float occ = 0.0;
    float sca = 1.0;
    for (int i = 1; i <= 4; i++) {
        float h = 0.055 * float(i);
        float d = map_scene(p + n * h, t).x;
        occ += (h - d) * sca;
        sca *= 0.65;
    }
    return clamp(1.0 - 2.4 * occ, 0.05, 1.0);
}

vec3 aces_tonemap(vec3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

void main() {
    vec2 frag = gl_FragCoord.xy;
    vec2 uv = (frag - 0.5 * u_res) / max(u_res.y, 1.0);

    float t = u_time;

    // Slow studio camera orbit
    float cam_a = t * 0.18;
    vec3 ro = vec3(sin(cam_a) * 4.15, 0.55 * sin(t * 0.25), cos(cam_a) * 4.15);
    vec3 ta = vec3(0.0, 0.0, 0.0);
    vec3 ww = normalize(ta - ro);
    vec3 uu = normalize(cross(ww, vec3(0.0, 1.0, 0.0)));
    vec3 vv = cross(uu, ww);
    vec3 rd = normalize(uv.x * uu + uv.y * vv + 1.55 * ww);

    // Raymarching + Volumetric FBM Molten Plasma Accumulation
    float dist_traveled = 0.0;
    float hit_heat = 0.0;
    bool hit = false;
    vec3 vol_glow = vec3(0.0);

    for (int i = 0; i < 128; i++) {
        if (i >= u_steps) {
            break;
        }
        vec3 p = ro + rd * dist_traveled;
        vec2 res = map_scene(p, t);
        float d = res.x;

        // Volumetric copper-plasma halo around high-energy regions
        float prox = exp(-abs(d) * 5.8);
        float vol_noise = noise3(p * 3.1 + vec3(t * 0.7, -t * 0.5, t * 0.4));
        vec3 plasma_col = mix(vec3(0.92, 0.34, 0.10), vec3(1.0, 0.76, 0.38), vol_noise);
        vol_glow += plasma_col * prox * (0.024 + 0.032 * res.y);

        if (d < 0.0025) {
            hit = true;
            hit_heat = res.y;
            break;
        }
        dist_traveled += max(d * 0.72, 0.012);
        if (dist_traveled > 11.5) {
            break;
        }
    }

    // Obsidian studio backdrop with subtle warm radial ember bloom
    float radial = length(uv);
    vec3 col = mix(vec3(0.055, 0.035, 0.028), vec3(0.012, 0.014, 0.020), smoothstep(0.0, 1.15, radial));

    if (hit) {
        vec3 pos = ro + rd * dist_traveled;
        vec3 N = calc_normal(pos, t);
        vec3 V = -rd;
        float ao = calc_ao(pos, N, t);

        // High-frequency surface micro-veins
        float micro = fbm3(pos * 5.4 - vec3(t * 0.35, 0.0, t * 0.25));
        float fissure = smoothstep(0.50, 0.78, hit_heat * 0.75 + micro * 0.45);

        // Anodized dark obsidian shell + brushed copper bevel highlights
        vec3 obsidian = vec3(0.032, 0.036, 0.048);
        vec3 copper_metal = vec3(0.91, 0.40, 0.17);
        vec3 albedo = mix(obsidian, copper_metal, fissure * 0.45);

        // 3-point studio lighting
        vec3 L1 = normalize(vec3(-2.6, 3.8, 3.2));
        vec3 L2 = normalize(vec3(3.4, -1.6, -2.8));
        vec3 L3 = normalize(vec3(0.4, 2.2, -3.5));

        vec3 H1 = normalize(L1 + V);
        vec3 H2 = normalize(L2 + V);
        float diff1 = max(dot(N, L1), 0.0);
        float diff2 = max(dot(N, L2), 0.0);
        float diff3 = max(dot(N, L3), 0.0);

        float spec1 = pow(max(dot(N, H1), 0.0), 42.0);
        float spec2 = pow(max(dot(N, H2), 0.0), 22.0);
        float fresnel = pow(clamp(1.0 - max(dot(N, V), 0.0), 0.0, 1.0), 4.0);

        vec3 lit = albedo * (vec3(0.14, 0.16, 0.21) + diff1 * vec3(1.15, 1.18, 1.28)
            + diff2 * vec3(1.45, 0.62, 0.24) + diff3 * vec3(0.45, 0.58, 0.82));
        lit += vec3(0.95, 0.98, 1.05) * spec1 * 0.85;
        lit += vec3(1.00, 0.52, 0.22) * spec2 * 1.10;
        lit += vec3(0.96, 0.44, 0.18) * fresnel * 0.95;
        lit *= ao;

        // Incandescent molten copper fissures & pulsing core emission
        vec3 ember = mix(vec3(0.91, 0.28, 0.05), vec3(1.0, 0.82, 0.45), fissure);
        lit += ember * pow(fissure, 2.2) * 2.85;

        // Subtle atmospheric depth fog into obsidian studio
        float fog = exp(-0.022 * dist_traveled * dist_traveled);
        col = mix(col, lit, fog);
    }

    // Add volumetric plasma glow + soft vignette
    col += vol_glow * 0.55;
    col *= smoothstep(1.35, 0.35, radial * 0.85);

    col = aces_tonemap(col * 1.12);
    col = pow(clamp(col, 0.0, 1.0), vec3(1.0 / 2.2));
    frag_color = vec4(col, 1.0);
}
"#;

const QUAD_VERTS: [f32; 12] = [
    -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0,
];

struct BurnGlResources {
    gl: Gl,
    program: WebGlProgram,
    vao: WebGlVertexArrayObject,
    vbo: WebGlBuffer,
    u_time: Option<WebGlUniformLocation>,
    u_res: Option<WebGlUniformLocation>,
    u_steps: Option<WebGlUniformLocation>,
}

impl BurnGlResources {
    fn dispose(self) {
        self.gl.bind_vertex_array(None);
        self.gl.use_program(None);
        self.gl.delete_vertex_array(Some(&self.vao));
        self.gl.delete_buffer(Some(&self.vbo));
        self.gl.delete_program(Some(&self.program));
    }
}

fn compile_shader(gl: &Gl, kind: u32, src: &str) -> Result<WebGlShader, String> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| "create_shader failed".to_string())?;
    gl.shader_source(&shader, src);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        let log = gl.get_shader_info_log(&shader).unwrap_or_default();
        gl.delete_shader(Some(&shader));
        Err(log)
    }
}

fn init_gl_resources(canvas: &web_sys::HtmlCanvasElement) -> Option<BurnGlResources> {
    let ctx_obj = canvas.get_context("webgl2").ok()??;
    let gl = ctx_obj.dyn_into::<Gl>().ok()?;

    let vs = compile_shader(&gl, Gl::VERTEX_SHADER, VERT_SRC).ok()?;
    let fs = match compile_shader(&gl, Gl::FRAGMENT_SHADER, FRAG_SRC) {
        Ok(s) => s,
        Err(_) => {
            gl.delete_shader(Some(&vs));
            return None;
        }
    };

    let program = gl.create_program()?;
    gl.attach_shader(&program, &vs);
    gl.attach_shader(&program, &fs);
    gl.link_program(&program);
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));

    if !gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        gl.delete_program(Some(&program));
        return None;
    }

    let vao = gl.create_vertex_array()?;
    let vbo = gl.create_buffer()?;

    gl.bind_vertex_array(Some(&vao));
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
    // Safe upload under #![forbid(unsafe_code)] — Float32Array::from copies without unsafe views.
    let verts = js_sys::Float32Array::from(&QUAD_VERTS[..]);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &verts, Gl::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);
    gl.bind_vertex_array(None);
    gl.bind_buffer(Gl::ARRAY_BUFFER, None);

    let u_time = gl.get_uniform_location(&program, "u_time");
    let u_res = gl.get_uniform_location(&program, "u_res");
    let u_steps = gl.get_uniform_location(&program, "u_steps");

    // Paint initial idle obsidian backdrop
    gl.clear_color(0.043, 0.047, 0.063, 1.0);
    gl.clear(Gl::COLOR_BUFFER_BIT);

    Some(BurnGlResources {
        gl,
        program,
        vao,
        vbo,
        u_time,
        u_res,
        u_steps,
    })
}

#[derive(Default)]
struct BurnRuntime {
    gl: Option<BurnGlResources>,
    raf_id: Option<i32>,
    raf_slot: Option<Closure<dyn FnMut(f64)>>,
    start_ts: Option<f64>,
}

impl BurnRuntime {
    fn stop_raf(&mut self) {
        if let Some(id) = self.raf_id.take()
            && let Some(win) = web_sys::window()
        {
            let _ = win.cancel_animation_frame(id);
        }
        self.raf_slot = None;
    }

    fn cleanup(&mut self) {
        self.stop_raf();
        if let Some(res) = self.gl.take() {
            res.dispose();
        }
    }
}

impl Drop for BurnRuntime {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// Real WebGL2 GPU Shader Stress & PCIe Wake Engine.
///
/// Renders a procedural raymarched molten copper / obsidian torus knot with multi-octave 3D FBM
/// volumetric shading at full canvas DPR. Pauses with 0% GPU usage whenever `active` is `false`.
#[component]
pub fn GpuStressCanvas(
    active: Signal<bool>,
    intensity: RwSignal<u32>,
    fps_out: RwSignal<f32>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let runtime = StoredValue::new_local(Rc::new(RefCell::new(BurnRuntime::default())));

    // Clean up pending RAF loop and WebGL2 resources immediately when the component unmounts
    on_cleanup(move || {
        let _ = runtime.try_with_value(|rt| {
            rt.borrow_mut().cleanup();
        });
    });

    // Lazily initialize WebGL2 context when canvas mounts, then drive RAF strictly when active
    Effect::new(move |_| {
        let is_active = active.get();
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(rt_rc) = runtime.try_get_value() else {
            return;
        };

        {
            let mut rt = rt_rc.borrow_mut();
            if rt.gl.is_none() {
                rt.gl = init_gl_resources(&canvas);
            }

            if !is_active {
                rt.stop_raf();
                fps_out.set(0.0);
                if let Some(res) = rt.gl.as_ref() {
                    res.gl.clear_color(0.043, 0.047, 0.063, 1.0);
                    res.gl.clear(Gl::COLOR_BUFFER_BIT);
                }
                return;
            }

            // Already running a RAF loop
            if rt.raf_slot.is_some() {
                return;
            }
        }

        let rt_frame = rt_rc.clone();
        let fps_window_start = Rc::new(RefCell::new(0.0f64));
        let fps_frame_count = Rc::new(RefCell::new(0u32));
        let smoothed_fps = Rc::new(RefCell::new(0.0f32));

        let cb = Closure::new(move |ts: f64| {
            if !active.get_untracked() {
                rt_frame.borrow_mut().raf_id = None;
                fps_out.set(0.0);
                return;
            }

            // Resize canvas to full device pixel ratio
            let dpr = web_sys::window()
                .map(|w| w.device_pixel_ratio())
                .unwrap_or(1.0)
                .clamp(1.0, 3.0);
            let rect = canvas.get_bounding_client_rect();
            let css_w = if rect.width() > 32.0 {
                rect.width()
            } else {
                480.0
            };
            let css_h = if rect.height() > 32.0 {
                rect.height()
            } else {
                220.0
            };
            let tw = (css_w * dpr).round() as u32;
            let th = (css_h * dpr).round() as u32;
            if canvas.width() != tw {
                canvas.set_width(tw);
            }
            if canvas.height() != th {
                canvas.set_height(th);
            }

            let level = intensity.get_untracked();
            let steps: i32 = match level {
                1 => 32,
                2 => 68,
                _ => 112,
            };
            let passes: u32 = if level >= 3 { 2 } else { 1 };

            {
                let mut rt = rt_frame.borrow_mut();
                let t0 = *rt.start_ts.get_or_insert(ts);
                let elapsed_s = ((ts - t0) * 0.001) as f32;

                if let Some(res) = rt.gl.as_ref() {
                    let gl = &res.gl;
                    gl.viewport(0, 0, tw as i32, th as i32);
                    gl.use_program(Some(&res.program));
                    gl.bind_vertex_array(Some(&res.vao));
                    gl.uniform2f(res.u_res.as_ref(), tw as f32, th as f32);
                    gl.uniform1i(res.u_steps.as_ref(), steps);

                    // Pass 0: full opaque raymarch
                    gl.disable(Gl::BLEND);
                    gl.uniform1f(res.u_time.as_ref(), elapsed_s);
                    gl.draw_arrays(Gl::TRIANGLES, 0, 6);

                    // Pass 1 (Extreme Burn): 50% constant-alpha temporal blend forces full 2x shader
                    // execution on modern GPUs without driver overdraw elimination while waking PCIe x16.
                    if passes >= 2 {
                        gl.enable(Gl::BLEND);
                        gl.blend_color(0.0, 0.0, 0.0, 0.5);
                        gl.blend_func(Gl::CONSTANT_ALPHA, Gl::ONE_MINUS_CONSTANT_ALPHA);
                        gl.uniform1f(res.u_time.as_ref(), elapsed_s + 0.004);
                        gl.draw_arrays(Gl::TRIANGLES, 0, 6);
                        gl.disable(Gl::BLEND);
                    }

                    gl.bind_vertex_array(None);
                }
            }

            // Smooth FPS update every ~350ms
            {
                let mut count = fps_frame_count.borrow_mut();
                *count += 1;
                let mut win_start = fps_window_start.borrow_mut();
                if *win_start == 0.0 {
                    *win_start = ts;
                } else {
                    let dt_ms = ts - *win_start;
                    if dt_ms >= 350.0 {
                        let inst = (*count as f64 * 1000.0 / dt_ms) as f32;
                        let mut prev = smoothed_fps.borrow_mut();
                        let next = if *prev <= 0.1 {
                            inst
                        } else {
                            *prev * 0.35 + inst * 0.65
                        };
                        *prev = next;
                        fps_out.set(next);
                        *count = 0;
                        *win_start = ts;
                    }
                }
            }

            let mut rt = rt_frame.borrow_mut();
            if let Some(win) = web_sys::window()
                && let Some(f) = rt.raf_slot.as_ref()
                && let Ok(next_id) = win.request_animation_frame(f.as_ref().unchecked_ref())
            {
                rt.raf_id = Some(next_id);
            }
        });

        let mut rt = rt_rc.borrow_mut();
        if let Some(win) = web_sys::window()
            && let Ok(first_id) = win.request_animation_frame(cb.as_ref().unchecked_ref())
        {
            rt.raf_id = Some(first_id);
            rt.raf_slot = Some(cb);
        }
    });

    view! {
        <canvas node_ref=canvas_ref class="gpu-burn-canvas"></canvas>
    }
}
