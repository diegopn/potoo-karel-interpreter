use std::collections::{HashMap, HashSet};
use std::fmt;

const NONZERO_RANDOM_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn left(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::West => Self::South,
            Self::South => Self::East,
            Self::East => Self::North,
        }
    }

    pub fn right(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Magenta,
    Cyan,
    Black,
    White,
    Gray,
    Brown,
    Pink,
    LightGray,
    DarkGray,
    NoColor,
}

impl Color {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "RED" => Some(Self::Red),
            "ORANGE" => Some(Self::Orange),
            "YELLOW" => Some(Self::Yellow),
            "GREEN" => Some(Self::Green),
            "BLUE" => Some(Self::Blue),
            "MAGENTA" => Some(Self::Magenta),
            "CYAN" => Some(Self::Cyan),
            "BLACK" => Some(Self::Black),
            "WHITE" => Some(Self::White),
            "GRAY" | "GREY" => Some(Self::Gray),
            "BROWN" => Some(Self::Brown),
            "PINK" => Some(Self::Pink),
            "LIGHT_GRAY" | "LIGHTGRAY" => Some(Self::LightGray),
            "DARK_GRAY" | "DARKGRAY" => Some(Self::DarkGray),
            "NO_COLOR" | "NOCOLOR" => Some(Self::NoColor),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldError {
    pub message: String,
}

impl fmt::Display for WorldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for WorldError {}

/// A finite, one-based grid that supplies the environment for a Karel program.
pub struct World {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) robot: Position,
    pub(super) direction: Direction,
    pub(super) beeper_bag: Option<u64>,
    pub(super) beepers: HashMap<Position, u64>,
    pub(super) walls: HashSet<(Position, Direction)>,
    pub(super) colors: HashMap<Position, Color>,
    pub(super) random_state: u64,
}

impl World {
    pub fn new(width: u32, height: u32) -> Result<Self, WorldError> {
        if width == 0 || height == 0 {
            return Err(WorldError {
                message: "world width and height must be positive".to_owned(),
            });
        }
        if u64::from(width) * u64::from(height) > 1_000_000 {
            return Err(WorldError {
                message: "world exceeds the one-million-corner limit".to_owned(),
            });
        }
        let random_state = system_random_seed()?;
        Ok(Self {
            width,
            height,
            robot: Position { x: 1, y: 1 },
            direction: Direction::East,
            beeper_bag: None,
            beepers: HashMap::new(),
            walls: HashSet::new(),
            colors: HashMap::new(),
            random_state,
        })
    }

    /// Creates a standard 10 by 10 world seeded from the operating system.
    ///
    /// Panics if the operating system cannot provide random data. Use
    /// [`World::try_standard`] when that failure must be handled.
    pub fn standard() -> Self {
        Self::try_standard().expect("operating system random source is unavailable")
    }

    /// Creates a standard world and returns an error if random initialization fails.
    pub fn try_standard() -> Result<Self, WorldError> {
        Self::new(10, 10)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn robot_position(&self) -> Position {
        self.robot
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// `None` represents the unbounded beeper bag used by the Stanford reader.
    pub fn beepers_in_bag(&self) -> Option<u64> {
        self.beeper_bag
    }

    pub fn beepers_at(&self, position: Position) -> u64 {
        self.beepers.get(&position).copied().unwrap_or(0)
    }

    pub fn color_at(&self, position: Position) -> Option<Color> {
        self.colors.get(&position).copied()
    }

    pub fn beeper_piles(&self) -> Vec<(Position, u64)> {
        self.beepers
            .iter()
            .map(|(position, count)| (*position, *count))
            .collect()
    }

    /// Returns beeper piles in stable row/column order using a sorted position snapshot.
    pub fn beeper_piles_iter(&self) -> impl Iterator<Item = (Position, u64)> + '_ {
        let mut positions = self.beepers.keys().copied().collect::<Vec<_>>();
        positions.sort_unstable_by_key(|position| (position.y, position.x));
        positions
            .into_iter()
            .map(move |position| (position, self.beepers[&position]))
    }

    pub fn colored_corners(&self) -> Vec<(Position, Color)> {
        self.colors
            .iter()
            .map(|(position, color)| (*position, *color))
            .collect()
    }

    /// Returns colored corners in stable row/column order using a sorted position snapshot.
    pub fn colored_corners_iter(&self) -> impl Iterator<Item = (Position, Color)> + '_ {
        let mut positions = self.colors.keys().copied().collect::<Vec<_>>();
        positions.sort_unstable_by_key(|position| (position.y, position.x));
        positions
            .into_iter()
            .map(move |position| (position, self.colors[&position]))
    }

    pub fn set_random_seed(&mut self, seed: u64) {
        self.random_state = if seed == 0 { NONZERO_RANDOM_SEED } else { seed };
    }

    pub fn set_robot(
        &mut self,
        position: Position,
        direction: Direction,
    ) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        self.robot = position;
        self.direction = direction;
        Ok(())
    }

    pub fn set_beeper_bag(&mut self, count: Option<u64>) {
        self.beeper_bag = count;
    }

    pub fn set_beepers(&mut self, position: Position, count: u64) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        if count == 0 {
            self.beepers.remove(&position);
        } else {
            self.beepers.insert(position, count);
        }
        Ok(())
    }

    pub fn add_wall(&mut self, position: Position, direction: Direction) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        self.walls.insert((position, direction));
        if let Some(neighbor) = Self::neighbor(position, direction)
            && self.contains(neighbor)
        {
            self.walls.insert((neighbor, direction.opposite()));
        }
        Ok(())
    }

    pub fn set_corner_color(
        &mut self,
        position: Position,
        color: Option<Color>,
    ) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        if let Some(color) = color.filter(|color| *color != Color::NoColor) {
            self.colors.insert(position, color);
        } else {
            self.colors.remove(&position);
        }
        Ok(())
    }

    pub fn front_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction)
    }

    pub fn left_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction.left())
    }

    pub fn right_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction.right())
    }

    pub fn has_wall(&self, position: Position, direction: Direction) -> bool {
        !self.is_clear_from(position, direction)
    }

    fn contains(&self, position: Position) -> bool {
        position.x >= 1 && position.x <= self.width && position.y >= 1 && position.y <= self.height
    }

    fn ensure_position(&self, position: Position) -> Result<(), WorldError> {
        if self.contains(position) {
            Ok(())
        } else {
            Err(WorldError {
                message: format!(
                    "corner ({}, {}) is outside the {} by {} world",
                    position.x, position.y, self.width, self.height
                ),
            })
        }
    }

    pub(super) fn neighbor(position: Position, direction: Direction) -> Option<Position> {
        match direction {
            Direction::North => Some(Position {
                x: position.x,
                y: position.y.checked_add(1)?,
            }),
            Direction::East => Some(Position {
                x: position.x.checked_add(1)?,
                y: position.y,
            }),
            Direction::South => Some(Position {
                x: position.x,
                y: position.y.checked_sub(1)?,
            }),
            Direction::West => Some(Position {
                x: position.x.checked_sub(1)?,
                y: position.y,
            }),
        }
    }

    fn is_clear_from(&self, position: Position, direction: Direction) -> bool {
        if !self.contains(position) {
            return false;
        }
        let Some(neighbor) = Self::neighbor(position, direction) else {
            return false;
        };
        self.contains(neighbor) && !self.walls.contains(&(position, direction))
    }

    fn random(&mut self, probability: f64) -> bool {
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        let sample = (self.random_state >> 11) as f64 / ((1u64 << 53) as f64);
        sample < probability
    }
}

fn system_random_seed() -> Result<u64, WorldError> {
    let mut bytes = [0; std::mem::size_of::<u64>()];
    getrandom::fill(&mut bytes).map_err(|error| WorldError {
        message: format!("could not initialize the random source: {error}"),
    })?;
    let seed = u64::from_ne_bytes(bytes);
    Ok(if seed == 0 { NONZERO_RANDOM_SEED } else { seed })
}

impl Default for World {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    Moved {
        from: Position,
        to: Position,
    },
    Turned {
        direction: Direction,
    },
    PutBeeper {
        position: Position,
    },
    PickedBeeper {
        position: Position,
    },
    Painted {
        position: Position,
        color: Option<Color>,
    },
}

/// The embedding interface for Karel's world and optional animation hooks.
pub trait Host {
    fn world(&mut self) -> &mut World;

    fn random(&mut self, probability: f64) -> bool {
        self.world().random(probability)
    }

    fn on_event(&mut self, _event: WorldEvent) -> Result<(), String> {
        Ok(())
    }
}

impl Host for World {
    fn world(&mut self) -> &mut World {
        self
    }
}
