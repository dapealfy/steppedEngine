//! What they do about him on the streets around a block, on level ground.

use glam::vec2;
use studio_assets::cars::Class;

use super::*;
use crate::ride::tests::block;
use crate::{Controls, End, STEP};

/// Somebody tells them of something that is so bad, and whom he has done it to.
fn report(weighs: f32, whom: u32) -> Report {
    Report { weighs, whom, at: Vec2::ZERO, who: Description::default(), seen: false }
}

/// Goes on until that is so, for so many seconds at most. Tells after how many that was.
fn until(play: &mut Play, seconds: f32, controls: &Controls, there: impl Fn(&Play) -> bool) -> Option<f32> {
    (0..(seconds / STEP) as usize).find_map(|step| {
        play.time += STEP;
        play.update(STEP, controls);
        there(play).then_some(step as f32 * STEP)
    })
}

fn is_over(play: &Play, how: End) -> bool {
    play.ending().is_some_and(|it| it.how == how)
}

#[test]
fn what_he_does_adds_up_and_the_same_person_counts_once() {
    let mut police = Police::default();
    police.hears(report(0.4, 1), Vec2::ZERO);
    assert_eq!(police.level, 0, "they come for a trifle");
    (0..9).for_each(|_| police.hears(report(1.0, 1), Vec2::ZERO));
    assert_eq!(police.level, 1, "the same person counts more than once");
    let levels: Vec<usize> = (2..20)
        .map(|whom| {
            police.hears(report(1.0, whom), Vec2::ZERO);
            police.level
        })
        .collect();
    assert!(levels.windows(2).all(|it| it[1] == it[0] || it[1] == it[0] + 1), "{levels:?} leaves one out");
    assert_eq!(levels.last(), Some(&5));
    police.gives_up();
    assert!(!police.is_after_him() && police.weighs == 0.0);
}

#[test]
fn every_level_is_harder_than_the_one_before() {
    for pair in MEANS.windows(2) {
        let (one, next) = (&pair[0], &pair[1]);
        let comes = |it: &Means| it.comes[0] + 2 * it.comes[1];
        assert!(next.reach > one.reach && next.lasts > one.lasts && next.notices < one.notices && next.speed > one.speed && next.pace > one.pace && comes(next) > comes(one));
    }
}

#[test]
fn whoever_does_not_run_from_them_is_arrested() {
    for goes in [0.0, 1.0] {
        let Some(mut play) = block() else { return };
        play.alert_police();
        let controls = Controls { go: vec2(0.0, goes), ..Controls::default() };
        let after = until(&mut play, 70.0, &controls, |it| is_over(it, End::IsArrested));
        assert!(after.is_some_and(|it| it > 5.0), "{after:?}: {:?}", play.tell_of_police());
        assert!(until(&mut play, 20.0, &controls, |it| it.ending().is_none()).is_some(), "he never gets free again");
        assert!(play.wanted().is_none() && !play.is_down());
    }
}

#[test]
fn whoever_is_far_away_is_free_after_a_while() {
    let Some(mut play) = block() else { return };
    play.alert_police();
    let before = play.wanted().map(|it| (it.level, it.met));
    assert_eq!(before, Some((1, false)));
    play.put_down(vec2(400.0, 400.0), 0.0);
    let free = until(&mut play, 60.0, &Controls::default(), |it| it.wanted().is_none());
    assert!(free.is_some_and(|it| it >= MEANS[0].lasts), "{free:?}");
}

#[test]
fn without_health_he_dies_and_is_well_again_elsewhere() {
    let Some(mut play) = block() else { return };
    assert!(play.health().is_none(), "nobody is after him");
    play.alert_police();
    play.hurts(0.4);
    assert!(play.health().is_some_and(|it| (it - 0.6).abs() < 1e-3) && play.ending().is_none());
    play.hurts(0.7);
    let still = Controls::default();
    assert!(until(&mut play, 0.2, &still, |it| is_over(it, End::Dies)).is_some() && play.is_down());
    assert!(until(&mut play, 25.0, &still, |it| it.ending().is_none()).is_some(), "it stays dark");
    assert!(play.wanted().is_none() && !play.is_down() && play.has_left() == 1.0);
}

/// Whoever stays in a car that he has stolen is dragged out of it, and whoever drives off is not.
#[test]
fn an_owner_takes_a_car_back_unless_he_drives_off() {
    let goes = |ahead: f32| Controls { go: vec2(0.0, ahead), ..Controls::default() };
    for drives in [false, true] {
        let Some(mut play) = block() else { return };
        let names: Vec<_> = play.makes.iter().filter(|it| it.kind.class == Class::Car).map(|it| it.kind.name).collect();
        let still = Controls::default();
        assert!(until(&mut play, 20.0, &still, |_| false).is_none());
        assert!(names.iter().any(|it| play.steal(it)), "nobody drives a car here");
        assert!(until(&mut play, 12.0, &still, |it| it.driving.is_some() && it.boarding.is_none()).is_some(), "he does not get in");
        let grabbed = until(&mut play, 25.0, &goes(f32::from(drives)), |it| it.is_grabbed().is_some());
        assert_eq!(grabbed.is_some(), !drives, "{:?}", play.tell_of_police());
        if !drives {
            assert!(until(&mut play, 4.0, &still, |it| it.driving.is_none() && it.is_down()).is_some(), "they do not get him out");
        }
    }
}
