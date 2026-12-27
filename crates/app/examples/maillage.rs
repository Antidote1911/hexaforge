//! Emit the sample described by examples/models/maillage.bt on standard output.
use glam::Vec3;
use image::{ExtendedColorType, codecs::bmp::BmpEncoder};
use std::{
    f32::consts::TAU,
    io::{self, Write},
};

const RINGS: u16 = 144;
const SIDES: u16 = 20;

fn center(t: f32) -> Vec3 {
    let r = 1.22 + 0.46 * (3. * t).cos();
    Vec3::new(
        r * (2. * t).cos(),
        r * (2. * t).sin(),
        0.55 * (3. * t).sin(),
    )
}

fn main() -> io::Result<()> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut colors = Vec::new();
    let mut uv = Vec::new();
    for ring in 0..=RINGS {
        let u = ring as f32 / RINGS as f32;
        let t = u * TAU;
        let tangent = (center(t + 0.001) - center(t - 0.001)).normalize();
        let outward = tangent.cross(Vec3::Z).normalize();
        let up = outward.cross(tangent);
        for side in 0..=SIDES {
            let v = side as f32 / SIDES as f32;
            let (s, c) = (v * TAU).sin_cos();
            let normal = c * outward + s * up;
            let point = center(t) + 0.245 * normal;
            positions.extend(point.to_array().into_iter().flat_map(f32::to_le_bytes));
            normals.extend(normal.to_array().into_iter().flat_map(f32::to_le_bytes));
            let color = |phase: f32| (158. + 95. * (t + phase).cos()) as u8;
            colors.extend([color(0.), color(-2.1), color(2.1), 255]);
            uv.extend([u, v].into_iter().flat_map(f32::to_le_bytes));
            if side < SIDES && ring < RINGS {
                let a = ring * (SIDES + 1) + side;
                let b = a + SIDES + 1;
                indices.extend(
                    [a, a + 1, b, b, a + 1, b + 1]
                        .into_iter()
                        .flat_map(u16::to_le_bytes),
                );
            }
        }
    }
    let mut texture = Vec::new();
    for y in 0..32 {
        for x in 0..32 {
            let v = if (x + y / 4) % 2 == 0 { 255 } else { 203 };
            texture.extend([v, v, v]);
        }
    }
    let mut bitmap = Vec::new();
    BmpEncoder::new(&mut bitmap)
        .encode(&texture, 32, 32, ExtendedColorType::Rgb8)
        .map_err(io::Error::other)?;
    assert_eq!(bitmap.len(), 3126);
    let mut output = io::stdout().lock();
    output.write_all(&u32::from((RINGS + 1) * (SIDES + 1)).to_le_bytes())?;
    for data in [positions, indices, normals, colors, uv, bitmap] {
        output.write_all(&data)?;
    }
    Ok(())
}
