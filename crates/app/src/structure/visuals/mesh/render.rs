//! Orthographic rasterization. Keep the winning triangle alongside the depth
//! so selecting a face always resolves to the same bytes as the visible pixel.
use super::*;
use glam::{Mat3, Vec3, Vec4};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub light: f32,
    pub elevation: f32,
    pub ambient: f32,
    pub edges: bool,
    pub texture: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.28,
            pitch: -0.36,
            zoom: 1.,
            light: -36.,
            elevation: 42.,
            ambient: 0.38,
            edges: false,
            texture: true,
        }
    }
}

pub(super) struct Frame {
    pub image: ColorImage,
    pub ids: Vec<u32>,
}

fn shade(normal: Vec3, light: Vec3, ambient: f32, tint: Vec4) -> Color32 {
    let n = if normal.z < 0. { -normal } else { normal };
    let diffuse = n.dot(light).max(0.);
    let shine = if diffuse > 0. {
        n.dot((light + Vec3::Z).normalize_or_zero())
            .max(0.)
            .powi(32)
            * 0.20
    } else {
        0.
    };
    let lit = tint.truncate() * (ambient + (1. - ambient) * diffuse) + Vec3::splat(shine);
    let [r, g, b] = (lit * 255.).to_array();
    Color32::from_rgba_unmultiplied(r as u8, g as u8, b as u8, (tint.w * 255.) as u8)
}

fn texel(tex: &ColorImage, uv: glam::Vec2) -> Vec4 {
    let [w, h] = tex.resolution();
    let x = ((uv.x * w as f32) as usize).min(w - 1);
    let y = ((uv.y * h as f32) as usize).min(h - 1);
    let [r, g, b, a] = tex[(x, y)].to_srgba_unmultiplied();
    Vec4::new(r as f32, g as f32, b as f32, a as f32) / 255.
}

pub(super) fn raster(
    geo: &Geometry,
    view: View,
    size: [usize; 2],
    check: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Frame> {
    let [w, h] = size;
    let rotation = Mat3::from_rotation_x(view.pitch) * Mat3::from_rotation_y(view.yaw);
    let scale = w.min(h) as f32 * view.zoom * 0.86;
    let center = Vec3::new(w as f32 / 2., h as f32 / 2., 0.);
    let points = geo
        .positions
        .iter()
        .map(|&v| center + (rotation * v) * Vec3::new(scale, -scale, 1.))
        .collect::<Vec<_>>();
    let normals = geo
        .normals
        .as_ref()
        .map(|v| v.iter().map(|&n| rotation * n).collect::<Vec<_>>());
    let light = Mat3::from_rotation_y(view.light.to_radians())
        * Mat3::from_rotation_x(-view.elevation.to_radians())
        * Vec3::Z;
    let mut image = ColorImage::filled(size, Color32::TRANSPARENT);
    let mut depth = vec![f32::NEG_INFINITY; w * h];
    let mut ids = vec![u32::MAX; w * h];
    let mut tested = 0usize;
    for (i, &[a, b, c]) in geo.triangles.iter().enumerate() {
        if i % 64 == 0 && !check(i as u64, geo.triangles.len() as u64) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let (p, q, r) = (points[a], points[b], points[c]);
        let u = (q - p).truncate();
        let v = (r - p).truncate();
        let det = u.perp_dot(v);
        if det.abs() < 1e-6 {
            continue;
        }
        let lo = p.min(q).min(r).floor().max(Vec3::ZERO);
        let hi = p
            .max(q)
            .max(r)
            .ceil()
            .min(Vec3::new(w as f32, h as f32, 1.));
        if hi.x <= lo.x || hi.y <= lo.y {
            continue;
        }
        tested += ((hi.x - lo.x) * (hi.y - lo.y)) as usize;
        if tested > 24_000_000 {
            return Err(io::Error::other(tr(
                "Trop de triangles superposés. Réduisez le zoom ou la taille de la fenêtre.",
            )));
        }
        let flat = rotation
            * (geo.positions[b] - geo.positions[a])
                .cross(geo.positions[c] - geo.positions[a])
                .normalize_or_zero();
        let heights = if view.edges {
            Vec3::splat(det.abs()) / Vec3::new((u - v).length(), v.length(), u.length())
        } else {
            Vec3::ZERO
        };
        for y in lo.y as usize..hi.y as usize {
            for x in lo.x as usize..hi.x as usize {
                let d = glam::Vec2::new(x as f32 + 0.5 - p.x, y as f32 + 0.5 - p.y);
                let j = d.perp_dot(v) / det;
                let k = u.perp_dot(d) / det;
                let l = 1. - j - k;
                if j < -1e-6 || k < -1e-6 || l < -1e-6 {
                    continue;
                }
                let at = y * w + x;
                let z = l * p.z + j * q.z + k * r.z;
                if z <= depth[at] {
                    continue;
                }
                let mut tint = if let Some(t) = &geo.tints {
                    t[a] * l + t[b] * j + t[c] * k
                } else if view.texture && geo.texture.is_some() {
                    Vec4::ONE
                } else {
                    Vec4::new(0.28, 0.8, 0.96, 1.)
                };
                if view.texture
                    && let (Some(tex), Some(uv)) = (&geo.texture, &geo.uv)
                {
                    tint *= texel(tex, uv[a] * l + uv[b] * j + uv[c] * k);
                }
                if tint.w < 1. / 255. {
                    continue;
                }
                let normal = normals
                    .as_ref()
                    .and_then(|n| (n[a] * l + n[b] * j + n[c] * k).try_normalize())
                    .unwrap_or(flat);
                let edge = view.edges && (heights * Vec3::new(l, j, k)).min_element() < 0.58;
                image.pixels_mut()[at] = if edge {
                    Color32::from_rgb(25, 42, 63)
                } else {
                    shade(normal, light, view.ambient, tint)
                };
                depth[at] = z;
                ids[at] = i as u32;
            }
        }
    }
    Ok(Frame { image, ids })
}
