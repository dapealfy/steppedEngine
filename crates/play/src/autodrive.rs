//! His car drives itself to the marker on the map, until it is there or until he takes the wheel again. This is about when
//! that begins and ends. How the car drives is up to the traffic: see traffic/own.rs.

use glam::{Vec2, Vec3Swizzles};
use studio_assets::cars::Class;

use crate::car::Pedals;
use crate::traffic::{Ends, is_lost};
use crate::{Controls, Play};

/// He takes over if he presses a pedal or turns the wheel by more than this, from 0 to 1.
const PRESSES: f32 = 0.2;
const TURNS: f32 = 0.35;
/// The map takes the marker away shortly before he is there. If no more than so many metres are left by then, the car goes on
/// to the end.
const NEARLY: f32 = 45.0;
/// It says so if it does not get any closer to the marker than this, in metres.
const CLOSE: f32 = 25.0;
/// Another marker is one that is so far away from the last one, in metres.
const MOVES: f32 = 1.0;
/// So many seconds one can read what there is to say, and what the buttons do only so many times.
const SAYS: f32 = 5.0;
const TIMES: u32 = 3;

/// One way that it drives by itself.
struct Ride {
    /// The number of the car, and where it goes.
    key: u32,
    to: Vec2,
    /// He has let go of the wheel and the pedals since it began.
    hands_off: bool,
}

#[derive(Default)]
pub(crate) struct Autodrive {
    /// Where the marker on the map is, if there is one.
    marker: Option<Vec2>,
    ride: Option<Ride>,
    /// What there is to say about it, and for how many more seconds.
    says: Option<(String, f32)>,
    /// How often he has been told what the buttons do.
    told: u32,
}

impl Autodrive {
    fn says(&mut self, words: &str) {
        self.says = Some((words.to_owned(), SAYS));
    }
}

impl Play {
    /// Where the marker on the map is now, if there is one.
    pub fn set_marker(&mut self, marker: Option<Vec2>) {
        self.autodrive.marker = marker;
    }

    /// Whether his car drives itself.
    pub fn drives_itself(&self) -> bool {
        self.autodrive.ride.is_some()
    }

    /// What there is to say about it.
    pub fn autodrive_line(&self) -> Option<(String, f32)> {
        self.autodrive.says.as_ref().map(|it| (it.0.clone(), 0.0))
    }

    /// Lets his car drive to the marker by itself, or leaves it to him again if it does so already. If that does not work it
    /// says why.
    pub fn drive_to_marker(&mut self) {
        let words = if self.drives_itself() {
            self.takes_the_wheel();
            "You drive again."
        } else {
            self.lets_it_drive().err().unwrap_or("The car drives by itself now. Steer, brake or press the gas to take over.")
        };
        self.autodrive.says(words);
    }

    /// The first few times that he is filmed on the road he reads what the buttons do then.
    pub(crate) fn tells_buttons(&mut self) {
        if self.autodrive.told == TIMES {
            return;
        }
        self.autodrive.told += 1;
        let drives = self.driving.is_some_and(|it| !matches!(self.cars[it].kind.class, Class::Boat | Class::Aircraft));
        let itself = if drives && self.autodrive.marker.is_some() { "Hold [|B] and the car drives to your marker by itself. " } else { "" };
        self.autodrive.says(&format!("{itself}Hold [|↓] for the normal camera."));
    }

    fn lets_it_drive(&mut self) -> Result<(), &'static str> {
        let cars = self.rolling();
        let car = self.driving.map(|it| &self.cars[it]).ok_or("Only a car that you drive can do that by itself.")?;
        if matches!(car.kind.class, Class::Boat | Class::Aircraft) {
            return Err("Only cars and scooters drive by themselves.");
        }
        if self.is_racing() || self.autopilot.is_some() || self.is_filmed() {
            return Err("Not now. You have to drive this one yourself.");
        }
        if is_lost(car) || car.fuel <= 0.0 {
            return Err("It does not drive any more.");
        }
        let to = self.autodrive.marker.ok_or("There is no marker yet. Open the map with [Menu] and set one.")?;
        let found = self.traffic.as_mut().is_some_and(|it| it.takes_the_wheel(&self.around, car, to, &cars));
        if !found {
            return Err("There is no road close enough. Drive to one first.");
        }
        self.autodrive.ride = Some(Ride { key: car.key, to, hands_off: false });
        Ok(())
    }

    /// He has the wheel in his hands again.
    fn takes_the_wheel(&mut self) {
        self.autodrive.ride = None;
        if let Some(traffic) = &mut self.traffic {
            traffic.leaves_the_wheel();
        }
    }

    /// What the wheel and the pedals of a car do if it drives itself. As soon as he uses them that is over.
    pub(crate) fn drives_by_itself(&mut self, index: usize, controls: &Controls) -> Option<Pedals> {
        let car = &self.cars[index];
        let ride = self.autodrive.ride.as_mut().filter(|it| Some(index) == self.driving && it.key == car.key)?;
        let pressed = controls.throttle.max(controls.brake).max(controls.go.y.abs());
        let uses = pressed > PRESSES || controls.go.x.abs() > TURNS || controls.space;
        ride.hands_off |= !uses;
        if uses && ride.hands_off {
            self.takes_the_wheel();
            self.autodrive.says("You drive again.");
            return None;
        }
        self.traffic.as_mut()?.own_pedals(car)
    }

    /// Finds out whether it is there by now, or whether anything else ends it.
    pub(crate) fn tend_autodrive(&mut self, seconds: f32) {
        self.autodrive.says = self.autodrive.says.take().map(|(words, left)| (words, left - seconds)).filter(|it| it.1 > 0.0);
        let Some(&Ride { key, to, .. }) = self.autodrive.ride.as_ref() else { return };
        let gets_out = self.boarding.as_ref().is_some_and(|it| it.active());
        let car = self.driving.map(|it| &self.cars[it]).filter(|it| it.key == key && !gets_out);
        let busy = self.is_racing() || self.autopilot.is_some() || self.is_filmed() || self.is_over();
        let Some(car) = car.filter(|_| !busy) else { return self.takes_the_wheel() };
        if is_lost(car) || car.fuel <= 0.0 {
            self.takes_the_wheel();
            return self.autodrive.says("It does not drive any more.");
        }
        let lacks = self.toll_line().is_some();
        let (stands, away) = (car.speed.abs() < 0.3, car.now.0.xz().distance(to));
        let Some(traffic) = &mut self.traffic else { return };
        if lacks {
            traffic.stops_itself();
        }
        if let Some(how) = traffic.has_stopped_itself() {
            if stands {
                self.takes_the_wheel();
                match how {
                    Ends::There if away > CLOSE => self.autodrive.says("This is as close as the car gets."),
                    Ends::Stuck => self.autodrive.says("It can't find a way out of here by itself. You have to drive."),
                    Ends::There | Ends::Told => {}
                }
            }
            return;
        }
        if traffic.own_left(&self.around).is_none_or(|it| it < NEARLY) {
            return;
        }
        match self.autodrive.marker {
            None => {
                traffic.stops_itself();
                self.autodrive.says("The marker is gone, and so the car stops.");
            }
            Some(marker) if marker.distance(to) > MOVES => {
                if let Err(why) = self.lets_it_drive() {
                    self.takes_the_wheel();
                    self.autodrive.says(why);
                }
            }
            Some(_) => {}
        }
    }

    /// What his car is up to while it drives itself, for finding faults, and at the end how many metres are left.
    pub fn tell_of_autodrive(&self) -> Option<String> {
        let car = self.driving.map(|it| &self.cars[it]).filter(|_| self.drives_itself())?;
        let traffic = self.traffic.as_ref()?;
        Some(format!("{},{:.0}", traffic.tell_of_own(car)?, traffic.own_left(&self.around).unwrap_or(f32::NAN)))
    }
}

#[cfg(test)]
mod tests;
