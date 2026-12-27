//! 高频姿态与器官状态分开。旋转遵循 Bevy 三维坐标系，初始值为单位四元数。
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// 身体相对世界的旋转。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct BodyPose {
    pub rotation: Quat,
}

/// 头部相对身体的旋转。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct HeadPose {
    pub rotation: Quat,
}

/// 左眼相对头部的旋转。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct LeftEyePose {
    pub rotation: Quat,
}

/// 右眼相对头部的旋转。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Reflect)]
#[reflect(Component)]
pub struct RightEyePose {
    pub rotation: Quat,
}

#[derive(Bundle, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EyePoses {
    pub left: LeftEyePose,
    pub right: RightEyePose,
}

impl HeadPose {
    /// 由局部旋转计算两眼的世界朝向。前方沿 Bevy 的局部 -Z 轴。
    /// 不缓存结果，避免身体转动后读取到上一模拟步的视线。
    pub fn eye_rotations(
        &self,
        body: &BodyPose,
        left: &LeftEyePose,
        right: &RightEyePose,
    ) -> [Quat; 2] {
        let head = body.rotation * self.rotation;
        [head * left.rotation, head * right.rotation]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_and_eyes_rotate_in_local_space() {
        let body = BodyPose {
            rotation: Quat::from_rotation_y(30_f32.to_radians()),
        };
        let head = HeadPose {
            rotation: Quat::from_rotation_y(60_f32.to_radians()),
        };
        let left = LeftEyePose {
            rotation: Quat::from_rotation_x(45_f32.to_radians()),
        };
        let [left, right] = head.eye_rotations(&body, &left, &RightEyePose::default());
        // 身体和头部共向左转 90°，只有左眼上看 45°。
        assert!((left * Vec3::NEG_Z).abs_diff_eq(Vec3::new(-1., 1., 0.).normalize(), 1e-6));
        assert!((right * Vec3::NEG_Z).abs_diff_eq(Vec3::NEG_X, 1e-6));
    }
}
