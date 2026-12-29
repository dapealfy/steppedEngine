//! What sculptors have made for the temple, the fruit that women carry there on their heads, the monkeys that live there, and the
//! coaches of the visitors. Meshy has made all of them: see the recipes in scripts/props.

use std::f32::consts::PI;

use glam::{Vec3, vec3};

use crate::mesh::Kit;
use crate::props::Prop;

/// The tail of the monkey that sits lies beside it, so its body is not in the middle of its model. This puts it there.
const SITS: Vec3 = vec3(-0.104, 0.0, 0.0);

impl Kit<'_> {
    /// Puts something there as tall as that, with its front towards the street.
    fn sculpture(&mut self, prop: Prop, tall: f32) {
        self.sized(tall / prop.size().y).prop(prop, Vec3::ZERO, PI);
    }

    /// The face of a spirit over a gate, about so wide, that keeps evil out. The wall lies behind its middle.
    pub(super) fn boma(&mut self, middle: Vec3, wide: f32) {
        let size = Prop::BomaFace.size();
        let scale = wide / size.x;
        // Its back is a little uneven, so it goes into the wall by a hand.
        self.at(middle - vec3(0.0, 0.5 * size.y, 0.5 * size.z - 0.09) * scale, 0.0).sized(scale).prop(Prop::BomaFace, Vec3::ZERO, PI);
    }

    /// Ganesha, who clears the way of whoever has honoured him first. He sits on the origin.
    pub(super) fn ganesha(&mut self, tall: f32) {
        self.sculpture(Prop::Ganesha, tall);
    }

    /// A demon who kneels beside a gate with his club, and in whose name nothing evil comes in.
    pub(super) fn gate_guard(&mut self, tall: f32) {
        self.sculpture(Prop::GateGuard, tall);
    }

    /// The eagle that carries Vishnu, of dark stone.
    pub(super) fn garuda(&mut self, tall: f32) {
        self.sculpture(Prop::GarudaStatue, tall);
    }

    /// Kumbakarna, whom an army of monkeys holds by his arms and legs.
    pub(super) fn giant_and_monkeys(&mut self, tall: f32) {
        self.sculpture(Prop::Kumbakarna, tall);
    }

    /// One of the monkeys of white stone on the arches of the pond.
    pub(super) fn white_monkey(&mut self, place: Vec3, facing: f32) {
        self.at(place, facing).sized(1.9).prop(Prop::StoneMonkey, SITS, PI);
    }

    /// Hanoman, the white general of the monkeys.
    pub(super) fn hanoman(&mut self, tall: f32) {
        self.sculpture(Prop::Hanoman, tall);
    }

    /// The black lamp in the middle of the stage, which four serpents carry.
    pub(super) fn naga_lamp(&mut self, tall: f32) {
        self.sculpture(Prop::NagaLamp, tall);
    }

    /// A tower of fruit and flowers on a wooden bowl.
    pub(super) fn offering(&mut self, foot: Vec3, tall: f32) {
        self.at(foot, 0.0).sculpture(Prop::Gebogan, tall);
    }

    /// A coach that has brought a group and waits for them. It stands on the origin of its bay.
    pub(super) fn coach(&mut self, middle: Vec3, turn: f32) {
        self.at(middle, turn).prop(Prop::TourBus, Vec3::ZERO, PI);
    }

    /// One of the monkeys that live here, as they sit on walls and posts, and one that walks.
    pub(super) fn macaque(&mut self, place: Vec3, facing: f32, size: f32) {
        self.at(place, facing).sized(size).prop(Prop::MonkeySits, SITS, PI);
    }

    pub(super) fn macaque_walks(&mut self, place: Vec3, facing: f32, size: f32) {
        self.firm_post(place, [0.3, 0.4]);
        self.at(place, facing).sized(size).prop(Prop::MonkeyWalks, Vec3::ZERO, PI);
    }
}
