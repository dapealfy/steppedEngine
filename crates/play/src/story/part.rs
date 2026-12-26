//! The parts of the story in their order: scenes, and the times between them when the player has
//! Rafael.

/// What the chapters are called where one can choose them.
pub const CHAPTERS: [&str; 2] = ["Prologue", "Chapter 1: Nobody"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Gold,
    Arrivals,
    /// The player finds a way to the club.
    ToMerak,
    Rental,
    Bike,
    Car,
    Door,
    Field,
    After,
    /// He drives away through the night, and stops where he sees the lights of the harbour.
    Road,
    Call,
    /// The player drives the rest of the way.
    North,
    /// The prologue ends here with the name of the game.
    Harbour,
    /// The first chapter begins: he buys a ticket, and lets the boat go without him.
    Window,
    Hungry,
    /// Somebody gives him something to eat, a room and a scooter.
    Komang,
    /// The player works for RydeGo.
    Earn,
    Supper,
    /// At night the player drives Bobby's car to the old boat ramp.
    Dark,
    Sink,
    Shelf,
    /// The morning after: there is work on the pier.
    Pier,
    Rusli,
    /// The player carries crates from a boat to a truck.
    Crates,
    Paid,
    Lex,
    /// A message from a number that he does not know: the player fetches two iced coffees.
    Coffee,
    Utara,
    /// The player brings what the hall costs for one night.
    Half,
    Rent,
    /// The player looks for loudspeakers.
    Speakers,
    Gadai,
    /// The player drives them to the cinema, and gently.
    Gently,
    /// The player carries them onto the stage.
    Stage,
    Poster,
    /// The player puts up posters all over the town.
    Walls,
    Pot,
    Nine,
    /// The lights have gone out, and the player finds out why.
    Fuse,
    Rice,
    Nadia,
    Dawn,
    /// The first chapter ends here.
    Yosep,
    /// As far as the story goes for now.
    Free,
}

/// Every one of them with its name in the script, what it is called where one can choose it, and
/// what comes when a scene is over, or when the player has done what there was to do.
const ALL: [(Part, &str, &str, Part); 44] = {
    use Part::*;
    [
        (Gold, "gold", "Gold", Arrivals),
        (Arrivals, "arrivals", "Arrivals", ToMerak),
        (ToMerak, "to_merak", "Get to Merak", Door),
        (Rental, "rental", "The scooter", ToMerak),
        (Bike, "bike", "RydeGo by bike", Door),
        (Car, "car", "RydeGo by car", Door),
        (Door, "door", "Merak", Field),
        (Field, "field", "The boys before you", After),
        (After, "after", "Where is my parcel", Road),
        (Road, "road", "The long road north", Call),
        (Call, "call", "Rafa?", North),
        (North, "north", "The harbour in Macanraja", Harbour),
        (Harbour, "harbour", "Opens at six", Window),
        (Window, "window", "The ticket window", Hungry),
        (Hungry, "hungry", "Something to eat", Komang),
        (Komang, "komang", "A bed at Komang's", Earn),
        (Earn, "earn", "Rides for money", Supper),
        (Supper, "supper", "Just Rafael", Dark),
        (Dark, "dark", "Get rid of the car", Sink),
        (Sink, "sink", "Under water", Shelf),
        (Shelf, "shelf", "Five mothers", Pier),
        (Pier, "pier", "Crates on the pier", Rusli),
        (Rusli, "rusli", "The thin one", Crates),
        (Crates, "crates", "Six crates", Paid),
        (Paid, "paid", "A worker", Lex),
        (Lex, "lex", "The man on the bollard", Coffee),
        (Coffee, "coffee", "Two iced coffees", Utara),
        (Utara, "utara", "Four seconds", Half),
        (Half, "half", "Half of everything", Rent),
        (Rent, "rent", "Count it", Speakers),
        (Speakers, "speakers", "Find loudspeakers", Gadai),
        (Gadai, "gadai", "Always on time", Gently),
        (Gently, "gently", "Gently", Stage),
        (Stage, "stage", "Onto the stage", Poster),
        (Poster, "poster", "Tonight", Walls),
        (Walls, "walls", "Six walls", Pot),
        (Pot, "pot", "A hungry man", Nine),
        (Nine, "nine", "Three guests", Fuse),
        (Fuse, "fuse", "One minute", Rice),
        (Rice, "rice", "Hungry people", Nadia),
        (Nadia, "nadia", "You're live", Dawn),
        (Dawn, "dawn", "Half", Yosep),
        (Yosep, "yosep", "Tomorrow", Free),
        (Free, "roam", "Macanraja", Free),
    ]
};

impl Part {
    /// All of them in their order.
    pub fn all() -> impl Iterator<Item = Self> {
        ALL.iter().map(|it| it.0)
    }

    pub fn id(self) -> &'static str {
        ALL[self as usize].1
    }

    pub fn title(self) -> &'static str {
        ALL[self as usize].2
    }

    pub(super) fn next(self) -> Self {
        ALL[self as usize].3
    }

    /// Its number in `CHAPTERS`.
    pub fn chapter(self) -> usize {
        usize::from(self >= Self::Window)
    }

    pub fn named(id: &str) -> Option<Self> {
        // The end of the prologue and of the first days in Macanraja, as long as there was nothing
        // after them.
        let id = match id {
            "morning" => "window",
            "free" => "dark",
            it => it,
        };
        ALL.iter().find(|it| it.1 == id).map(|it| it.0)
    }

    /// Which of his outfits he has on as it begins: after the first morning it is the shirt that Pak
    /// Gede has given him.
    pub fn wears(self) -> usize {
        usize::from(self > Self::Window)
    }

    /// Where the story goes on later for somebody who leaves it here.
    pub fn checkpoint(self) -> Self {
        match self {
            Self::Rental | Self::Bike | Self::Car => Self::ToMerak,
            it => it,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_gets_a_shirt_on_the_first_morning() {
        let without: Vec<Part> = Part::all().filter(|it| it.wears() == 0).collect();
        assert_eq!((without.last(), without.len()), (Some(&Part::Window), Part::Window as usize + 1));
    }

    #[test]
    fn every_part_finds_itself_and_the_next_one() {
        for (index, it) in ALL.into_iter().enumerate() {
            assert_eq!((it.0 as usize, Part::named(it.1)), (index, Some(it.0)));
            assert!(it.0.next() > it.0 || it.0 == Part::Rental || it.0 == Part::Free, "{} leads back", it.1);
        }
        assert_eq!((Part::Harbour.chapter(), Part::Window.chapter()), (0, 1));
        assert_eq!(Part::named("morning"), Some(Part::Window));
        assert_eq!(Part::named("free"), Some(Part::Dark));
    }
}
