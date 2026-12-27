use super::*;
use glam::{Vec3, Vec4};
use hexaforge_editor::inspector::{Kind, Number};

pub(super) const MAX_VERTICES: u64 = 65_536;
pub(super) const MAX_TRIANGLES: u64 = 100_000;

#[derive(Clone, Debug)]
pub(super) struct Input {
    pub name: String,
    pub range: Range<u64>,
    pub big: bool,
    pub kind: Option<Kind>,
}

impl Input {
    pub fn from_field(field: &Field) -> Self {
        let child = field.children.first().filter(|v| v.name == "[0]");
        Self {
            name: field.name.clone(),
            range: field.range.clone(),
            big: child.map_or(field.big, |f| f.big),
            kind: field
                .kind
                .or_else(|| field.page.as_ref().and_then(|p| p.element_kind))
                .or_else(|| child.and_then(|f| f.kind)),
        }
    }
    pub fn len(&self) -> u64 {
        self.range.end.saturating_sub(self.range.start)
    }

    fn floats(&self, source: &Snapshot, count: usize) -> io::Result<Vec<f32>> {
        if self.len() != count as u64 * 4 {
            return Err(io::Error::other(format!(
                "{} · {count} {}",
                self.name,
                tr("valeurs Float32 attendues")
            )));
        }
        let bytes = source.slice(self.range.clone())?;
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| {
                let Some(Number::Single(f)) = Kind::Float(4).number(b, self.big) else {
                    unreachable!()
                };
                if f.is_finite() {
                    Ok(f)
                } else {
                    Err(io::Error::other(format!(
                        "{} · {}",
                        self.name,
                        tr("Valeur non finie dans le maillage.")
                    )))
                }
            })
            .collect()
    }
}

#[derive(Clone)]
pub(super) struct Layout {
    pub positions: Input,
    pub indices: Option<Input>,
    pub index_size: u8,
    pub normals: Option<Input>,
    pub colors: Option<Input>,
    pub uv: Option<Input>,
    pub texture: Option<Input>,
}

pub(super) struct Geometry {
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[usize; 3]>,
    pub normals: Option<Vec<Vec3>>,
    pub tints: Option<Vec<Vec4>>,
    pub uv: Option<Vec<glam::Vec2>>,
    pub texture: Option<std::sync::Arc<ColorImage>>,
    start: u64,
    stride: u64,
}

impl Geometry {
    pub fn span(&self, i: usize) -> Range<u64> {
        let at = self.start + i as u64 * self.stride;
        at..at + self.stride
    }
}

impl Layout {
    fn faces(&self, source: &Snapshot, vertices: usize) -> io::Result<Vec<[usize; 3]>> {
        let Some(input) = &self.indices else {
            if !vertices.is_multiple_of(3) {
                return Err(io::Error::other(tr(
                    "Sans indices, chaque triangle exige trois sommets.",
                )));
            }
            return Ok((0..vertices)
                .step_by(3)
                .map(|n| [n, n + 1, n + 2])
                .collect());
        };
        let w = self.index_size as usize;
        let stride = w * 3;
        if !matches!(w, 1 | 2 | 4)
            || input.len() == 0
            || !input.len().is_multiple_of(stride as u64)
            || input.len() / stride as u64 > MAX_TRIANGLES
        {
            return Err(io::Error::other(tr(
                "Indices attendus par triplets, jusqu’à 100 000 triangles.",
            )));
        }
        let bytes = source.slice(input.range.clone())?;
        bytes
            .chunks_exact(stride)
            .enumerate()
            .map(|(i, face)| {
                let mut ids = [0; 3];
                for (id, b) in ids.iter_mut().zip(face.chunks_exact(w)) {
                    let Some(Number::Integer(k)) = Kind::Uint(w).number(b, input.big) else {
                        unreachable!()
                    };
                    if k >= vertices as i128 {
                        return Err(io::Error::other(format!(
                            "{} {i} · {} {k} · {vertices} {}",
                            tr("Triangle"),
                            tr("Indice hors limites"),
                            tr("sommets")
                        )));
                    }
                    *id = k as usize;
                }
                Ok(ids)
            })
            .collect()
    }

    pub fn load(
        &self,
        src: &Snapshot,
        check: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Geometry> {
        let progress = |check: &mut dyn FnMut(u64, u64) -> bool, n| {
            if check(n, 4) {
                Ok(())
            } else {
                Err(io::Error::from(io::ErrorKind::Interrupted))
            }
        };
        progress(check, 0)?;
        let bytes = self.positions.len();
        if !bytes.is_multiple_of(12) || !(3..=MAX_VERTICES).contains(&(bytes / 12)) {
            return Err(io::Error::other(tr(
                "Positions XYZ attendues, de 3 à 65 536 triplets Float32.",
            )));
        }
        let n = (bytes / 12) as usize;
        let points = self.positions.floats(src, 3 * n)?;
        // Center in double precision before projecting to avoid overflow on extreme coordinates.
        let mut min = glam::DVec3::splat(f64::INFINITY);
        let mut max = -min;
        for xyz in points.as_chunks::<3>().0 {
            let p = Vec3::from_slice(xyz).as_dvec3();
            min = min.min(p);
            max = max.max(p);
        }
        let center = (max + min) * 0.5;
        let scale = (max - min).max_element();
        if scale == 0. {
            return Err(io::Error::other(tr("Les sommets sont confondus.")));
        }
        let positions = points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| ((Vec3::from_slice(p).as_dvec3() - center) / scale).as_vec3())
            .collect::<Vec<_>>();
        let triangles = self.faces(src, n)?;
        if !triangles.iter().any(|&[a, b, c]| {
            (positions[b] - positions[a])
                .cross(positions[c] - positions[a])
                .length_squared()
                > 0.
        }) {
            return Err(io::Error::other(tr("Aucun triangle de surface non nulle.")));
        }
        progress(check, 1)?;
        let normals = if let Some(input) = &self.normals {
            let values = input.floats(src, 3 * n)?;
            Some(
                values
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| {
                        Vec3::from_slice(p)
                            .as_dvec3()
                            .try_normalize()
                            .map(|v| v.as_vec3())
                            .ok_or_else(|| io::Error::other(tr("Normale nulle.")))
                    })
                    .collect::<io::Result<Vec<_>>>()?,
            )
        } else {
            None
        };
        let tints = if let Some(input) = &self.colors {
            let width = if input.len() == 3 * n as u64 {
                3
            } else if input.len() == 4 * n as u64 {
                4
            } else {
                return Err(io::Error::other(tr(
                    "Une couleur RGB ou RGBA sur 8 bits par composante est requise par sommet.",
                )));
            };
            let b = src.slice(input.range.clone())?;
            Some(
                b.chunks_exact(width)
                    .map(|c| {
                        Vec4::new(
                            c[0] as f32,
                            c[1] as f32,
                            c[2] as f32,
                            c.get(3).copied().unwrap_or(255) as f32,
                        ) / 255.
                    })
                    .collect(),
            )
        } else {
            None
        };
        progress(check, 2)?;
        let uv = if let Some(input) = &self.uv {
            let values = input.floats(src, 2 * n)?;
            Some(
                values
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(glam::Vec2::from_array)
                    .collect(),
            )
        } else {
            None
        };
        if self.texture.is_some() && uv.is_none() {
            return Err(io::Error::other(tr(
                "La texture nécessite une paire UV par sommet.",
            )));
        }
        progress(check, 3)?;
        let texture = self
            .texture
            .as_ref()
            .map(|i| media::texture(src, i.range.clone()))
            .transpose()?;
        progress(check, 4)?;
        let (start, stride) = self
            .indices
            .as_ref()
            .map_or((self.positions.range.start, 36), |i| {
                (i.range.start, 3 * self.index_size as u64)
            });
        Ok(Geometry {
            positions,
            triangles,
            normals,
            tints,
            uv,
            texture,
            start,
            stride,
        })
    }
}
