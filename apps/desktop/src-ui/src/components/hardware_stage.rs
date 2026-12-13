use crate::components::hardware_meshes::{HardwareModel, build_scene};
use crate::state::NavTab;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{WebGl2RenderingContext as Gl, WebGlProgram, WebGlShader};

type RafSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

const VERT_SRC: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec3 a_col;
layout(location = 3) in vec3 a_mat; // x=metallic, y=roughness, z=emissive

uniform mat4 u_mvp;
uniform mat4 u_model;

out vec3 v_world_pos;
out vec3 v_normal;
out vec3 v_col;
out vec3 v_mat;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    v_normal = normalize(mat3(u_model) * a_norm);
    v_col = a_col;
    v_mat = a_mat;
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

const FRAG_SRC: &str = r#"#version 300 es
precision highp float;

in vec3 v_world_pos;
in vec3 v_normal;
in vec3 v_col;
in vec3 v_mat;

uniform vec3 u_cam_pos;
uniform float u_pulse;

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

void main() {
    vec3 N = normalize(v_normal);
    if (!gl_FrontFacing) N = -N;
    vec3 V = normalize(u_cam_pos - v_world_pos);

    // Subtle procedural brushed-aluminum grain on metallic surfaces
    float brush = sin(v_world_pos.x * 160.0 + v_world_pos.z * 24.0) * 0.025;
    vec3 albedo = clamp(v_col + vec3(brush * v_mat.x), 0.0, 1.0);
    float metallic = v_mat.x;
    float roughness = clamp(v_mat.y + brush * 0.15, 0.08, 0.95);
    float emissive = v_mat.z;

    vec3 F0 = mix(vec3(0.04), albedo, metallic);

    // 3-point dark photo studio lighting
    vec3 Lo = vec3(0.0);
    Lo += eval_light(normalize(vec3(-2.6, 4.2, 3.4)), vec3(3.1, 3.2, 3.45), N, V, albedo, metallic, roughness, F0);
    Lo += eval_light(normalize(vec3(3.8, 2.0, -2.5)), vec3(2.8, 1.25, 0.62), N, V, albedo, metallic, roughness, F0);
    Lo += eval_light(normalize(vec3(-3.0, -1.6, -2.2)), vec3(0.75, 1.05, 1.45), N, V, albedo, metallic, roughness, F0);

    // Studio softbox environment reflection
    vec3 R = reflect(-V, N);
    float sky = smoothstep(-0.25, 0.85, R.y);
    vec3 env_col = mix(vec3(0.05, 0.055, 0.075), vec3(0.28, 0.31, 0.38), sky);
    float rim_band = pow(clamp(1.0 - abs(R.y), 0.0, 1.0), 6.0);
    env_col += vec3(0.32, 0.16, 0.09) * rim_band * 0.65;

    float ndv = max(dot(N, V), 0.0);
    vec3 F_env = fresnel_schlick(ndv, F0);
    vec3 ambient = (1.0 - metallic) * albedo * mix(vec3(0.07), vec3(0.18), N.y * 0.5 + 0.5)
                 + F_env * env_col * (1.15 - roughness * 0.75);

    vec3 color = ambient + Lo;

    // Live breathing emissive glow (copper LEDs, silicon core tiles, battery strip)
    if (emissive > 0.01) {
        color += albedo * emissive * (1.35 + u_pulse * 0.85);
    }

    // ACES Filmic tone mapping + sRGB gamma
    color = (color * (2.51 * color + 0.03)) / (color * (2.43 * color + 0.59) + 0.14);
    color = pow(clamp(color, 0.0, 1.0), vec3(1.0 / 2.2));
    frag_color = vec4(color, 1.0);
}
"#;

#[derive(Clone, Copy)]
struct OrbitState {
    yaw: f32,
    pitch: f32,
    dist: f32,
    target_yaw: f32,
    target_pitch: f32,
    target_dist: f32,
    default_yaw: f32,
    default_pitch: f32,
    default_dist: f32,
    dragging: bool,
    last_x: f64,
    last_y: f64,
    user_interacted: bool,
}

impl OrbitState {
    fn new(yaw: f32, pitch: f32, dist: f32) -> Self {
        Self {
            yaw,
            pitch,
            dist,
            target_yaw: yaw,
            target_pitch: pitch,
            target_dist: dist,
            default_yaw: yaw,
            default_pitch: pitch,
            default_dist: dist,
            dragging: false,
            last_x: 0.0,
            last_y: 0.0,
            user_interacted: false,
        }
    }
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
    let fs = compile_shader(gl, Gl::FRAGMENT_SHADER, FRAG_SRC)?;
    let prog = gl.create_program().ok_or("create_program failed")?;
    gl.attach_shader(&prog, &vs);
    gl.attach_shader(&prog, &fs);
    gl.link_program(&prog);
    if gl
        .get_program_parameter(&prog, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(prog)
    } else {
        Err(gl.get_program_info_log(&prog).unwrap_or_default())
    }
}

fn upload_mesh(
    gl: &Gl,
    data: &[f32],
) -> Option<(web_sys::WebGlVertexArrayObject, web_sys::WebGlBuffer, i32)> {
    let vao = gl.create_vertex_array()?;
    gl.bind_vertex_array(Some(&vao));
    let vbo = gl.create_buffer()?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
    let view = js_sys::Float32Array::from(data);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STATIC_DRAW);

    let stride = 12 * 4;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_with_i32(1, 3, Gl::FLOAT, false, stride, 3 * 4);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_with_i32(2, 3, Gl::FLOAT, false, stride, 6 * 4);
    gl.enable_vertex_attrib_array(3);
    gl.vertex_attrib_pointer_with_i32(3, 3, Gl::FLOAT, false, stride, 9 * 4);

    gl.bind_vertex_array(None);
    Some((vao, vbo, (data.len() / 12) as i32))
}

// Column-major 4x4 matrix math
fn mat4_identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn mat4_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = a[r] * b[c * 4]
                + a[4 + r] * b[c * 4 + 1]
                + a[8 + r] * b[c * 4 + 2]
                + a[12 + r] * b[c * 4 + 3];
        }
    }
    out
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

fn mat4_rot_z(a: f32) -> [f32; 16] {
    let (s, c) = a.sin_cos();
    [
        c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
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

/// Interactive 3D WebGL2 PBR Hardware Viewport:
/// Drag to freely orbit 360°, scroll wheel to zoom in/out, double-click to reset.
#[component]
pub fn InteractiveHardware3D(
    model: HardwareModel,
    activity: Signal<f32>,
    #[prop(optional)] boost: Option<Signal<bool>>,
    #[prop(optional)] projected_anchors: Option<RwSignal<[(f32, f32); 4]>>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let scene = build_scene(model);
    let orbit = Rc::new(RefCell::new(OrbitState::new(
        scene.default_yaw,
        scene.default_pitch,
        scene.default_dist,
    )));
    let is_dragging = RwSignal::new(false);

    // Keep scene data in RefCell for Effect init
    let scene_holder = Rc::new(RefCell::new(Some(scene)));

    let orbit_loop = orbit.clone();
    let scene_init = scene_holder.clone();
    Effect::new(move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(scene_data) = scene_init.borrow_mut().take() else {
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

        let Some((body_vao, body_vbo, body_count)) = upload_mesh(&gl, &scene_data.body.data) else {
            return;
        };

        let mut fan_vaos: Vec<(
            [f32; 3],
            web_sys::WebGlVertexArrayObject,
            web_sys::WebGlBuffer,
            i32,
        )> = Vec::new();
        for (pos, mesh) in scene_data.fans {
            if let Some((vao, vbo, count)) = upload_mesh(&gl, &mesh.data) {
                fan_vaos.push((pos, vao, vbo, count));
            }
        }

        let u_mvp = gl.get_uniform_location(&program, "u_mvp");
        let u_model = gl.get_uniform_location(&program, "u_model");
        let u_cam = gl.get_uniform_location(&program, "u_cam_pos");
        let u_pulse = gl.get_uniform_location(&program, "u_pulse");

        let alive = Arc::new(AtomicBool::new(true));
        let alive_cleanup = alive.clone();
        on_cleanup(move || {
            alive_cleanup.store(false, Ordering::Relaxed);
        });

        let slot: RafSlot = Rc::new(RefCell::new(None));
        let slot_clone = slot.clone();
        let fan_angle = Rc::new(RefCell::new(0.0f32));
        let last_ts = Rc::new(RefCell::new(0.0f64));
        let anchors_3d = scene_data.callout_anchors;
        let orbit_ref = orbit_loop.clone();

        let alive_frame = alive.clone();
        *slot.borrow_mut() = Some(Closure::new(move |ts: f64| {
            if !alive_frame.load(Ordering::Relaxed) {
                gl.delete_vertex_array(Some(&body_vao));
                gl.delete_buffer(Some(&body_vbo));
                for (_, vao, vbo, _) in &fan_vaos {
                    gl.delete_vertex_array(Some(vao));
                    gl.delete_buffer(Some(vbo));
                }
                gl.delete_program(Some(&program));
                *slot_clone.borrow_mut() = None;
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

            // Smooth spring-damped orbit + gentle idle turntable motion
            let (yaw, pitch, dist) = {
                let mut o = orbit_ref.borrow_mut();
                if !o.dragging && !o.user_interacted {
                    o.target_yaw = o.default_yaw + ((ts * 0.00045) as f32).sin() * 0.16;
                }
                let lerp = (dt * 9.5).min(1.0);
                o.yaw += (o.target_yaw - o.yaw) * lerp;
                o.pitch += (o.target_pitch - o.pitch) * lerp;
                o.dist += (o.target_dist - o.dist) * lerp;
                (o.yaw, o.pitch, o.dist)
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
            gl.clear_color(0.043, 0.047, 0.063, 1.0); // exact #0B0C10
            gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
            gl.enable(Gl::DEPTH_TEST);
            gl.depth_func(Gl::LEQUAL);

            let aspect = (cw / ch.max(1.0)) as f32;
            let proj = mat4_perspective(36.0f32.to_radians(), aspect, 0.1, 40.0);
            let cam_pos = [
                dist * pitch.cos() * yaw.sin(),
                dist * pitch.sin(),
                dist * pitch.cos() * yaw.cos(),
            ];
            let view = mat4_look_at(cam_pos, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            let vp = mat4_mul(proj, view);

            // Subtle live levitation bob
            let bob_y = ((ts * 0.0014) as f32).sin() * 0.025;
            let root_model = mat4_translate([0.0, bob_y, 0.0]);
            let body_mvp = mat4_mul(vp, root_model);

            // Project 3D callout anchors to SVG overlay if present
            if let (Some(sig), Some(pts)) = (projected_anchors, anchors_3d) {
                let p0 = project_to_svg(body_mvp, pts[0]);
                let p1 = project_to_svg(body_mvp, pts[1]);
                let p2 = project_to_svg(body_mvp, pts[2]);
                let p3 = project_to_svg(body_mvp, pts[3]);
                sig.set([p0, p1, p2, p3]);
            }

            let pulse = (0.5 + 0.5 * ((ts * 0.0028) as f32).sin()) * (0.45 + act * 0.65);

            gl.use_program(Some(&program));
            gl.uniform3f(u_cam.as_ref(), cam_pos[0], cam_pos[1], cam_pos[2]);
            gl.uniform1f(u_pulse.as_ref(), pulse);

            // Draw main hardware body
            gl.uniform_matrix4fv_with_f32_array(u_model.as_ref(), false, &root_model);
            gl.uniform_matrix4fv_with_f32_array(u_mvp.as_ref(), false, &body_mvp);
            gl.bind_vertex_array(Some(&body_vao));
            gl.draw_arrays(Gl::TRIANGLES, 0, body_count);

            // Draw independently spinning 3D GPU fans
            for (pos, vao, _, count) in &fan_vaos {
                let fan_local = mat4_mul(mat4_translate(*pos), mat4_rot_z(-fa));
                let fan_model = mat4_mul(root_model, fan_local);
                let fan_mvp = mat4_mul(vp, fan_model);
                gl.uniform_matrix4fv_with_f32_array(u_model.as_ref(), false, &fan_model);
                gl.uniform_matrix4fv_with_f32_array(u_mvp.as_ref(), false, &fan_mvp);
                gl.bind_vertex_array(Some(vao));
                gl.draw_arrays(Gl::TRIANGLES, 0, *count);
            }

            gl.bind_vertex_array(None);

            if let Some(win) = web_sys::window()
                && let Some(cb) = slot_clone.borrow().as_ref()
            {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }));

        if let Some(win) = web_sys::window()
            && let Some(cb) = slot.borrow().as_ref()
        {
            let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
        }
    });

    let orbit_down = orbit.clone();
    let on_pointer_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 {
            return;
        }
        if let Some(canvas) = canvas_ref.get() {
            let _ = canvas.set_pointer_capture(ev.pointer_id());
        }
        let mut o = orbit_down.borrow_mut();
        o.dragging = true;
        o.user_interacted = true;
        o.last_x = ev.client_x() as f64;
        o.last_y = ev.client_y() as f64;
        is_dragging.set(true);
    };

    let orbit_move = orbit.clone();
    let on_pointer_move = move |ev: web_sys::PointerEvent| {
        let mut o = orbit_move.borrow_mut();
        if !o.dragging {
            return;
        }
        let dx = ev.client_x() as f64 - o.last_x;
        let dy = ev.client_y() as f64 - o.last_y;
        o.last_x = ev.client_x() as f64;
        o.last_y = ev.client_y() as f64;
        o.target_yaw -= (dx as f32) * 0.0085;
        o.target_pitch = (o.target_pitch + (dy as f32) * 0.0075).clamp(-1.18, 1.32);
    };

    let orbit_up = orbit.clone();
    let on_pointer_up = move |ev: web_sys::PointerEvent| {
        if let Some(canvas) = canvas_ref.get() {
            let _ = canvas.release_pointer_capture(ev.pointer_id());
        }
        orbit_up.borrow_mut().dragging = false;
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
            (o.target_dist * factor).clamp(o.default_dist * 0.52, o.default_dist * 1.95);
    };

    let orbit_dbl = orbit.clone();
    let on_dblclick = move |_| {
        let mut o = orbit_dbl.borrow_mut();
        o.target_yaw = o.default_yaw;
        o.target_pitch = o.default_pitch;
        o.target_dist = o.default_dist;
        o.user_interacted = false;
    };

    view! {
        <canvas
            node_ref=canvas_ref
            class=move || if is_dragging.get() { "gl3d-canvas grabbing" } else { "gl3d-canvas" }
            on:pointerdown=on_pointer_down
            on:pointermove=on_pointer_move
            on:pointerup=on_pointer_up.clone()
            on:pointercancel=on_pointer_up
            on:wheel=on_wheel
            on:dblclick=on_dblclick
        ></canvas>
    }
}

/// Interactive 3D Rig Stage for Overview with live 3D-projected floating callout leader-lines.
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

            // Dynamic SVG leader-lines tracking the live 3D hardware coordinates as you orbit & zoom
            <svg viewBox="0 0 1000 562" class="rig-overlay-svg" aria-hidden="true">
                {move || {
                    let [(gx, gy), (cx, cy), (rx, ry), (nx, ny)] = projected.get();
                    view! {
                        <polyline points=format!("{gx:.1},{gy:.1} 230,126 175,126") class=move || line_cls(NavTab::Graphics)/>
                        <circle cx=format!("{gx:.1}") cy=format!("{gy:.1}") r="4.5" class=move || dot_cls(NavTab::Graphics)/>

                        <polyline points=format!("{cx:.1},{cy:.1} 650,76 705,76") class=move || line_cls(NavTab::CpuBoard)/>
                        <circle cx=format!("{cx:.1}") cy=format!("{cy:.1}") r="4.5" class=move || dot_cls(NavTab::CpuBoard)/>

                        <polyline points=format!("{rx:.1},{ry:.1} 730,210 770,210") class=move || line_cls(NavTab::Memory)/>
                        <circle cx=format!("{rx:.1}") cy=format!("{ry:.1}") r="4.5" class=move || dot_cls(NavTab::Memory)/>

                        <polyline points=format!("{nx:.1},{ny:.1} 725,442 765,442") class=move || line_cls(NavTab::Storage)/>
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

/// Interactive 3D Component Viewport Wrapper for CPU / GPU / Memory / Storage / Battery.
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

/// Glowing Copper Machined Dial Gauge.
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
