use super::{Art, Frame, INK, project};
use base::{
    organism::HairColor,
    scene::{self, Patch},
};
use bevy::prelude::*;

#[derive(Clone, Copy, Default)]
pub(super) enum Direction {
    #[default]
    North,
    South,
    West,
    East,
}
impl From<Vec3> for Direction {
    fn from(d: Vec3) -> Self {
        if d.x.abs() > d.z.abs() {
            if d.x < 0. { Self::West } else { Self::East }
        } else if d.z < 0. {
            Self::North
        } else {
            Self::South
        }
    }
}

const STYLES: [HairColor; 5] = [
    HairColor::Black,
    HairColor::Brown,
    HairColor::Blonde,
    HairColor::Red,
    HairColor::Gray,
];
pub(super) fn style(hair: HairColor) -> i32 {
    STYLES.iter().position(|c| *c == hair).unwrap() as i32
}

// 各行在精灵图中的尺寸与真实人体不同。按可见片段裁剪头部、衣袖和腿部。
#[derive(Clone, Copy)]
struct Mask([u32; 32]);
impl Mask {
    fn from_patches(group: &[Patch], anchor: Vec3) -> Self {
        let mut mask = Self([0; 32]);
        for patch in group {
            let p = Patch::cm(patch.center) - anchor;
            let half = Patch::cm(patch.u).abs() + Patch::cm(patch.v).abs();
            let top = p.y + half.y;
            let bottom = p.y - half.y;
            // 采样可能是整张面，也可能是 3×3 中的一格。逐行判断，避免跨越
            // 腰线的整张裤腿面被当成衣服，或因分片方式不同产生断层。
            for (y, bits) in mask.0.iter_mut().enumerate() {
                let (height, width) = match y {
                    0..15 => (178. - (y as f32 + 0.5) * 33. / 15., 14.),
                    15..24 => (145. - (y as f32 - 14.5) * 62. / 9., 32.),
                    _ => (83. - (y as f32 - 23.5) * 83. / 8., 20.),
                };
                if height >= bottom - 4. && height <= top + 4. {
                    let left = (10. + (p.x - half.x) * 8. / width).floor().clamp(0., 22.) as u32;
                    let right = (12. + (p.x + half.x) * 8. / width).ceil().clamp(0., 22.) as u32;
                    *bits |= (1 << right) - (1 << left);
                }
            }
        }
        mask
    }
}

enum Picture<'a> {
    Sprite { column: i32, row: i32, flip: bool },
    Fragment(&'a [Patch]),
}

pub(super) struct Actor<'a> {
    pub position: Vec3,
    mask: Option<Mask>,
    picture: Picture<'a>,
}

impl<'a> Actor<'a> {
    pub fn whole(position: Vec3, direction: Direction, column: i32, stride: i32) -> Self {
        let row = match direction {
            Direction::South => 0,
            Direction::North => 3,
            _ => 6,
        } + stride;
        Self {
            position,
            mask: None,
            picture: Picture::Sprite {
                column,
                row,
                flip: matches!(direction, Direction::East),
            },
        }
    }

    /// 只使用表面范围和颜色。不认识的色板、局部露出或缺少脚部时，直接画局部。
    pub fn visible(eye: Vec3, group: &'a [Patch]) -> Option<Self> {
        let first = group.first()?;
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        let mut hair = None;
        let mut coat = None;
        let mut face = None;
        let mut hair_min = Vec3::splat(f32::INFINITY);
        let mut hair_max = Vec3::splat(f32::NEG_INFINITY);
        for patch in group {
            let p = Patch::cm(patch.center);
            let u = Patch::cm(patch.u);
            let v = Patch::cm(patch.v);
            let r = u.abs() + v.abs();
            min = min.min(p - r);
            max = max.max(p + r);
            for (index, &color) in STYLES.iter().enumerate() {
                let (top, shirt) = scene::colors(color);
                if patch.color == top {
                    hair = Some(index);
                    hair_min = hair_min.min(p - r);
                    hair_max = hair_max.max(p + r);
                }
                if patch.color == shirt {
                    coat = Some(index);
                }
            }
            if patch.color == scene::MOUTH {
                face = Some(u.cross(v).normalize_or_zero());
            }
        }
        // 有足够外观证据才套用像素图。锚点取可见轮廓，绝不查询实体。
        if let Some(column) = hair
            && coat == hair
            && max.y - min.y >= 171.
        {
            let mut anchor = ((min + max) * 0.5).with_y(min.y);
            if max.x - min.x < 55. {
                anchor.x = (hair_min.x + hair_max.x) * 0.5;
            }
            let mut actor = Self::whole(
                eye + anchor,
                face.map(Direction::from).unwrap_or_default(),
                column as i32,
                0,
            );
            actor.mask = Some(Mask::from_patches(group, anchor));
            return Some(actor);
        }
        Some(Self {
            position: eye + Patch::cm(first.center),
            mask: None,
            picture: Picture::Fragment(group),
        })
    }

    pub fn draw(&self, frame: &mut Frame, origin: IVec2, art: &Art) {
        let at = origin + project(self.position);
        match self.picture {
            Picture::Sprite { column, row, flip } => {
                if self.mask.is_none_or(|m| m.0[31].count_ones() >= 11) {
                    frame.shade(at + ivec2(1, -1), 10, 3);
                }
                for y in 0..32 {
                    for x in 0..22 {
                        if self.mask.is_some_and(|m| m.0[y as usize] & (1 << x) == 0) {
                            continue;
                        }
                        let src = ivec2(column * 22 + if flip { 21 - x } else { x }, row * 32 + y);
                        frame.put(at + ivec2(x - 11, y - 31), art.pixel(src));
                    }
                }
            }
            Picture::Fragment(group) => {
                // 不为单独的手臂或肩头补出完整人物、脚底阴影或名字。
                let eye = self.position - Patch::cm(group[0].center);
                for outline in [true, false] {
                    for patch in group {
                        let center = origin + project(eye + Patch::cm(patch.center));
                        let u = project(Patch::cm(patch.u));
                        let v = project(Patch::cm(patch.v));
                        let radius = u.abs() + v.abs() + IVec2::splat(i32::from(outline));
                        let [r, g, b] = patch.color;
                        let color = if outline { INK } else { [r, g, b, 255] };
                        for y in -radius.y..=radius.y {
                            for x in -radius.x..=radius.x {
                                if (x + y) % 2 == 0 || (!outline && x.abs() + y.abs() < 3) {
                                    frame.put(center + ivec2(x, y), color);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_isolated_patch_never_becomes_a_whole_person() {
        let eye = Vec3::Y * scene::EYE_HEIGHT;
        assert!(Actor::visible(eye, &[]).is_none());
        let hand = [Patch::new(
            vec3(28., -74., -300.),
            Vec3::X * 5.,
            Vec3::Y * 5.,
            scene::SKIN,
        )];
        let actor = Actor::visible(eye, &hand).unwrap();
        assert!(matches!(actor.picture, Picture::Fragment(_)));
        assert_eq!(actor.position, vec3(28., 86., -300.));
    }

    #[test]
    fn full_and_subdivided_trouser_faces_fill_the_same_rows() {
        let face = |center, half| {
            Patch::new(
                Vec3::Y * center,
                Vec3::X * 8.5,
                Vec3::Y * half,
                scene::TROUSERS,
            )
        };
        let whole = Mask::from_patches(&[face(47.5, 35.5)], Vec3::ZERO);
        let parts = [-1., 0., 1.].map(|i| face(47.5 + i * 71. / 3., 35.5 / 3.));
        assert_eq!(whole.0, Mask::from_patches(&parts, Vec3::ZERO).0);
        assert!(whole.0[24..31].iter().all(|bits| *bits != 0));
        assert_eq!(whole.0[31], 0);
    }

    #[test]
    fn visible_hair_coat_and_shoes_do_not_fill_occluded_legs() {
        let (hair, coat) = scene::colors(HairColor::Brown);
        let face = |color, y, h| Patch::new(Vec3::Y * y, Vec3::X * 12., Vec3::Y * h, color);
        let patches = [
            face(hair, 173., 5.),
            face(coat, 114., 26.),
            face(scene::BOOTS, 6., 6.),
        ];
        let actor = Actor::visible(Vec3::ZERO, &patches).unwrap();
        let mask = actor.mask.unwrap();
        assert_ne!(mask.0[0], 0);
        assert_ne!(mask.0[31], 0);
        assert!(mask.0[24..30].iter().all(|bits| *bits == 0));
    }
}
