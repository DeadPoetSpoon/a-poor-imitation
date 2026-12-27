//! 2D 斜俯视。只消费已授权的表面，世界的视野、转向和碰撞仍由服务器决定。
mod actors;
use super::Controls;
use actors::{Actor, Direction};
use base::{
    ObjectId, PersonPosition,
    organism::{BodyPose, Hair},
    protocol::PlayerView,
    scene::{ENTRY, PARTITION},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIZE: UVec2 = UVec2::new(320, 180);
const HALF: IVec2 = IVec2::new(160, 90);
const INK: [u8; 4] = [41, 35, 58, 255];
const GOLD: [u8; 4] = [255, 227, 99, 255];

/// X 轴向右，Z 向下，真实高度单独投影。
fn project(p: Vec3) -> IVec2 {
    vec2(p.x * 0.24, p.z * 0.115 - p.y * 0.18)
        .round()
        .as_ivec2()
}

struct Art {
    size: IVec2,
    data: Vec<u8>,
}

impl Art {
    fn load(bytes: &[u8]) -> Self {
        let image = Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::nearest(),
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect("embedded pixel art");
        Self {
            size: image.size().as_ivec2(),
            data: image.data.unwrap(),
        }
    }
    fn pixel(&self, p: IVec2) -> [u8; 4] {
        let index = (p.y * self.size.x + p.x) as usize * 4;
        self.data[index..index + 4].try_into().unwrap()
    }
}

#[derive(Resource)]
pub(crate) struct Tiles {
    meadow: Art,
    partition: Art,
    people: Art,
    image: Handle<Image>,
}

pub(crate) fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut image = Image::new_fill(
        Extent3d {
            width: SIZE.x,
            height: SIZE.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &INK,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    commands.spawn((Camera2d, Msaa::Off));
    commands.spawn((Sprite::from_image(image.clone()), Screen));
    commands.insert_resource(ClearColor(Color::srgb_u8(20, 29, 44)));
    commands.insert_resource(Tiles {
        meadow: Art::load(include_bytes!("../../art/green.png")),
        partition: Art::load(include_bytes!("../../art/partition.png")),
        people: Art::load(include_bytes!("../../art/people.png")),
        image,
    });
}

#[derive(Component)]
pub(crate) struct Screen;

struct Frame<'a>(&'a mut [u8]);
impl Frame<'_> {
    fn put(&mut self, p: IVec2, rgba: [u8; 4]) {
        if rgba[3] == 0 || p.x < 0 || p.y < 0 || p.x >= SIZE.x as i32 || p.y >= SIZE.y as i32 {
            return;
        }
        let i = (p.y as usize * SIZE.x as usize + p.x as usize) * 4;
        self.0[i..i + 4].copy_from_slice(&rgba);
    }

    fn ground(&mut self, art: &Art, origin: IVec2) {
        // 只平铺外圈草坪，远行后不会生成第二座广场。
        for (y, row) in self.0.chunks_exact_mut(SIZE.x as usize * 4).enumerate() {
            let sy = y as i32 - origin.y + art.size.y / 2;
            let sy = if (0..art.size.y).contains(&sy) {
                sy
            } else {
                sy.rem_euclid(96)
            };
            let row_start = (sy * art.size.x) as usize * 4;
            let mut sx = art.size.x / 2 - origin.x;
            let mut out = row;
            while !out.is_empty() {
                let (x, run) = if (0..art.size.x).contains(&sx) {
                    (sx, art.size.x - sx)
                } else {
                    let x = sx.rem_euclid(96);
                    (x, 96 - x)
                };
                let bytes = out.len().min(run as usize * 4);
                let start = row_start + x as usize * 4;
                out[..bytes].copy_from_slice(&art.data[start..start + bytes]);
                out = &mut out[bytes..];
                sx += (bytes / 4) as i32;
            }
        }
    }

    fn shade(&mut self, center: IVec2, rx: i32, ry: i32) {
        for y in -ry..=ry {
            for x in -rx..=rx {
                if x * x * ry * ry + y * y * rx * rx > rx * rx * ry * ry {
                    continue;
                }
                let p = center + ivec2(x, y);
                if p.x < 0 || p.y < 0 || p.x >= SIZE.x as i32 || p.y >= SIZE.y as i32 {
                    continue;
                }
                let i = (p.y as usize * SIZE.x as usize + p.x as usize) * 4;
                for (c, b) in self.0[i..i + 3].iter_mut().zip(INK) {
                    *c = ((u16::from(*c) * 3 + u16::from(b) * 2) / 5) as u8;
                }
            }
        }
    }

    fn wall(&mut self, base: IVec2, wall: &Art, fade: bool) {
        self.shade(base + ivec2(2, 0), 27, 4);
        for y in 0..wall.size.y {
            for x in 0..wall.size.x {
                if fade && (x + y) % 2 == 0 {
                    continue;
                }
                let p = ivec2(x, y);
                self.put(
                    base + p - ivec2(wall.size.x / 2, wall.size.y - 1),
                    wall.pixel(p),
                );
            }
        }
    }

    fn marker(&mut self, foot: IVec2, gaze: Vec3) {
        let dir = vec2(gaze.x, gaze.z).normalize_or_zero();
        let tip = foot + ivec2(0, -13) + (dir * vec2(18., 25.)).round().as_ivec2();
        for (radius, color) in [(1, INK), (0, GOLD)] {
            for step in -4_i32..=4 {
                let offset = dir.perp() * step as f32 - dir * step.abs() as f32;
                for dx in -radius..=radius {
                    for dy in -radius..=radius {
                        self.put(tip + offset.round().as_ivec2() + ivec2(dx, dy), color);
                    }
                }
            }
        }
        // 右侧刻度随抬头、低头变化。
        if gaze.y.abs() > 0.2 {
            for y in -5..=5 {
                self.put(foot + ivec2(12, y - 18), INK);
            }
            for x in 11..=13 {
                self.put(foot + ivec2(x, -18 - (gaze.y * 5.).round() as i32), GOLD);
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Follow {
    offset: Vec2,
    last: Option<Vec3>,
    stride: f32,
    facing: Direction,
    ready: bool,
}
type Replica<'a> = (&'a ObjectId, &'a PersonPosition, &'a BodyPose, &'a Hair);

pub(crate) fn draw(
    view: Query<Ref<PlayerView>>,
    people: Query<Replica>,
    (mode, time): (Res<Controls>, Res<Time<Real>>),
    (tiles, mut images): (Res<Tiles>, ResMut<Assets<Image>>),
    mut follow: Local<Follow>,
    window: Single<&Window>,
    mut screen: Single<(&mut Transform, &mut Visibility), With<Screen>>,
) {
    let current = view.single().ok();
    let me = current.as_ref().and_then(|v| v.character.as_ref());
    let creator = current.as_ref().is_some_and(|v| v.creator);
    let overview = creator && (mode.panning || me.is_none());
    let (transform, visibility) = &mut *screen;
    if !overview && !me.is_some_and(|m| m.sight.awake) {
        **visibility = Visibility::Hidden;
        *follow = Follow::default();
        return;
    }
    let scale = (window.physical_size().as_vec2() / SIZE.as_vec2()).min_element();
    let scale = if scale >= 1. { scale.floor() } else { scale };
    transform.scale = Vec3::splat(scale / window.scale_factor());
    let player = me.map_or(ENTRY, |m| {
        if creator {
            m.position
        } else {
            ENTRY + m.position
        }
    });
    let gaze = me.map_or(Vec3::NEG_Z, |m| m.sight.gaze * Vec3::NEG_Z);
    let desired = vec2(gaze.x, gaze.z).normalize_or_zero() * vec2(56., 47.);
    let idle = follow.ready && follow.offset == desired;
    if !overview
        && idle
        && **visibility == Visibility::Visible
        && !mode.is_changed()
        && current.as_ref().is_some_and(|v| !v.is_changed())
    {
        return;
    }
    **visibility = Visibility::Visible;
    let origin = if overview {
        follow.ready = false;
        HALF - project(if mode.panning {
            mode.location
        } else {
            Vec3::Z * 330.
        })
    } else {
        let dt = time.delta_secs().min(0.1);
        follow.offset = if !follow.ready || follow.offset.distance(desired) < 0.25 {
            desired
        } else {
            follow.offset.lerp(desired, 1. - (-10. * dt).exp())
        };
        if !mode.free || !follow.ready {
            follow.facing = Direction::from(gaze);
        }
        follow.ready = true;
        if let Some(last) = follow.last {
            follow.stride += player.distance(last);
        }
        follow.last = Some(player);
        HALF - project(player) - follow.offset.round().as_ivec2()
    };
    let mut image = images.get_mut(&tiles.image).unwrap();
    let mut frame = Frame(image.data.as_mut().unwrap());
    frame.ground(&tiles.meadow, origin);
    let mut actors = Vec::new();
    if overview {
        for (id, pos, body, hair) in &people {
            actors.push(Actor::whole(
                pos.0,
                Direction::from(body.rotation * Vec3::NEG_Z),
                if me.is_some_and(|m| m.id == *id) {
                    5
                } else {
                    actors::style(hair.color)
                },
                0,
            ));
        }
    } else if let Some(me) = me {
        let stride = if me.moving {
            [0, 1, 0, 2][(follow.stride / 19.) as usize % 4]
        } else {
            0
        };
        actors.push(Actor::whole(player, follow.facing, 5, stride));
        let eye = player + Vec3::Y * base::scene::EYE_HEIGHT;
        actors.extend(
            me.sight
                .surfaces
                .iter()
                .filter_map(|group| Actor::visible(eye, group)),
        );
    }
    actors.sort_by(|a, b| a.position.z.total_cmp(&b.position.z));
    let wall = origin + project(PARTITION.center * Vec3::new(1., 0., 1.));
    let hero = origin + project(player);
    let fade = !overview && (hero.x - wall.x).abs() < 36 && (wall.y - 43..wall.y).contains(&hero.y);
    let mut drawn = false;
    for actor in actors {
        if !drawn && actor.position.z >= PARTITION.center.z {
            frame.wall(wall, &tiles.partition, fade);
            drawn = true;
        }
        actor.draw(&mut frame, origin, &tiles.people);
    }
    if !drawn {
        frame.wall(wall, &tiles.partition, fade);
    }
    if !overview {
        frame.marker(hero, gaze);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_keeps_depth_and_elevation_separate() {
        assert_eq!(project(Vec3::X * 100.), ivec2(24, 0));
        assert_eq!(project(Vec3::Z * 200.), ivec2(0, 23));
        assert_eq!(project(Vec3::Y * 100.), ivec2(0, -18));
        assert_eq!(project(ENTRY), ivec2(0, 76));
    }

    #[test]
    fn embedded_art_matches_canvas_and_animation_layout() {
        let people = Art::load(include_bytes!("../../art/people.png"));
        let wall = Art::load(include_bytes!("../../art/partition.png"));
        let meadow = Art::load(include_bytes!("../../art/green.png"));
        assert_eq!(people.size, ivec2(6 * 22, 9 * 32));
        assert_eq!(wall.size, ivec2(52, 42));
        assert_eq!(meadow.size, ivec2(768, 576));
        for art in [people, wall, meadow] {
            assert_eq!(art.data.len(), (art.size.x * art.size.y * 4) as usize);
        }
    }

    #[test]
    fn scroll_across_meadow_edges_keeps_the_plaza_unique() {
        let art = Art::load(include_bytes!("../../art/green.png"));
        let mut data = vec![0; (SIZE.x * SIZE.y * 4) as usize];
        for start in [-1000, -2, 0, 767, 900] {
            Frame(&mut data).ground(&art, art.size / 2 - ivec2(start, 0));
            for x in 0..SIZE.x as usize {
                let sx = start + x as i32;
                let wrapped = if (0..art.size.x).contains(&sx) {
                    sx
                } else {
                    sx.rem_euclid(96)
                };
                assert_eq!(data[x * 4..x * 4 + 4], art.pixel(ivec2(wrapped, 0)));
            }
        }
    }
}
