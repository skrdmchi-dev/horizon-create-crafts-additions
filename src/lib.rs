//! Create Crafts & Additions 1.7.3 by MRH (MIT).
//! Standalone Horizon native mod connecting to `physblock::api`.

pub(crate) mod accumulator;
mod charge;
pub(crate) mod coil;
mod network;
mod power;
pub(crate) mod pump;
mod relay;
pub(crate) mod rotor;
pub(crate) mod servo;
mod wires;

pub(crate) mod api {
    pub use physblock::api::*;
    pub(crate) fn vec_of(d: mod_api::Direction) -> crate::glamx::IVec3 {
        match d {
            mod_api::Direction::Down => crate::glamx::IVec3::NEG_Y,
            mod_api::Direction::Up => crate::glamx::IVec3::Y,
            mod_api::Direction::North => crate::glamx::IVec3::NEG_Z,
            mod_api::Direction::South => crate::glamx::IVec3::Z,
            mod_api::Direction::West => crate::glamx::IVec3::NEG_X,
            mod_api::Direction::East => crate::glamx::IVec3::X,
        }
    }
    pub(crate) fn opposite(d: mod_api::Direction) -> mod_api::Direction {
        match d {
            mod_api::Direction::Down => mod_api::Direction::Up,
            mod_api::Direction::Up => mod_api::Direction::Down,
            mod_api::Direction::North => mod_api::Direction::South,
            mod_api::Direction::South => mod_api::Direction::North,
            mod_api::Direction::West => mod_api::Direction::East,
            mod_api::Direction::East => mod_api::Direction::West,
        }
    }
}

use crate::api::fluids::Fluid;
use crate::api::kinetics::{KineticBlock, Part, attach};
use crate::api::vec_of;
use crate::plotsrv::with_prop;
use glamx::IVec3;
use mod_api::{
    self, BlockEntityPart, BlockPart, BlockState, EntityWrite, Hooks, HostTransaction, InsideEffect,
    InteractionResult, Registrar, RegistrationContext, ServerHost, Transaction,
};
use std::sync::Mutex;

pub(crate) struct Addon;
impl Addon {
    pub(crate) fn on(&self) -> bool {
        true
    }
}
pub(crate) const ADDON: Addon = Addon;

pub(crate) const ROLLING_MILL: &str = "createaddition:rolling_mill";
pub(crate) const ROLLING: &str = "createaddition:rolling";
pub(crate) const BURNING: &str = "createaddition:liquid_burning";
pub(crate) const CHARGING: &str = "createaddition:charging";
pub(crate) const LIQUID_BURNER: &str = "createaddition:liquid_blaze_burner";
pub(crate) const STRAW: &str = "createaddition:straw";
const BARBED_WIRE: &str = "createaddition:barbed_wire";
const CAKES: [&str; 2] = ["createaddition:chocolate_cake", "createaddition:honey_cake"];

pub(crate) mod glamx {
    use std::ops::{Add, Div, Mul, Neg, Sub};

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct IVec3 {
        pub x: i32,
        pub y: i32,
        pub z: i32,
    }
    impl IVec3 {
        pub const ZERO: Self = Self::new(0, 0, 0);
        pub const ONE: Self = Self::new(1, 1, 1);
        pub const X: Self = Self::new(1, 0, 0);
        pub const NEG_X: Self = Self::new(-1, 0, 0);
        pub const Y: Self = Self::new(0, 1, 0);
        pub const NEG_Y: Self = Self::new(0, -1, 0);
        pub const Z: Self = Self::new(0, 0, 1);
        pub const NEG_Z: Self = Self::new(0, 0, -1);
        pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
        pub const fn from_array(a: [i32; 3]) -> Self { Self::new(a[0], a[1], a[2]) }
        pub const fn to_array(self) -> [i32; 3] { [self.x, self.y, self.z] }
        pub const fn abs(self) -> Self { Self::new(self.x.abs(), self.y.abs(), self.z.abs()) }
        pub const fn element_sum(self) -> i32 { self.x + self.y + self.z }
        pub const fn dot(self, o: Self) -> i32 { self.x * o.x + self.y * o.y + self.z * o.z }
        pub const fn cross(self, o: Self) -> Self {
            Self::new(
                self.y * o.z - self.z * o.y,
                self.z * o.x - self.x * o.z,
                self.x * o.y - self.y * o.x,
            )
        }
        pub fn as_dvec3(self) -> DVec3 { DVec3::new(self.x as f64, self.y as f64, self.z as f64) }
    }
    impl Add for IVec3 { type Output = Self; fn add(self, r: Self) -> Self { Self::new(self.x + r.x, self.y + r.y, self.z + r.z) } }
    impl Sub for IVec3 { type Output = Self; fn sub(self, r: Self) -> Self { Self::new(self.x - r.x, self.y - r.y, self.z - r.z) } }
    impl std::ops::AddAssign for IVec3 { fn add_assign(&mut self, r: Self) { *self = *self + r; } }
    impl std::ops::SubAssign for IVec3 { fn sub_assign(&mut self, r: Self) { *self = *self - r; } }
    impl Neg for IVec3 { type Output = Self; fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) } }
    impl Mul<i32> for IVec3 { type Output = Self; fn mul(self, k: i32) -> Self { Self::new(self.x * k, self.y * k, self.z * k) } }
    impl Mul<IVec3> for i32 { type Output = IVec3; fn mul(self, v: IVec3) -> IVec3 { v * self } }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct DVec3 {
        pub x: f64,
        pub y: f64,
        pub z: f64,
    }
    impl DVec3 {
        pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
        pub const X: Self = Self::new(1.0, 0.0, 0.0);
        pub const Y: Self = Self::new(0.0, 1.0, 0.0);
        pub const Z: Self = Self::new(0.0, 0.0, 1.0);
        pub const fn new(x: f64, y: f64, z: f64) -> Self { Self { x, y, z } }
        pub const fn splat(v: f64) -> Self { Self::new(v, v, v) }
        pub const fn from_array(a: [f64; 3]) -> Self { Self::new(a[0], a[1], a[2]) }
        pub const fn to_array(self) -> [f64; 3] { [self.x, self.y, self.z] }
        pub fn length(self) -> f64 { (self.x * self.x + self.y * self.y + self.z * self.z).sqrt() }
        pub fn length_squared(self) -> f64 { self.x * self.x + self.y * self.y + self.z * self.z }
        pub fn distance(self, o: Self) -> f64 { (self - o).length() }
        pub fn distance_squared(self, o: Self) -> f64 { (self - o).length_squared() }
        pub fn normalize_or_zero(self) -> Self {
            let l = self.length();
            if l > 1e-12 { self / l } else { Self::ZERO }
        }
        pub fn dot(self, o: Self) -> f64 { self.x * o.x + self.y * o.y + self.z * o.z }
        pub fn cross(self, o: Self) -> Self {
            Self::new(
                self.y * o.z - self.z * o.y,
                self.z * o.x - self.x * o.z,
                self.x * o.y - self.y * o.x,
            )
        }
        pub fn lerp(self, o: Self, t: f64) -> Self { self + (o - self) * t }
    }
    impl Add for DVec3 { type Output = Self; fn add(self, r: Self) -> Self { Self::new(self.x + r.x, self.y + r.y, self.z + r.z) } }
    impl Add<f64> for DVec3 { type Output = Self; fn add(self, k: f64) -> Self { Self::new(self.x + k, self.y + k, self.z + k) } }
    impl Sub for DVec3 { type Output = Self; fn sub(self, r: Self) -> Self { Self::new(self.x - r.x, self.y - r.y, self.z - r.z) } }
    impl Sub<f64> for DVec3 { type Output = Self; fn sub(self, k: f64) -> Self { Self::new(self.x - k, self.y - k, self.z - k) } }
    impl Neg for DVec3 { type Output = Self; fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) } }
    impl Mul<f64> for DVec3 { type Output = Self; fn mul(self, k: f64) -> Self { Self::new(self.x * k, self.y * k, self.z * k) } }
    impl Mul<DVec3> for f64 { type Output = DVec3; fn mul(self, v: DVec3) -> DVec3 { v * self } }
    impl Div<f64> for DVec3 { type Output = Self; fn div(self, k: f64) -> Self { Self::new(self.x / k, self.y / k, self.z / k) } }
}

pub(crate) mod cfg {
    #[derive(Clone, Copy)]
    pub(crate) struct IntCfg(pub i32);
    impl IntCfg { pub(crate) const fn get(self) -> i32 { self.0 } }
    #[derive(Clone, Copy)]
    pub(crate) struct FloatCfg(pub f32);
    impl FloatCfg { pub(crate) const fn get(self) -> f32 { self.0 } }
    #[derive(Clone, Copy)]
    pub(crate) struct BoolCfg(pub bool);
    impl BoolCfg { pub(crate) const fn get(self) -> bool { self.0 } }

    pub(crate) const CRAFTS_BARBED_WIRE_DAMAGE: FloatCfg = FloatCfg(2.0);
    pub(crate) const CRAFTS_FE_AT_MAX_RPM: IntCfg = IntCfg(480);
    pub(crate) const CRAFTS_MAX_STRESS: IntCfg = IntCfg(16384);
    pub(crate) const CRAFTS_MOTOR_RANGE: IntCfg = IntCfg(256);
    pub(crate) const CRAFTS_MOTOR_LEAST: IntCfg = IntCfg(8);
    pub(crate) const CRAFTS_MOTOR_IN: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_MOTOR_CAPACITY: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ALTERNATOR_OUT: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ALTERNATOR_CAPACITY: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ALTERNATOR_EFFICIENCY: FloatCfg = FloatCfg(0.75);
    pub(crate) const CRAFTS_NETWORK_BUFFER: IntCfg = IntCfg(80000);
    pub(crate) const CRAFTS_SMALL_IN: IntCfg = IntCfg(1000);
    pub(crate) const CRAFTS_SMALL_OUT: IntCfg = IntCfg(1000);
    pub(crate) const CRAFTS_SMALL_LENGTH: IntCfg = IntCfg(16);
    pub(crate) const CRAFTS_LIGHT_USE: IntCfg = IntCfg(1);
    pub(crate) const CRAFTS_LARGE_IN: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_LARGE_OUT: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_LARGE_LENGTH: IntCfg = IntCfg(32);
    pub(crate) const CRAFTS_PASSIVE_IO: BoolCfg = BoolCfg(true);
    pub(crate) const CRAFTS_COIL_IN: IntCfg = IntCfg(10000);
    pub(crate) const CRAFTS_COIL_RATE: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_COIL_RECIPE_RATE: IntCfg = IntCfg(2000);
    pub(crate) const CRAFTS_COIL_CAPACITY: IntCfg = IntCfg(40000);
    pub(crate) const CRAFTS_COIL_HURT_ENERGY: IntCfg = IntCfg(1000);
    pub(crate) const CRAFTS_COIL_RANGE: IntCfg = IntCfg(3);
    pub(crate) const CRAFTS_COIL_HURT_MOB: IntCfg = IntCfg(3);
    pub(crate) const CRAFTS_COIL_SHOCK_MOB: IntCfg = IntCfg(20);
    pub(crate) const CRAFTS_COIL_HURT_PLAYER: IntCfg = IntCfg(2);
    pub(crate) const CRAFTS_COIL_SHOCK_PLAYER: IntCfg = IntCfg(20);
    pub(crate) const CRAFTS_COIL_COOLDOWN: IntCfg = IntCfg(20);
    pub(crate) const CRAFTS_ACCUMULATOR_IN: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ACCUMULATOR_OUT: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ACCUMULATOR_CAPACITY: IntCfg = IntCfg(2000000);
    pub(crate) const CRAFTS_ACCUMULATOR_HEIGHT: IntCfg = IntCfg(5);
    pub(crate) const CRAFTS_PUMP_RANGE: IntCfg = IntCfg(256);
    pub(crate) const CRAFTS_PUMP_FE: IntCfg = IntCfg(120);
    pub(crate) const CRAFTS_PUMP_IN: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_PUMP_CAPACITY: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_ROTORS_MOST: IntCfg = IntCfg(16);
    pub(crate) const CRAFTS_ROTOR_STRESS: IntCfg = IntCfg(16384);
    pub(crate) const CRAFTS_MOTOR_TERMINAL_RANGE: IntCfg = IntCfg(256);
    pub(crate) const CRAFTS_MOTOR_TERMINAL_RATIO: FloatCfg = FloatCfg(0.9);
    pub(crate) const CRAFTS_MOTOR_TERMINAL_IN: IntCfg = IntCfg(20000);
    pub(crate) const CRAFTS_MOTOR_TERMINAL_CAPACITY: IntCfg = IntCfg(40000);
    pub(crate) const CRAFTS_GENERATOR_TERMINAL_EFFICIENCY: FloatCfg = FloatCfg(0.9);
    pub(crate) const CRAFTS_GENERATOR_TERMINAL_OUT: IntCfg = IntCfg(20000);
    pub(crate) const CRAFTS_GENERATOR_TERMINAL_CAPACITY: IntCfg = IntCfg(40000);
    pub(crate) const CRAFTS_AMULET_WORKS: BoolCfg = BoolCfg(true);
    pub(crate) const CRAFTS_AMULET_RATE: IntCfg = IntCfg(2);
    pub(crate) const CRAFTS_CAPACITOR_CAPACITY: IntCfg = IntCfg(5000);
    pub(crate) const CRAFTS_CAPACITOR_RATE: IntCfg = IntCfg(500);
}

pub(crate) mod kinetics {
    use crate::glamx::IVec3;
    pub(crate) const BEARING_TOP: &str = "create:block/bearing/top";
    pub(crate) fn block_of(state: &str) -> &str { physblock::api::State::new(state).id() }
    pub(crate) fn prop<'a>(state: &'a str, key: &str) -> Option<&'a str> { physblock::api::State::new(state).get(key) }
    pub(crate) fn axis_sign(d: IVec3) -> (usize, i32) {
        if d.x != 0 { (0, d.x.signum()) } else if d.y != 0 { (1, d.y.signum()) } else { (2, d.z.signum()) }
    }
    pub(crate) fn unit(axis: usize) -> IVec3 {
        match axis { 0 => IVec3::X, 1 => IVec3::Y, _ => IVec3::Z }
    }
    pub(crate) fn bearing_angle(body: u64, pos: IVec3, axis: usize, dir: i32) -> f32 {
        physblock::api::bearings::angle(body, pos.to_array(), axis, dir)
    }
}

pub(crate) mod mech {
    use crate::glamx::{DVec3, IVec3};
    pub(crate) fn facing_name(axis: usize, sign: i32) -> &'static str {
        match (axis, sign >= 0) {
            (0, true) => "east", (0, false) => "west",
            (1, true) => "up",   (1, false) => "down",
            (_, true) => "south", _ => "north",
        }
    }
    pub(crate) fn look_vec(yaw: f32, pitch: f32) -> DVec3 {
        let (yr, pr) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
        DVec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos())
    }
    pub(crate) fn nearest_dir(v: DVec3) -> IVec3 {
        let (ax, ay, az) = (v.x.abs(), v.y.abs(), v.z.abs());
        if ax >= ay && ax >= az { IVec3::new(if v.x >= 0.0 { 1 } else { -1 }, 0, 0) }
        else if ay >= ax && ay >= az { IVec3::new(0, if v.y >= 0.0 { 1 } else { -1 }, 0) }
        else { IVec3::new(0, 0, if v.z >= 0.0 { 1 } else { -1 }) }
    }
    pub(crate) fn clockwise(v: IVec3, axis: usize) -> IVec3 {
        match axis {
            0 => IVec3::new(v.x, v.z, -v.y),
            1 => IVec3::new(-v.z, v.y, v.x),
            _ => IVec3::new(v.y, -v.x, v.z),
        }
    }
    pub(crate) fn pump_placement(level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<mod_api::BlockState>> {
        physblock::api::pump_placement(level, e)
    }
    pub(crate) fn pillar(level: &dyn mod_api::LevelHost, e: &mod_api::StateForPlacementEvent<'_>) -> Option<String> {
        physblock::api::pillar_placement(level, e)
    }
}

pub(crate) mod plotsrv {
    use crate::glamx::IVec3;
    pub(crate) fn with_prop(state: &str, key: &str, value: &str) -> String {
        physblock::api::State::new(state).with(key, value)
    }
    pub(crate) fn direction_name(d: IVec3) -> &'static str {
        match (d.x, d.y, d.z) {
            (0, -1, 0) => "down",
            (0, 1, 0) => "up",
            (0, 0, -1) => "north",
            (0, 0, 1) => "south",
            (-1, 0, 0) => "west",
            _ => "east",
        }
    }
}

pub(crate) mod fluids {
    use crate::glamx::IVec3;
    pub(crate) fn placed_in_water(level: &dyn mod_api::LevelHost, pos: IVec3) -> bool {
        physblock::api::placed_in_water(level, pos.to_array())
    }
}

pub(crate) mod plot {
    use crate::glamx::{DVec3, IVec3};
    pub(crate) fn in_area(x: i32, z: i32) -> bool { physblock::api::bodies::in_plot(x, z) }
    pub(crate) fn seen_center(p: IVec3) -> DVec3 { DVec3::from_array(physblock::api::bodies::seen_center(p.to_array())) }
}

pub(crate) mod create {
    use crate::glamx::DVec3;
    pub(crate) fn game_time(draw: &dyn mod_api::BlockEntityDrawContext) -> i64 { physblock::api::game_time(draw) }
    pub(crate) fn sneaking(host: &dyn mod_api::ServerHost, entity_id: i32) -> bool { physblock::api::sneaking(host, entity_id) }
    pub(crate) fn play_at_pub(host: &mut dyn mod_api::ServerHost, dim: &str, sound: &str, c: DVec3, volume: f32, pitch: f32) {
        physblock::api::play_at(host, dim, sound, c.to_array(), volume, pitch);
    }
}

pub(crate) mod fx {
    use mod_api::{EntityRef, ServerHost};
    pub(crate) fn rand() -> f64 { physblock::api::rand() }
    pub(crate) fn hurt_typed(
        host: &mut dyn ServerHost,
        ent: EntityRef,
        ty: &str,
        fallback: &str,
        amount: f32,
        direct: Option<EntityRef>,
        causing: Option<EntityRef>,
    ) -> Option<bool> {
        let known = host.registry_entry("minecraft:damage_type", ty).is_some();
        ent.hurt(host, if known { ty } else { fallback }, amount, direct, causing)
    }
}

pub(crate) mod sounds {
    use mod_api::{LevelRef, ServerHost, SoundSource};
    pub(crate) fn play(host: &mut dyn ServerHost, level: LevelRef, sound: &str, at: [f64; 3], source: SoundSource, volume: f32, pitch: f32) {
        physblock::api::play_sound(host, level, sound, at, source, volume, pitch);
    }
}

pub(crate) mod transport {
    use crate::glamx::IVec3;
    use mod_api::{Direction, Host, LevelRef};
    pub(crate) fn dir_of(v: IVec3) -> Option<Direction> {
        Some(match (v.x, v.y, v.z) {
            (0, -1, 0) => Direction::Down,
            (0, 1, 0) => Direction::Up,
            (0, 0, -1) => Direction::North,
            (0, 0, 1) => Direction::South,
            (-1, 0, 0) => Direction::West,
            (1, 0, 0) => Direction::East,
            _ => return None,
        })
    }
    pub(crate) fn state_at(host: &dyn Host, level: LevelRef, pos: IVec3) -> String {
        level.block_state(host, pos.to_array()).and_then(|b| host.block_state_string(b)).unwrap_or_default()
    }
}

pub(crate) mod package {
    use mod_api::text::TextStyle;
    use mod_api::{Compound, ItemStack, Tag};
    struct Raw<'a>(&'a str);
    impl mod_api::Component for Raw<'_> {
        type Value = Tag;
        fn id(&self) -> &str { self.0 }
        fn decode(&self, value: &Tag) -> Option<Tag> { Some(value.clone()) }
        fn encode(&self, value: Tag) -> Tag { value }
    }
    pub(crate) fn own(stack: &ItemStack, id: &str) -> Option<Tag> {
        stack.components().and_then(|c| c.as_nbt().iter().find(|(k, _)| k.to_string_lossy() == id).map(|(_, v)| v.clone()))
    }
    pub(crate) fn color(c: &str) -> TextStyle {
        let mut s = TextStyle::default();
        s.color = Some(c.into());
        s
    }
    pub(crate) fn set_component(stack: &mut ItemStack, id: &str, value: Option<Tag>) {
        match value {
            Some(v) => {
                let mut patch = Compound::new();
                patch.insert(id.into(), v);
                let _ = stack.apply_components(&patch);
            }
            None => {
                stack.remove(&Raw(id));
            }
        }
    }
}

pub(crate) mod machines {
    pub(crate) fn replaceable(block: &str) -> bool { physblock::api::replaceable(block) }
}
pub(crate) mod vault {
    pub(crate) fn replaceable(block: &str) -> bool { physblock::api::replaceable(block) }
}

pub(crate) mod portable {
    use crate::glamx::IVec3;
    pub(crate) fn preferred(has_shaft: &dyn Fn(IVec3) -> bool) -> Option<IVec3> {
        let dirs = [IVec3::NEG_Z, IVec3::Z, IVec3::NEG_X, IVec3::X];
        let mut found = None;
        for d in dirs {
            if has_shaft(d) {
                if found.is_some() { return None; }
                found = Some(d);
            }
        }
        found
    }
}

pub(crate) mod txundo {
    use mod_api::ServerHost;
    pub(crate) fn settle(host: &mut dyn ServerHost, dim: &str, pos: [i32; 3]) {
        physblock::api::tx_settle(host, dim, pos);
    }
    pub(crate) fn record<U: FnOnce() + Send + 'static>(
        host: &mut dyn ServerHost,
        dim: &str,
        pos: [i32; 3],
        snapshot: impl FnOnce() -> Option<U>,
    ) {
        physblock::api::tx_record(host, dim, pos, snapshot);
    }
}

pub(crate) mod processing {
    use crate::coil::Charging;
    use crate::glamx::IVec3;
    use mod_api::{Compound, InteractionResult, ItemStack, LevelRef, ServerHost};

    pub(crate) fn drop_all(host: &mut dyn ServerHost, level: LevelRef, pos: IVec3, items: Vec<ItemStack>) {
        physblock::api::drop_all(host, level, pos.to_array(), items);
    }
    pub(crate) fn mill_tick(host: &mut dyn ServerHost, dim: &str, level: LevelRef, pos: IVec3, nbt: &mut Compound, rolls: bool) -> bool {
        physblock::api::mill_tick(host, dim, level, pos.to_array(), nbt, rolls)
    }
    pub(crate) fn mill_take(host: &mut dyn ServerHost, click: &mod_api::BlockClick<'_>) -> Option<InteractionResult> {
        physblock::api::mill_take(host, click)
    }
    pub(crate) fn mill_destroyed(host: &mut dyn ServerHost, dim: &str, level: LevelRef, pos: IVec3) {
        physblock::api::mill_destroyed(host, dim, level, pos.to_array());
    }
    pub(crate) fn charging(host: &dyn ServerHost, input: &ItemStack) -> Option<Charging> {
        for r in host.recipes_of_type(crate::CHARGING).iter() {
            let j = &r.json;
            let Some(ing) = j.get("input").and_then(|v| host.recipe_ingredient(&v.to_string()).ok().flatten()) else { continue };
            if !ing.test(host, input) {
                continue;
            }
            let Some(result) = j.get("result").and_then(|v| host.recipe_result(&v.to_string()).ok().flatten()) else { continue };
            let energy = j.get("energy").and_then(|v| v.as_i64()).unwrap_or(1000) as i32;
            let rate = j.get("maxChargeRate").and_then(|v| v.as_i64()).unwrap_or(200) as i32;
            return Some(Charging { energy, rate, result });
        }
        None
    }
}

pub(crate) mod advancements {
    use mod_api::{Compound, LevelRef, ServerHost};
    pub(crate) fn pump_speed_changed(_host: &dyn ServerHost, _level: LevelRef, _pos: [i32; 3], _nbt: &mut Compound, _speed: f64) -> bool {
        false
    }
}

pub(crate) fn level_of(host: &dyn mod_api::Host, dim: &str) -> Option<mod_api::LevelRef> {
    physblock::api::level_of(host, dim)
}

pub(crate) fn dir_from_vec(d: IVec3) -> mod_api::Direction {
    match (d.x, d.y, d.z) {
        (0, -1, 0) => mod_api::Direction::Down,
        (0, 1, 0) => mod_api::Direction::Up,
        (0, 0, -1) => mod_api::Direction::North,
        (0, 0, 1) => mod_api::Direction::South,
        (-1, 0, 0) => mod_api::Direction::West,
        _ => mod_api::Direction::East,
    }
}

fn register_all(r: &mut dyn Registrar) {
    for kind in [ROLLING, BURNING, CHARGING] {
        r.register_recipe_type(kind);
        r.register_raw_recipe_serializer(kind, kind);
    }
    power::register(r);
    rotor::register(r);
    charge::register(r);
    pump::register(r);
    servo::register(r);
    for f in ["seed_oil", "bioethanol"] {
        let fluid = Fluid::new(&format!("createaddition:fluid/{f}_still")).flow(&format!("createaddition:fluid/{f}_flow"));
        crate::api::fluids::world(&format!("createaddition:{f}"), fluid);
    }
    crate::api::fluids::register_tank(LIQUID_BURNER);
    wires::register(r);
    relay::register(r);
    coil::register(r);
    accumulator::register(r);
    KineticBlock::new(ROLLING_MILL)
        .stress_impact(8.0)
        .hide_shafts()
        .part(Part::along_axis("create:block/shaft"))
        .part(Part::along_axis("create:block/shaft").speed(-1.0).raised(0.25))
        .define();
    let ty = r.block_entity_type(ROLLING_MILL).blocks(&[ROLLING_MILL]).build();
    attach(r, &ty);
    if let Err(e) = r.block_entity_part(&ty, RollingMill) {
        eprintln!("createaddition: rolling mill not registered: {e:?}");
    }
    let key = r.block_key(BARBED_WIRE);
    r.block_part(key, BarbedWire);
    for id in CAKES {
        let key = r.block_key(id);
        r.block_part(key, Cake);
    }
}

struct RollingMill;

#[mod_api::horizon_part]
impl BlockEntityPart for RollingMill {
    fn block_entity_tick(&self, host: &mut dyn ServerHost, e: &mut mod_api::BlockEntityTickEvent<'_>) {
        *e.reply = mod_api::BlockEntityTickReply::Unchanged;
        let dim = host.dimension().to_owned();
        let Some(level) = crate::level_of(&*host, &dim) else { return };
        if processing::mill_tick(host, &dim, level, IVec3::from_array(e.pos), &mut e.entity.nbt, true) {
            *e.reply = mod_api::BlockEntityTickReply::Changed;
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for RollingMill {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let c = &e.context;
        let pos = IVec3::new(c.pos.x, c.pos.y, c.pos.z);
        let shaft = |d: IVec3| {
            let s = level.block_state((pos + d).to_array()).and_then(|b| level.state_string(b));
            s.is_some_and(|s| physblock::api::kinetics::has_port(&s, dir_from_vec(-d)))
        };
        let facing = crate::portable::preferred(&shaft).unwrap_or_else(|| -ahead(c.yaw));
        let (axis, sign) = kinetics::axis_sign(facing);
        level.block_state_id(&with_prop(&level.state_string(e.state)?, "facing", mech::facing_name(axis, sign))).map(Some)
    }

    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseItemOnEvent<'_>) -> Option<InteractionResult> {
        if e.click.stack.is_some_and(|s| s.item().id(&*host).to_string() == "create:wrench") {
            return None;
        }
        processing::mill_take(host, e.click)
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        processing::mill_take(host, e.click)
    }

    fn on_destroyed_by_player(&self, host: &mut dyn ServerHost, e: &mut mod_api::OnDestroyedByPlayerEvent<'_>) -> Option<bool> {
        let level = host.player(e.player)?.entity().level(&*host)?;
        let dim = level.dimension().id(&*host)?.to_string();
        processing::mill_destroyed(host, &dim, level, IVec3::from_array(e.pos));
        None
    }
}

pub(crate) fn ahead(yaw: f32) -> IVec3 {
    let mut look = mech::look_vec(yaw, 0.0);
    look.y = 0.0;
    mech::nearest_dir(look)
}

struct BarbedWire;

fn wire_placed(face: IVec3, ahead: IVec3, sneaking: bool) -> (IVec3, bool) {
    if face.y == 0 {
        (-face, true)
    } else if sneaking {
        (IVec3::new(-ahead.z, 0, ahead.x), false)
    } else {
        (ahead, false)
    }
}

static PRICKED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn clear_server() {
    network::clear();
    pump::clear();
    servo::clear();
    coil::clear();
    accumulator::clear();
    rotor::clear();
}

pub(crate) fn short(n: i32) -> String {
    match n {
        1_000_000_000.. => format!("{:.1}G", (f64::from(n) / 1e8).round() / 10.0),
        1_000_000.. => format!("{:.1}M", (f64::from(n) / 1e5).round() / 10.0),
        1000.. => format!("{:.1}K", (f64::from(n) / 1e2).round() / 10.0),
        _ => n.to_string(),
    }
}

pub(crate) fn trial(host: &mut dyn ServerHost, f: impl FnOnce(&mut dyn ServerHost, &Transaction) -> u32) -> u32 {
    let mut n = 0;
    let _ = host.transaction(|h, tx| {
        n = f(h, tx);
        Err::<(), ()>(())
    });
    n
}

pub(crate) fn commit(host: &mut dyn ServerHost, f: impl FnOnce(&mut dyn ServerHost, &Transaction) -> u32) -> u32 {
    host.transaction(|h, tx| Ok::<u32, ()>(f(h, tx))).unwrap_or(0)
}

fn tick_server(host: &mut dyn ServerHost) {
    network::tick();
    accumulator::server_tick(host);
    rotor::server_tick(host);
    let mut all = std::mem::take(&mut *PRICKED.lock().unwrap_or_else(|e| e.into_inner()));
    all.dedup();
    for id in all {
        let Some(ent) = host.entity(id) else { continue };
        let Some(level) = ent.level(&*host) else { continue };
        let amount = crate::cfg::CRAFTS_BARBED_WIRE_DAMAGE.get();
        if crate::fx::hurt_typed(host, ent, "createaddition:barbed_wire", "minecraft:generic", amount, None, None) == Some(true)
            && let Some(at) = ent.position(&*host)
        {
            crate::sounds::play(host, level, "minecraft:entity.player.hurt_sweet_berry_bush", at, mod_api::SoundSource::Neutral, 1.0, 1.0);
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for BarbedWire {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let c = &e.context;
        let (facing, stands) = wire_placed(vec_of(c.face), ahead(c.yaw), c.sneaking);
        let (axis, sign) = kinetics::axis_sign(facing);
        let yes = |b: bool| if b { "true" } else { "false" };
        let wet = crate::fluids::placed_in_water(level, IVec3::new(c.pos.x, c.pos.y, c.pos.z));
        let s = with_prop(&level.state_string(e.state)?, "facing", mech::facing_name(axis, sign));
        level.block_state_id(&with_prop(&with_prop(&s, "vertical", yes(stands)), "waterlogged", yes(wet))).map(Some)
    }

    fn entity_inside(&self, host: &mut dyn mod_api::LevelRandomHost, e: &mut mod_api::EntityInsideEvent<'_>) {
        if !ADDON.on() {
            return;
        }
        e.effects.run_before(InsideEffect::Freeze, EntityWrite::StuckIn([0.25, 0.05, 0.25]));
        if !host.is_client_side() && host.swept_entity().is_some_and(|s| s.living && s.position != s.previous_position) {
            PRICKED.lock().unwrap_or_else(|e| e.into_inner()).push(e.entity as u32);
        }
    }
}

struct Cake;

#[mod_api::horizon_part]
impl BlockPart for Cake {
    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let player = host.player(e.click.player)?;
        if !player.needs_food(&*host)? && !player.has_infinite_materials(&*host).unwrap_or(false) {
            return Some(InteractionResult::Pass);
        }
        let level = player.entity().level(&*host)?;
        let state = host.block_state_string(e.state)?;
        let _ = player.award_stat(host, mod_api::StatType::Custom, "minecraft:eat_cake_slice", 1);
        player.feed(host, 3, 0.3);
        let bites = kinetics::prop(&state, "bites").and_then(|b| b.parse::<u32>().ok()).unwrap_or(0);
        let next = if bites < 6 { with_prop(&state, "bites", &(bites + 1).to_string()) } else { "minecraft:air".to_owned() };
        let next = host.block_state_id(&next)?;
        let _ = level.set_block(host, e.click.pos, next, mod_api::BlockUpdateFlags::CLIENTS | mod_api::BlockUpdateFlags::NEIGHBORS);
        Some(InteractionResult::Success)
    }
}

#[derive(Default)]
struct CreateCraftsAdditions;

#[mod_api::horizon_mod]
impl Hooks for CreateCraftsAdditions {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        register_all(r);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, e: &mut mod_api::ServerTickEvent<'_>) {
        if matches!(e.phase, mod_api::ServerTickPhase::ServerTickStart { .. }) {
            tick_server(host);
        }
    }

    fn server_stopping(&self, _host: &mut dyn ServerHost, _e: &mut mod_api::ServerStoppingEvent) {
        clear_server();
    }
}
