//! What kind of person somebody in the street is, as far as one can tell by looking at them:
//! by what they wear, and by where they came along. The player reads it when he turns to them.

use studio_assets::crowd::Look;
use studio_core::BuildingKind;

use crate::crowd::wardrobe::suits_staff;

/// Between these hours it is day, and nobody is out for the night.
const DAY: [f32; 2] = [5.0, 19.5];

/// Whether somebody wears something whose name has one of these in it, above or below the waist.
fn wears(look: &Look, names: &[&str]) -> bool {
    look.wears.iter().flatten().any(|it| names.iter().any(|name| it.contains(name)))
}

/// Whether somebody wears what people pack for a holiday on an island.
pub(super) fn is_on_holiday(look: &Look) -> bool {
    wears(look, &["hawaiian", "tee-sunset", "kaftan", "sundress"])
}

/// What somebody is taken for who looks like this and came along at a place of that kind, at
/// that hour of the day. `stands` if they stand about there.
pub(super) fn kind(look: &Look, district: Option<BuildingKind>, stands: bool, hour: f32) -> &'static str {
    use BuildingKind::*;
    let staff = suits_staff(look);
    let sturdy = wears(look, &["jeans", "polo", "tee-crew", "tank-top", "cargo-shorts", "joggers"]);
    let night = !(DAY[0]..DAY[1]).contains(&hour);
    match district {
        _ if look.cast.as_deref() == Some("guard") => "Guard",
        // Dressed for the beach, and some of them for a board.
        _ if look.swims && wears(look, &["board-shorts", "bikini-sport"]) => "Surfer",
        _ if look.swims => "Beachgoer",
        _ if wears(look, &["kebaya", "batik"]) => "Local",
        Some(Office | Hall) if staff => "Office worker",
        Some(Airport) if staff => "Airport worker",
        Some(Airport) => "Traveller",
        Some(Slipway) if sturdy => "Fisherman",
        Some(Harbour) if sturdy => "Dock worker",
        Some(Harbour) => "Traveller",
        Some(Quarry | Unfinished) if sturdy => "Worker",
        Some(Warung | Komang | Cafe | FastFood | MiniMart | ClothesShop | Shophouses | Pawnshop | GasStation | FleaMarket) if staff && stands => "Vendor",
        Some(NightClub | Merak) if night && wears(look, &["dress", "shirt", "jumpsuit"]) => "Partygoer",
        _ if is_on_holiday(look) => "Tourist",
        Some(Villa | Guesthouse | CliffTemple) if !staff => "Tourist",
        _ => "Stranger",
    }
}

#[cfg(test)]
mod tests {
    use studio_assets::crowd::{Clothes, Feet, Sex};

    use super::*;

    /// Somebody in these two garments.
    fn somebody(top: &str, below: &str) -> Look {
        Look {
            name: format!("somebody in {top}"), sex: Sex::Male, cast: None, own: Clothes::default(), person: 0, attire: 0, shoes: 0,
            wears: [Some(top.into()), (!below.is_empty()).then(|| below.into())], feet: Feet::Bare, swims: false, size: 1.0, build: 0.0,
            bones: Vec::new(), skirt: None, lift: 0.0, tall: 1.75, thigh: [0.1; 2], shin: [0.1; 2], wide: 0.25,
        }
    }

    #[test]
    fn people_are_taken_for_what_they_look_like_where_they_are() {
        use BuildingKind::*;
        let clerk = somebody("m-polo", "m-chinos");
        assert_eq!(kind(&clerk, Some(Office), false, 10.0), "Office worker");
        assert_eq!(kind(&clerk, Some(Airport), false, 10.0), "Airport worker");
        assert_eq!(kind(&clerk, Some(Warung), true, 10.0), "Vendor");
        assert_eq!(kind(&clerk, Some(Warung), false, 10.0), "Stranger");
        assert_eq!(kind(&clerk, None, true, 10.0), "Stranger");
        let hand = somebody("m-tank-top", "m-cargo-shorts");
        assert_eq!(kind(&hand, Some(Slipway), false, 6.0), "Fisherman");
        assert_eq!(kind(&hand, Some(Harbour), false, 6.0), "Dock worker");
        assert_eq!(kind(&hand, Some(Quarry), false, 6.0), "Worker");
        assert_eq!(kind(&hand, Some(Villa), false, 6.0), "Tourist");
        assert_eq!(kind(&hand, Some(House), false, 6.0), "Stranger");
        // Clothes say more than places.
        assert_eq!(kind(&somebody("f-kebaya-sarong", ""), Some(Villa), false, 12.0), "Local");
        assert_eq!(kind(&somebody("m-batik-shirt", "m-chinos"), Some(Office), false, 12.0), "Local");
        assert_eq!(kind(&somebody("m-hawaiian-shirt", "m-jeans"), Some(House), false, 12.0), "Tourist");
        assert_eq!(kind(&somebody("f-sundress-floral", ""), Some(Harbour), false, 12.0), "Traveller");
        assert_eq!(kind(&Look { swims: true, ..somebody("m-board-shorts", "") }, None, false, 12.0), "Surfer");
        assert_eq!(kind(&somebody("m-hawaiian-shirt", "m-board-shorts"), None, false, 12.0), "Tourist");
        assert_eq!(kind(&somebody("m-tee-crew", "m-board-shorts"), None, false, 12.0), "Stranger");
        assert_eq!(kind(&Look { swims: true, ..somebody("f-swimsuit", "") }, None, false, 12.0), "Beachgoer");
        assert_eq!(kind(&Look { cast: Some("guard".into()), ..somebody("m-watchman-shirt", "m-chinos") }, Some(Office), false, 12.0), "Guard");
        // Whoever is dressed up in front of a club is out for the night, at night.
        let dressed = somebody("f-wrap-dress", "");
        assert_eq!(kind(&dressed, Some(NightClub), false, 23.0), "Partygoer");
        assert_eq!(kind(&dressed, Some(NightClub), false, 2.0), "Partygoer");
        assert_eq!(kind(&dressed, Some(NightClub), false, 14.0), "Stranger");
    }
}
