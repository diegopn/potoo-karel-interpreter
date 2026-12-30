use std::{env, fs, io, io::Write, process};

use potoo_karel_interpreter::{Color, Direction, Position, World, WorldError, execute, parse};

enum WorldSetup {
    Robot(Position, Direction),
    BeeperBag(Option<u64>),
    Beepers(Position, u64),
    Wall(Position, Direction),
    Color(Position, Color),
    Seed(u64),
}

fn main() {
    if let Err(message) = run_cli() {
        eprintln!("{message}");
        process::exit(1);
    }
}

fn run_cli() -> Result<(), String> {
    let mut arguments = env::args_os().skip(1);
    let Some(source_path) = arguments.next() else {
        return Err(usage());
    };
    if source_path == "--help" || source_path == "-h" {
        println!("{}", usage());
        return Ok(());
    }
    let options = arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let mut width = 10;
    let mut height = 10;
    let mut setup = Vec::new();
    let mut index = 0;
    while index < options.len() {
        let option = options[index].as_str();
        let value = |offset: usize| -> Result<&str, String> {
            options
                .get(index + offset)
                .map(String::as_str)
                .ok_or_else(usage)
        };
        match option {
            "--size" => {
                width = parse_u32(value(1)?, "world width")?;
                height = parse_u32(value(2)?, "world height")?;
                index += 3;
            }
            "--robot" => {
                let position = Position {
                    x: parse_u32(value(1)?, "robot x coordinate")?,
                    y: parse_u32(value(2)?, "robot y coordinate")?,
                };
                let direction = parse_direction(value(3)?)?;
                setup.push(WorldSetup::Robot(position, direction));
                index += 4;
            }
            "--bag" => {
                let bag = if value(1)? == "infinite" {
                    None
                } else {
                    Some(parse_u64(value(1)?, "beeper bag count")?)
                };
                setup.push(WorldSetup::BeeperBag(bag));
                index += 2;
            }
            "--beepers" => {
                let position = Position {
                    x: parse_u32(value(1)?, "beeper x coordinate")?,
                    y: parse_u32(value(2)?, "beeper y coordinate")?,
                };
                let count = parse_u64(value(3)?, "beeper count")?;
                setup.push(WorldSetup::Beepers(position, count));
                index += 4;
            }
            "--wall" => {
                let position = Position {
                    x: parse_u32(value(1)?, "wall x coordinate")?,
                    y: parse_u32(value(2)?, "wall y coordinate")?,
                };
                let direction = parse_direction(value(3)?)?;
                setup.push(WorldSetup::Wall(position, direction));
                index += 4;
            }
            "--color" => {
                let position = Position {
                    x: parse_u32(value(1)?, "color x coordinate")?,
                    y: parse_u32(value(2)?, "color y coordinate")?,
                };
                let color = Color::from_name(value(3)?)
                    .ok_or_else(|| format!("unknown color `{}`", value(3).unwrap_or("")))?;
                setup.push(WorldSetup::Color(position, color));
                index += 4;
            }
            "--seed" => {
                setup.push(WorldSetup::Seed(parse_u64(value(1)?, "random seed")?));
                index += 2;
            }
            _ => return Err(usage()),
        }
    }

    let source = fs::read_to_string(&source_path)
        .map_err(|error| format!("{}: {error}", source_path.to_string_lossy()))?;
    let program = parse(&source).map_err(|diagnostics| {
        diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mut world = World::new(width, height).map_err(world_error)?;
    for setting in setup {
        match setting {
            WorldSetup::Robot(position, direction) => {
                world.set_robot(position, direction).map_err(world_error)?
            }
            WorldSetup::BeeperBag(count) => world.set_beeper_bag(count),
            WorldSetup::Beepers(position, count) => {
                world.set_beepers(position, count).map_err(world_error)?
            }
            WorldSetup::Wall(position, direction) => {
                world.add_wall(position, direction).map_err(world_error)?
            }
            WorldSetup::Color(position, color) => world
                .set_corner_color(position, Some(color))
                .map_err(world_error)?,
            WorldSetup::Seed(seed) => world.set_random_seed(seed),
        }
    }
    execute(&program, &mut world).map_err(|error| error.to_string())?;

    print_world(&world).map_err(|error| error.to_string())?;
    Ok(())
}

fn print_world(world: &World) -> io::Result<()> {
    let stdout = io::stdout();
    let mut output = io::BufWriter::new(stdout.lock());
    let position = world.robot_position();
    writeln!(
        output,
        "Karel Robot: ({}, {}) facing {}",
        position.x,
        position.y,
        direction_name(world.direction())
    )?;
    match world.beepers_in_bag() {
        Some(count) => writeln!(output, "Beeper bag: {count}")?,
        None => writeln!(output, "Beeper bag: infinite")?,
    }
    for (position, count) in world.beeper_piles_iter() {
        writeln!(
            output,
            "Beepers at ({}, {}): {count}",
            position.x, position.y
        )?;
    }
    for (position, color) in world.colored_corners_iter() {
        writeln!(
            output,
            "Color at ({}, {}): {color:?}",
            position.x, position.y
        )?;
    }
    output.flush()
}

fn parse_u32(value: &str, description: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|_| format!("invalid {description}: `{value}`"))
}

fn parse_u64(value: &str, description: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .map_err(|_| format!("invalid {description}: `{value}`"))
}

fn parse_direction(value: &str) -> Result<Direction, String> {
    match value.to_ascii_lowercase().as_str() {
        "north" | "n" => Ok(Direction::North),
        "east" | "e" => Ok(Direction::East),
        "south" | "s" => Ok(Direction::South),
        "west" | "w" => Ok(Direction::West),
        _ => Err(format!(
            "unknown direction `{value}`; use north, east, south, or west"
        )),
    }
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
    }
}

fn world_error(error: WorldError) -> String {
    error.message
}

fn usage() -> String {
    "Usage: potoo-karel <program.java> [--size W H] [--robot X Y DIR] [--bag COUNT|infinite] [--beepers X Y COUNT] [--wall X Y DIR] [--color X Y NAME] [--seed N]".to_owned()
}
