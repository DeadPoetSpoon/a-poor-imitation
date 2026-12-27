//! 三维场景约定。世界坐标为厘米，角色朝向 -Z。观察端只收到眼前的表面。
use crate::organism::HairColor;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const EYE_HEIGHT: f32 = 160.;
pub const EYE_SPACING: f32 = 6.4;
pub const ENTRY: Vec3 = Vec3::new(0., 0., 660.);

/// 公共场景的固定隔墙。服务器与渲染器使用同一份几何。
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub center: Vec3,
    pub half: Vec3,
}
pub const PARTITION: Wall = Wall {
    center: Vec3::new(202., 106., 330.),
    half: Vec3::new(98., 106., 12.),
};

/// 一个可见矩形，中心相对双眼中点，两个半边向量均按毫米量化。
/// 不包含对象编号、解剖部位名称、隐藏的身体原点或被遮挡区域的尺寸。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub center: [i16; 3],
    pub u: [i16; 3],
    pub v: [i16; 3],
    pub color: [u8; 3],
}
impl Patch {
    pub fn new(center: Vec3, u: Vec3, v: Vec3, color: [u8; 3]) -> Self {
        let mm = |p: Vec3| (p * 10.).round().to_array().map(|x| x as i16);
        Self {
            center: mm(center),
            u: mm(u),
            v: mm(v),
            color,
        }
    }
    pub fn cm(p: [i16; 3]) -> Vec3 {
        Vec3::from_array(p.map(f32::from)) * 0.1
    }
}

#[derive(Component, Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub gaze: Quat,
    pub awake: bool,
    pub surfaces: Vec<Vec<Patch>>,
}

impl Sight {
    /// 使用可见表面中距离最近的采样片，不用真实脚底位置。
    pub fn offsets(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.surfaces.iter().filter_map(|group| {
            group
                .iter()
                .map(|face| Patch::cm(face.center))
                .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Head,
    Torso,
    Arm,
    Hand,
    Finger,
    Leg,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
    pub rotation: Quat,
    pub color: [u8; 3],
    pub region: Region,
}

impl Block {
    /// 六个朝外的面，u × v 是外法线。
    pub fn faces(&self) -> impl Iterator<Item = (Vec3, Vec3, Vec3)> + '_ {
        let axes = [
            self.rotation * Vec3::X,
            self.rotation * Vec3::Y,
            self.rotation * Vec3::Z,
        ];
        (0..6).map(move |side| {
            let n = side / 2;
            let a = (n + 1) % 3;
            let b = (n + 2) % 3;
            let sign = if side % 2 == 0 { 1. } else { -1. };
            (
                self.center + axes[n] * self.half[n] * sign,
                axes[a] * self.half[a] * sign,
                axes[b] * self.half[b],
            )
        })
    }
}

/// 色板与外部表面共用。客户端只匹配实际收到的颜色。
pub const SKIN: [u8; 3] = [241, 179, 139];
pub const TROUSERS: [u8; 3] = [57, 73, 97];
pub const BOOTS: [u8; 3] = [44, 46, 57];
pub const MOUTH: [u8; 3] = [146, 74, 66];

pub fn colors(hair: HairColor) -> ([u8; 3], [u8; 3]) {
    match hair {
        HairColor::Black => ([42, 40, 52], [40, 152, 151]),
        HairColor::Brown => ([93, 57, 44], [217, 105, 72]),
        HairColor::Blonde => ([244, 191, 102], [70, 117, 182]),
        HairColor::Red => ([172, 70, 44], [129, 99, 173]),
        HairColor::Gray => ([166, 168, 180], [197, 142, 49]),
    }
}

/// 简化的外部表面，供服务器求交。器官数据仍属于各自组件。
pub fn figure(feet: Vec3, body: Quat, head: Quat, hair: HairColor) -> Vec<Block> {
    use Region::*;
    let (hair_color, coat) = colors(hair);
    let skin = SKIN;
    let trousers = TROUSERS;
    let boots = BOOTS;
    let mut blocks = Vec::with_capacity(22);
    let mut add = |region, offset: [f32; 3], size: [f32; 3], color| {
        let local = Vec3::from_array(offset);
        let (center, rotation) = if region == Head {
            let pivot = Vec3::Y * EYE_HEIGHT;
            (feet + body * (pivot + head * (local - pivot)), body * head)
        } else {
            (feet + body * local, body)
        };
        blocks.push(Block {
            center,
            half: Vec3::from_array(size) * 0.5,
            rotation,
            color,
            region,
        });
    };
    add(Torso, [0., 114., 0.], [40., 52., 24.], coat);
    add(Torso, [0., 85.5, 0.], [41., 5., 25.], trousers);
    add(Torso, [0., 142.5, 0.], [17., 5., 16.], skin);
    add(Head, [0., 156.5, -2.75], [26., 23., 19.5], skin);
    add(Head, [0., 173., 0.], [28., 10., 27.], hair_color);
    add(Head, [0., 159.5, 10.], [27., 17., 6.], hair_color);
    add(Head, [0., 152., -12.6], [7., 1.6, 1.], MOUTH);
    for side in [-1., 1.] {
        add(Head, [side * 6., 160., -12.7], [3., 4., 1.], boots);
        add(Arm, [side * 26., 118.5, 0.], [12., 43., 21.], coat);
        add(
            Arm,
            [side * 26., 94., 0.],
            [12.5, 6., 21.5],
            [240, 226, 197],
        );
        add(Hand, [side * 26., 86., 0.], [10., 10., 14.], skin);
        add(Finger, [side * 26., 78., -1.], [8., 6., 11.], skin);
        add(Leg, [side * 11., 47.5, 0.], [17., 71., 21.], trousers);
        add(Leg, [side * 11., 6., -3.], [18., 12., 28.], boots);
    }
    blocks
}
