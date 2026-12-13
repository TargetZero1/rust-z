use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;

thread_local! {
    static GLB_CACHE: RefCell<HashMap<String, Rc<ParsedGlb>>> = RefCell::new(HashMap::new());
}

#[derive(Debug, Clone)]
pub struct GlbMaterial {
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub base_color_image_idx: Option<usize>,
    pub normal_image_idx: Option<usize>,
    pub normal_scale: f32,
    pub orm_image_idx: Option<usize>,
    pub emissive_image_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct GlbPrimitive {
    /// Interleaved [px, py, pz, nx, ny, nz, u, v] (8 f32 per vertex)
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    pub material_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct GlbNodeDraw {
    pub is_fan: bool,
    pub world_matrix: [f32; 16],
    pub primitives: Vec<GlbPrimitive>,
}

#[derive(Debug, Clone)]
pub struct GlbImage {
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ParsedGlb {
    pub draws: Vec<GlbNodeDraw>,
    pub materials: Vec<GlbMaterial>,
    pub images: Vec<GlbImage>,
    /// Geometric center of the scene in world space (used to pivot orbit cleanly)
    pub center: [f32; 3],
}

pub async fn fetch_glb(url: &str) -> Result<Rc<ParsedGlb>, String> {
    if let Some(cached) = GLB_CACHE.with(|c| c.borrow().get(url).cloned()) {
        return Ok(cached);
    }
    let win = web_sys::window().ok_or("no window")?;
    let resp_val = JsFuture::from(win.fetch_with_str(url))
        .await
        .map_err(|e| format!("fetch {url}: {e:?}"))?;
    let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "not a Response")?;
    if !resp.ok() {
        return Err(format!("HTTP {} fetching {url}", resp.status()));
    }
    let buf_val = JsFuture::from(resp.array_buffer().map_err(|e| format!("{e:?}"))?)
        .await
        .map_err(|e| format!("array_buffer: {e:?}"))?;
    let arr = js_sys::Uint8Array::new(&buf_val);
    let bytes = arr.to_vec();
    let parsed = Rc::new(parse_glb(&bytes)?);
    GLB_CACHE.with(|c| {
        c.borrow_mut().insert(url.to_string(), Rc::clone(&parsed));
    });
    Ok(parsed)
}

pub async fn decode_image_bytes(
    bytes: &[u8],
    mime: &str,
) -> Result<web_sys::HtmlImageElement, String> {
    let u8_arr = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&u8_arr.buffer());
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("blob: {e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("object_url: {e:?}"))?;

    let img = web_sys::HtmlImageElement::new().map_err(|e| format!("img: {e:?}"))?;
    let img_clone = img.clone();
    let url_clone = url.clone();
    let load_promise = js_sys::Promise::new(&mut |resolve, reject| {
        let on_load = Closure::once_into_js(move || {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        });
        let on_err = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("img load error"),
            );
        });
        img_clone.set_onload(Some(on_load.unchecked_ref()));
        img_clone.set_onerror(Some(on_err.unchecked_ref()));
        img_clone.set_src(&url_clone);
    });
    let res = JsFuture::from(load_promise).await;
    let _ = web_sys::Url::revoke_object_url(&url);
    res.map_err(|e| format!("decode image: {e:?}"))?;
    Ok(img)
}

pub fn parse_glb(bytes: &[u8]) -> Result<ParsedGlb, String> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("invalid GLB header".into());
    }
    let mut offset = 12usize;
    let mut json_slice: Option<&[u8]> = None;
    let mut bin_slice: &[u8] = &[];

    while offset + 8 <= bytes.len() {
        let chunk_len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let chunk_type = &bytes[offset + 4..offset + 8];
        offset += 8;
        if offset + chunk_len > bytes.len() {
            break;
        }
        let data = &bytes[offset..offset + chunk_len];
        if chunk_type == b"JSON" {
            json_slice = Some(data);
        } else if chunk_type == b"BIN\0" {
            bin_slice = data;
        }
        offset += chunk_len;
    }

    let json_bytes = json_slice.ok_or("missing JSON chunk")?;
    let root: Value = serde_json::from_slice(json_bytes).map_err(|e| format!("json: {e}"))?;

    let buffer_views = root["bufferViews"].as_array().cloned().unwrap_or_default();
    let accessors = root["accessors"].as_array().cloned().unwrap_or_default();
    let textures = root["textures"].as_array().cloned().unwrap_or_default();
    let images_json = root["images"].as_array().cloned().unwrap_or_default();
    let materials_json = root["materials"].as_array().cloned().unwrap_or_default();
    let meshes_json = root["meshes"].as_array().cloned().unwrap_or_default();
    let nodes_json = root["nodes"].as_array().cloned().unwrap_or_default();

    // Extract embedded images
    let mut images = Vec::with_capacity(images_json.len());
    for img_j in &images_json {
        let bv_idx = img_j["bufferView"].as_u64().unwrap_or(0) as usize;
        let mime = img_j["mimeType"]
            .as_str()
            .unwrap_or("image/webp")
            .to_string();
        let slice = slice_buffer_view(&buffer_views, bin_slice, bv_idx);
        images.push(GlbImage {
            mime_type: mime,
            bytes: slice.to_vec(),
        });
    }

    // Extract PBR materials
    let mut materials = Vec::with_capacity(materials_json.len());
    for mat_j in &materials_json {
        let pbr = &mat_j["pbrMetallicRoughness"];
        let base_color = read_vec4(&pbr["baseColorFactor"], [1.0, 1.0, 1.0, 1.0]);
        let metallic = pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32;
        let roughness = pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32;
        let em_base = read_vec3(&mat_j["emissiveFactor"], [0.0, 0.0, 0.0]);
        let em_strength = mat_j["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"]
            .as_f64()
            .unwrap_or(1.0) as f32;
        let emissive = [
            em_base[0] * em_strength,
            em_base[1] * em_strength,
            em_base[2] * em_strength,
        ];
        let tex_source = |tex_obj: &Value| -> Option<usize> {
            tex_obj["index"]
                .as_u64()
                .and_then(|ti| textures.get(ti as usize))
                .and_then(|t| {
                    t["extensions"]["EXT_texture_webp"]["source"]
                        .as_u64()
                        .or_else(|| t["source"].as_u64())
                })
                .map(|i| i as usize)
        };
        let base_color_image_idx = tex_source(&pbr["baseColorTexture"]);
        let orm_image_idx = tex_source(&pbr["metallicRoughnessTexture"]);
        let normal_image_idx = tex_source(&mat_j["normalTexture"]);
        let normal_scale = mat_j["normalTexture"]["scale"].as_f64().unwrap_or(1.0) as f32;
        let emissive_image_idx = tex_source(&mat_j["emissiveTexture"]);

        materials.push(GlbMaterial {
            base_color,
            metallic,
            roughness,
            emissive,
            base_color_image_idx,
            normal_image_idx,
            normal_scale,
            orm_image_idx,
            emissive_image_idx,
        });
    }

    // Find scene root nodes
    let scene_idx = root["scene"].as_u64().unwrap_or(0) as usize;
    let root_nodes: Vec<usize> = root["scenes"]
        .as_array()
        .and_then(|s| s.get(scene_idx))
        .and_then(|s| s["nodes"].as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_u64().map(|i| i as usize))
                .collect()
        })
        .unwrap_or_else(|| (0..nodes_json.len()).collect());

    let mut draws = Vec::new();
    for rn in root_nodes {
        traverse_node(
            rn,
            mat4_identity(),
            &nodes_json,
            &meshes_json,
            &accessors,
            &buffer_views,
            bin_slice,
            &mut draws,
        );
    }

    let center = compute_world_center(&draws);

    Ok(ParsedGlb {
        draws,
        materials,
        images,
        center,
    })
}

fn compute_world_center(draws: &[GlbNodeDraw]) -> [f32; 3] {
    let mut bmin = [f32::INFINITY; 3];
    let mut bmax = [f32::NEG_INFINITY; 3];
    let mut any = false;

    for d in draws {
        let m = &d.world_matrix;
        for p in &d.primitives {
            for v in p.vertices.chunks_exact(8) {
                let x = m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12];
                let y = m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13];
                let z = m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14];
                bmin[0] = bmin[0].min(x);
                bmin[1] = bmin[1].min(y);
                bmin[2] = bmin[2].min(z);
                bmax[0] = bmax[0].max(x);
                bmax[1] = bmax[1].max(y);
                bmax[2] = bmax[2].max(z);
                any = true;
            }
        }
    }

    if any {
        [
            (bmin[0] + bmax[0]) * 0.5,
            (bmin[1] + bmax[1]) * 0.5,
            (bmin[2] + bmax[2]) * 0.5,
        ]
    } else {
        [0.0, 0.0, 0.0]
    }
}

#[allow(clippy::too_many_arguments)]
fn traverse_node(
    node_idx: usize,
    parent_mat: [f32; 16],
    nodes: &[Value],
    meshes: &[Value],
    accessors: &[Value],
    buffer_views: &[Value],
    bin: &[u8],
    out: &mut Vec<GlbNodeDraw>,
) {
    let Some(node) = nodes.get(node_idx) else {
        return;
    };
    let local = node_local_matrix(node);
    let world = mat4_mul(parent_mat, local);
    let name = node["name"].as_str().unwrap_or("").to_string();

    if let Some(mesh_idx) = node["mesh"].as_u64().map(|i| i as usize)
        && let Some(mesh) = meshes.get(mesh_idx)
        && let Some(prims) = mesh["primitives"].as_array()
    {
        let mut parsed_prims = Vec::new();
        for prim in prims {
            if let Some(p) = parse_primitive(prim, accessors, buffer_views, bin) {
                parsed_prims.push(p);
            }
        }
        if !parsed_prims.is_empty() {
            let is_fan = name.contains("Fan_");
            out.push(GlbNodeDraw {
                is_fan,
                world_matrix: world,
                primitives: parsed_prims,
            });
        }
    }

    if let Some(children) = node["children"].as_array() {
        for ch in children {
            if let Some(ci) = ch.as_u64().map(|i| i as usize) {
                traverse_node(ci, world, nodes, meshes, accessors, buffer_views, bin, out);
            }
        }
    }
}

fn parse_primitive(
    prim: &Value,
    accessors: &[Value],
    buffer_views: &[Value],
    bin: &[u8],
) -> Option<GlbPrimitive> {
    let attrs = &prim["attributes"];
    let pos_idx = attrs["POSITION"].as_u64()? as usize;
    let positions = read_f32_vec(accessors, buffer_views, bin, pos_idx, 3)?;
    let v_count = positions.len() / 3;

    let normals = attrs["NORMAL"]
        .as_u64()
        .and_then(|i| read_f32_vec(accessors, buffer_views, bin, i as usize, 3))
        .unwrap_or_else(|| {
            let mut n = Vec::with_capacity(v_count * 3);
            for _ in 0..v_count {
                n.extend_from_slice(&[0.0, 1.0, 0.0]);
            }
            n
        });

    let uvs = attrs["TEXCOORD_0"]
        .as_u64()
        .and_then(|i| read_f32_vec(accessors, buffer_views, bin, i as usize, 2))
        .unwrap_or_else(|| vec![0.0; v_count * 2]);

    let mut vertices = Vec::with_capacity(v_count * 8);
    for i in 0..v_count {
        vertices.push(positions[i * 3]);
        vertices.push(positions[i * 3 + 1]);
        vertices.push(positions[i * 3 + 2]);
        vertices.push(normals[i * 3]);
        vertices.push(normals[i * 3 + 1]);
        vertices.push(normals[i * 3 + 2]);
        vertices.push(uvs[i * 2]);
        vertices.push(uvs[i * 2 + 1]);
    }

    let indices = if let Some(idx_acc) = prim["indices"].as_u64().map(|i| i as usize) {
        read_indices(accessors, buffer_views, bin, idx_acc)?
    } else {
        (0..v_count as u32).collect()
    };

    let material_idx = prim["material"].as_u64().map(|i| i as usize);
    Some(GlbPrimitive {
        vertices,
        indices,
        material_idx,
    })
}

fn slice_buffer_view<'a>(buffer_views: &[Value], bin: &'a [u8], bv_idx: usize) -> &'a [u8] {
    let Some(bv) = buffer_views.get(bv_idx) else {
        return &[];
    };
    let off = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
    let len = bv["byteLength"].as_u64().unwrap_or(0) as usize;
    if off + len <= bin.len() {
        &bin[off..off + len]
    } else {
        &[]
    }
}

fn read_f32_vec(
    accessors: &[Value],
    buffer_views: &[Value],
    bin: &[u8],
    acc_idx: usize,
    comps: usize,
) -> Option<Vec<f32>> {
    let acc = accessors.get(acc_idx)?;
    let bv_idx = acc["bufferView"].as_u64()? as usize;
    let bv = buffer_views.get(bv_idx)?;
    let bv_off = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
    let acc_off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
    let count = acc["count"].as_u64()? as usize;
    let stride = bv["byteStride"]
        .as_u64()
        .map(|s| s as usize)
        .unwrap_or(comps * 4);
    let base = bv_off + acc_off;

    let mut out = Vec::with_capacity(count * comps);
    for i in 0..count {
        let start = base + i * stride;
        for c in 0..comps {
            let p = start + c * 4;
            if p + 4 > bin.len() {
                return None;
            }
            out.push(f32::from_le_bytes(bin[p..p + 4].try_into().unwrap()));
        }
    }
    Some(out)
}

fn read_indices(
    accessors: &[Value],
    buffer_views: &[Value],
    bin: &[u8],
    acc_idx: usize,
) -> Option<Vec<u32>> {
    let acc = accessors.get(acc_idx)?;
    let bv_idx = acc["bufferView"].as_u64()? as usize;
    let bv = buffer_views.get(bv_idx)?;
    let bv_off = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
    let acc_off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
    let count = acc["count"].as_u64()? as usize;
    let comp_type = acc["componentType"].as_u64()?;
    let base = bv_off + acc_off;

    let mut out = Vec::with_capacity(count);
    match comp_type {
        5123 => {
            // UNSIGNED_SHORT
            for i in 0..count {
                let p = base + i * 2;
                if p + 2 > bin.len() {
                    return None;
                }
                out.push(u16::from_le_bytes(bin[p..p + 2].try_into().unwrap()) as u32);
            }
        }
        5125 => {
            // UNSIGNED_INT
            for i in 0..count {
                let p = base + i * 4;
                if p + 4 > bin.len() {
                    return None;
                }
                out.push(u32::from_le_bytes(bin[p..p + 4].try_into().unwrap()));
            }
        }
        5121 => {
            // UNSIGNED_BYTE
            for i in 0..count {
                let p = base + i;
                if p >= bin.len() {
                    return None;
                }
                out.push(bin[p] as u32);
            }
        }
        _ => return None,
    }
    Some(out)
}

fn read_vec3(v: &Value, default: [f32; 3]) -> [f32; 3] {
    if let Some(a) = v.as_array()
        && a.len() >= 3
    {
        return [
            a[0].as_f64().unwrap_or(default[0] as f64) as f32,
            a[1].as_f64().unwrap_or(default[1] as f64) as f32,
            a[2].as_f64().unwrap_or(default[2] as f64) as f32,
        ];
    }
    default
}

fn read_vec4(v: &Value, default: [f32; 4]) -> [f32; 4] {
    if let Some(a) = v.as_array()
        && a.len() >= 4
    {
        return [
            a[0].as_f64().unwrap_or(default[0] as f64) as f32,
            a[1].as_f64().unwrap_or(default[1] as f64) as f32,
            a[2].as_f64().unwrap_or(default[2] as f64) as f32,
            a[3].as_f64().unwrap_or(default[3] as f64) as f32,
        ];
    }
    default
}

fn node_local_matrix(node: &Value) -> [f32; 16] {
    if let Some(arr) = node["matrix"].as_array()
        && arr.len() == 16
    {
        let mut m = [0.0f32; 16];
        for (i, v) in arr.iter().enumerate() {
            m[i] = v.as_f64().unwrap_or(0.0) as f32;
        }
        return m;
    }
    let t = read_vec3(&node["translation"], [0.0, 0.0, 0.0]);
    let q = read_vec4(&node["rotation"], [0.0, 0.0, 0.0, 1.0]);
    let s = read_vec3(&node["scale"], [1.0, 1.0, 1.0]);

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
        (1.0 - (yy + zz)) * s[0],
        (xy + wz) * s[0],
        (xz - wy) * s[0],
        0.0,
        (xy - wz) * s[1],
        (1.0 - (xx + zz)) * s[1],
        (yz + wx) * s[1],
        0.0,
        (xz + wy) * s[2],
        (yz - wx) * s[2],
        (1.0 - (xx + yy)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

pub fn mat4_identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

pub fn mat4_mul(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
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
