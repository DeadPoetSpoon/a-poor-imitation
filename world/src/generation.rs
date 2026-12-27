//! 初始人物与玩家共用生成器。区间仅是游戏测试参数，单位由 base 约束。
use base::{
    general::{GeneralKind, GeneralName},
    organism::*,
    protocol::Character,
};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Generator(fastrand::Rng);

pub fn valid(options: &Character) -> bool {
    options.name.as_ref().is_none_or(|name| {
        !name.trim().is_empty()
            && name.trim() == name
            && name.chars().count() <= 32
            && !name.chars().any(|c| c.is_control() || c == '"')
    }) && options.length_mm.is_none_or(|v| v <= 1000)
}

impl Generator {
    pub fn new(seed: u64) -> Self {
        Self(fastrand::Rng::with_seed(seed))
    }
    pub fn generate(&mut self, options: &Character) -> (Human, Vec2) {
        let r = &mut self.0;
        // 固定采样顺序。自定义外貌只覆盖对应字段，不改变其他随机结果。
        let name = r
            .choice(["Lin", "Sun", "Chen", "Li", "Wu", "Yang", "Zhao", "Zhou"])
            .unwrap();
        let given = r
            .choice(["An", "Yun", "Qi", "Yu", "Xin", "Mo", "Ye", "Lan"])
            .unwrap();
        let mut h = Human::new(
            GeneralName(
                options
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("{name}-{given}")),
            ),
            GeneralKind::HUMAN,
        );
        let color = r
            .choice([
                HairColor::Black,
                HairColor::Brown,
                HairColor::Blonde,
                HairColor::Red,
                HairColor::Gray,
            ])
            .unwrap();
        let mut sample = |low: f32, high: f32| low + (high - low) * r.f32();
        macro_rules! unit {
            ($t:ident,$lo:literal,$hi:literal) => {
                $t::new(sample($lo as f32, $hi as f32))
            };
        }
        macro_rules! health {
            () => {
                unit!(Percent, 90, 100)
            };
        }
        let head = &mut h.body.head;
        head.hair.condition = health!();
        head.hair.color = options.hair.unwrap_or(color);
        head.hair.length =
            Millimeters::new(options.length_mm.map(f32::from).unwrap_or(sample(0., 380.)));
        head.face.condition = health!();
        head.nose.condition = health!();
        head.nose.sensitivity = unit!(Percent, 65, 100);
        head.mouth.condition = health!();
        head.mouth.jaw_force = unit!(Newtons, 300, 550);
        for eye in [&mut head.eyes.left, &mut head.eyes.right] {
            eye.condition = health!();
            eye.acuity = unit!(Percent, 65, 100);
            eye.field_of_view = unit!(Degrees, 145, 170);
        }
        for ear in [&mut head.ears.left, &mut head.ears.right] {
            ear.condition = health!();
            ear.sensitivity = unit!(Percent, 75, 100);
            ear.minimum_frequency = unit!(Hertz, 20, 45);
            ear.maximum_frequency = unit!(Hertz, 14000, 20000);
        }
        let torso = &mut h.body.torso;
        torso.heart.condition = health!();
        torso.heart.rate = unit!(BeatsPerMinute, 60, 95);
        torso.heart.stroke_volume = unit!(Milliliters, 60, 85);
        torso.stomach.condition = health!();
        torso.stomach.capacity = unit!(Milliliters, 1200, 1800);
        torso.stomach.contents = Milliliters::new(sample(0., torso.stomach.capacity.value() * 0.7));
        torso.liver.condition = health!();
        torso.liver.function = health!();
        torso.intestines.condition = health!();
        torso.intestines.length = unit!(Meters, 5, 8);
        torso.intestines.fullness = unit!(Percent, 0, 65);
        for lung in [&mut torso.lungs.left, &mut torso.lungs.right] {
            lung.condition = health!();
            lung.capacity = unit!(Milliliters, 2300, 3400);
            lung.gas_exchange_efficiency = health!();
        }
        for kidney in [&mut torso.kidneys.left, &mut torso.kidneys.right] {
            kidney.condition = health!();
            kidney.filtration_rate = unit!(MillilitersPerMinute, 50, 75);
        }
        for hand in [&mut h.body.hands.left, &mut h.body.hands.right] {
            hand.condition = health!();
            hand.grip_strength = unit!(Newtons, 200, 470);
            hand.dexterity = unit!(Percent, 65, 100);
        }
        let length = sample(0.22, 0.29);
        for foot in [&mut h.body.feet.left, &mut h.body.feet.right] {
            foot.condition = health!();
            foot.balance = unit!(Percent, 75, 100);
            foot.length = Meters::new(length + sample(-0.003, 0.003));
        }
        let p = &mut h.physiology;
        p.circulation.blood_volume = unit!(Milliliters, 4200, 5600);
        p.circulation.diastolic_pressure = unit!(MillimetersOfMercury, 62, 85);
        p.circulation.systolic_pressure =
            MillimetersOfMercury::new(p.circulation.diastolic_pressure.value() + sample(33., 47.));
        p.circulation.oxygen_saturation = unit!(Percent, 96, 100);
        p.hydration.body_water = unit!(Liters, 34, 46);
        p.hydration.serum_sodium = unit!(MillimolesPerLiter, 135, 145);
        p.metabolism.blood_glucose = unit!(MillimolesPerLiter, 4, 6);
        p.metabolism.energy_reserve = unit!(Percent, 65, 100);
        p.metabolism.energy_expenditure = unit!(Watts, 65, 100);
        p.thermoregulation.core_temperature = unit!(DegreesCelsius, 36.3, 37.4);
        p.fatigue.physical = unit!(Percent, 0, 35);
        p.fatigue.mental = unit!(Percent, 0, 35);
        let b = &mut h.brain.behavioral;
        b.breathing.respiratory_rate = unit!(BreathsPerMinute, 12, 19);
        b.breathing.tidal_volume = unit!(Milliliters, 420, 570);
        b.breathing.phase = if sample(0., 1.) < 0.5 {
            BreathingPhase::Inhaling
        } else {
            BreathingPhase::Exhaling
        };
        b.autonomic.cardiac_stimulation = unit!(Percent, 0, 15);
        b.autonomic.respiratory_stimulation = unit!(Percent, 0, 15);
        let senses = &mut h.brain.perceptive.interoception;
        senses.hunger = unit!(Percent, 0, 65);
        senses.thirst = unit!(Percent, 0, 65);
        senses.sleepiness = unit!(Percent, 0, 45);
        let position = Vec2::new(sample(-380., 380.), sample(-220., 220.));
        (h, position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_and_consistent() {
        let mut a = Generator::new(17);
        let mut b = Generator::new(17);
        for _ in 0..100 {
            let (h, pos) = a.generate(&default());
            let (other, p) = b.generate(&default());
            assert_eq!((pos, h.name), (p, other.name));
            assert_eq!(h.body.torso, other.body.torso);
            assert_eq!(h.physiology.circulation, other.physiology.circulation);
            let c = h.physiology.circulation;
            assert!(c.systolic_pressure.value() > c.diastolic_pressure.value());
            let s = h.body.torso.stomach;
            assert!(s.contents.value() <= s.capacity.value());
            assert!(h.brain.perceptive.memory.entries.is_empty());
            assert_eq!(h.physiology.life_state, LifeState::Alive);
            assert_eq!(h.physiology.consciousness, Consciousness::Awake);
        }
    }
}
