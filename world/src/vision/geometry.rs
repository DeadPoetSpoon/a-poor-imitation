//! 双眼各自采样有限表面。只有从眼睛到采样点之间的物体可以遮挡。
use base::{
    ObjectId,
    organism::*,
    scene::{Block, Patch, Region, Wall},
};
use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(PartialEq)]
pub(super) struct Target {
    pub entity: Entity,
    pub id: ObjectId,
    pub feet: Vec3,
    pub blocks: Vec<Block>,
}

#[derive(PartialEq)]
pub(super) struct Lens {
    pub rotation: Quat,
    origin: Vec3,
    pub quality: f32,
    range: f32,
    horizontal: f32,
    bias: f32,
}

impl Lens {
    pub fn new(origin: Vec3, rotation: Quat, eye: &Eye, side: f32) -> Self {
        let quality = eye.condition.value() * eye.acuity.value() / 10000.;
        let horizontal = eye.field_of_view.value().to_radians() * 0.5;
        Self {
            rotation,
            origin,
            quality,
            range: 2400. * quality.sqrt(),
            horizontal,
            bias: side * 20_f32.to_radians().min(horizontal * 0.5),
        }
    }
    fn accepts(&self, point: Vec3) -> bool {
        let delta = point - self.origin;
        if delta.length_squared() > self.range * self.range || delta.length_squared() < 0.01 {
            return false;
        }
        let d = self.rotation.inverse() * delta;
        let yaw = d.x.atan2(-d.z);
        let pitch = d.y.atan2(d.xz().length());
        (yaw - self.bias).abs() <= self.horizontal
            && (-55_f32.to_radians()..=45_f32.to_radians()).contains(&pitch)
    }
}

/// 线段参数为 [0,1]，在每条轴上求穿过盒子的时间区间，再取交集。
fn intersects(origin: Vec3, delta: Vec3, half: Vec3) -> bool {
    let mut near = 0_f32;
    let mut far = 0.99999_f32;
    for axis in 0..3 {
        if delta[axis].abs() < 1e-6 {
            if origin[axis].abs() > half[axis] {
                return false;
            }
            continue;
        }
        let inv = delta[axis].recip();
        let a = (-half[axis] - origin[axis]) * inv;
        let b = (half[axis] - origin[axis]) * inv;
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return false;
        }
    }
    true
}

struct RayScene<'a> {
    observer: Entity,
    bodies: &'a [Target],
    walls: &'a [Wall],
}
impl RayScene<'_> {
    fn clear(
        &self,
        eye: &Lens,
        point: Vec3,
        surface: &Block,
        normal: Vec3,
        target_id: Entity,
    ) -> bool {
        if !eye.accepts(point) {
            return false;
        }
        let delta = point - eye.origin;
        for wall in self.walls {
            if intersects(eye.origin - wall.center, delta, wall.half) {
                return false;
            }
        }
        for target in self.bodies {
            if target.entity == self.observer
                || !intersects(
                    eye.origin - target.feet - Vec3::Y * 90.,
                    delta,
                    Vec3::new(42., 100., 42.),
                )
            {
                continue;
            }
            for block in &target.blocks {
                if std::ptr::eq(block, surface) {
                    continue;
                }
                // 同方向的部件若整个处于当前面背后，就不可能挡住这个面。
                if target.entity == target_id && block.rotation == surface.rotation {
                    let local = block.rotation.inverse() * normal;
                    if (block.center - point).dot(normal) + block.half.dot(local.abs()) <= 0.001 {
                        continue;
                    }
                }
                let inv = block.rotation.inverse();
                if intersects(inv * (eye.origin - block.center), inv * delta, block.half) {
                    return false;
                }
            }
        }
        true
    }
}

pub(super) fn sample(
    observer: Entity,
    origin: Vec3,
    eyes: &[Lens],
    target: &Target,
    bodies: &[Target],
    walls: &[Wall],
) -> Option<(Vec<Patch>, Percept)> {
    let scene = RayScene {
        observer,
        bodies,
        walls,
    };
    let mut patches = Vec::new();
    let mut torso = false;
    let mut head = false;
    let mut hand = false;
    let mut finger = false;
    let mut leg = false;
    let mut clarity = 0_f32;
    for block in &target.blocks {
        let start = patches.len();
        for (center, u, v) in block.faces() {
            let normal = u.cross(v).normalize();
            if !eyes.iter().any(|eye| normal.dot(eye.origin - center) > 0.) {
                continue;
            }
            // 3×3 小面片，单眼可见即可。完全可见的面合并以节约传输。
            let mut mask = 0_u16;
            let cell = |i: u16| {
                center + (u * (f32::from(i % 3) - 1.) + v * (f32::from(i / 3) - 1.)) * (2. / 3.)
            };
            for i in 0..9 {
                let point = cell(i);
                for eye in eyes {
                    if normal.dot(eye.origin - center) > 0.
                        && scene.clear(eye, point, block, normal, target.entity)
                    {
                        let quality = (eye.quality.sqrt() * 1.2).min(1.)
                            * (1. - eye.origin.distance(point) / eye.range);
                        clarity = clarity.max(quality * 100.);
                        mask |= 1 << i;
                        break;
                    }
                }
            }
            if mask == 511 {
                patches.push(Patch::new(center - origin, u, v, block.color));
            } else {
                for i in 0..9 {
                    if mask & (1 << i) != 0 {
                        patches.push(Patch::new(cell(i) - origin, u / 3., v / 3., block.color));
                    }
                }
            }
        }
        if start == patches.len() {
            continue;
        }
        match block.region {
            Region::Head => head = true,
            Region::Torso => torso = true,
            Region::Arm => (),
            Region::Hand => hand = true,
            Region::Finger => finger = true,
            Region::Leg => leg = true,
        }
    }
    if patches.is_empty() {
        return None;
    }
    let mut cues = BTreeMap::new();
    let description = if torso && (head || leg) {
        cues.insert(
            Cue::Pattern(Pattern::UprightHumanOutline),
            Confidence::new(clarity),
        );
        "an upright outline"
    } else if hand && finger {
        cues.insert(
            Cue::Pattern(Pattern::PalmWithFingers),
            Confidence::new(clarity),
        );
        "a hand-shaped outline"
    } else {
        "a partial outline"
    };
    Some((
        patches,
        Percept {
            description: description.into(),
            cues,
        },
    ))
}
