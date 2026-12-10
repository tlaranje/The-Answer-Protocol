pub struct Player {
    pub player_id: String,
    pub name: String,
}

pub struct Room {
    pub name: String,
}

pub struct Game {
    pub players: Vec<Player>,
    pub rooms: Vec<Room>,
}

impl Game {
    pub fn new() -> Self {
        Self {
            players: Vec::new(),
            rooms: Vec::new(),
        }
    }
}
