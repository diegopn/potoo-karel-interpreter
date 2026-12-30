use std::collections::VecDeque;

use potoo_karel_interpreter::{Color, Direction, Host, Position, World, WorldEvent, parse, run};

struct TestHost {
    world: World,
    random_results: VecDeque<bool>,
    probabilities: Vec<f64>,
    events: Vec<WorldEvent>,
}

impl TestHost {
    fn new(width: u32, height: u32) -> Self {
        Self {
            world: World::new(width, height).expect("valid reference world"),
            random_results: VecDeque::new(),
            probabilities: Vec::new(),
            events: Vec::new(),
        }
    }
}

impl Host for TestHost {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }

    fn random(&mut self, probability: f64) -> bool {
        self.probabilities.push(probability);
        self.random_results.pop_front().unwrap_or(false)
    }

    fn on_event(&mut self, event: WorldEvent) -> Result<(), String> {
        self.events.push(event);
        Ok(())
    }
}

#[test]
fn parser_is_fresh_after_a_nested_syntax_error() {
    let malformed = "public class Broken extends Karel { public void run() { if (true) { move(); }";
    let error = parse(malformed).expect_err("an unclosed nested block should fail to parse");
    assert!(error[0].message.contains("expected `}` to close the block"));

    parse(
        "public class Recovered extends Karel { private int helper() { return 1; } public void run() { int value = helper(); while (value > 0) { if (value == 1) { turnLeft(); } else { turnRight(); } value--; } } }",
    )
    .expect("a fresh parse should accept a private method, while, and if/else");
}

#[test]
fn base_karel_commands_private_methods_for_while_and_if_else_execute() {
    let source = r#"
import stanford.karel.*;
public class ReferenceProgram extends Karel {
    public void run() {
        for (int i = 0; i < 3; i++) {
            putBeeper();
            move();
        }
        while (frontIsClear()) {
            move();
        }
        if (frontIsBlocked()) {
            turnLeft();
            turnLeft();
        } else {
            turnLeft();
        }
        move();
        move();
        pickBeeper();
        turnLeft();
        turnLeft();
    }
}
"#;
    let mut host = TestHost::new(5, 5);

    run(source, &mut host).expect("Stanford reference program should run");

    assert_eq!(host.world.robot_position(), Position { x: 3, y: 1 });
    assert_eq!(host.world.direction(), Direction::East);
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert_eq!(host.world.beepers_at(Position { x: 2, y: 1 }), 1);
    assert_eq!(host.world.beepers_at(Position { x: 3, y: 1 }), 0);
    assert_eq!(host.world.beepers_at(Position { x: 4, y: 1 }), 0);
    assert_eq!(host.world.beepers_in_bag(), None);
}

#[test]
fn reference_conditions_distinguish_walls_beepers_bag_and_direction() {
    let mut host = TestHost::new(5, 5);
    let center = Position { x: 3, y: 3 };
    host.world
        .set_robot(center, Direction::East)
        .expect("robot position is within the world");
    host.world
        .add_wall(center, Direction::East)
        .expect("interior wall can be placed");
    host.world
        .set_beepers(center, 1)
        .expect("beeper pile can be placed");

    let source = r#"
public class Conditions extends Karel {
    public void run() {
        if (frontIsBlocked()) putBeeper();
        if (leftIsClear()) putBeeper();
        if (rightIsClear()) putBeeper();
        if (beepersPresent()) putBeeper();
        if (beepersInBag()) putBeeper();
        if (facingEast()) putBeeper();
        if (notFacingNorth()) putBeeper();
        if (notFacingSouth()) putBeeper();
        if (notFacingWest()) putBeeper();

        if (frontIsClear()) putBeeper();
        if (leftIsBlocked()) putBeeper();
        if (rightIsBlocked()) putBeeper();
        if (noBeepersPresent()) putBeeper();
        if (noBeepersInBag()) putBeeper();
        if (facingNorth()) putBeeper();
        if (facingSouth()) putBeeper();
        if (facingWest()) putBeeper();
        if (notFacingEast()) putBeeper();
    }
}
"#;

    run(source, &mut host).expect("all base reference conditions should run");

    assert_eq!(host.world.beepers_at(center), 10);
}

#[test]
fn superkarel_turns_colors_and_corner_color_condition_match_reference() {
    let mut host = TestHost::new(4, 2);
    host.world
        .set_robot(Position { x: 1, y: 1 }, Direction::North)
        .expect("robot position is within the world");
    let source = r#"
public class SuperReference extends SuperKarel {
    public void run() {
        Color chosen = PINK;
        paintCorner(chosen);
        if (cornerColorIs(PINK)) {
            turnRight();
            move();
            paintCorner(MAGENTA);
        } else {
            turnAround();
        }
        if (cornerColorIs(RED)) {
            putBeeper();
        } else {
            turnAround();
        }
        turnLeft();
        turnLeft();
    }
}
"#;

    run(source, &mut host).expect("SuperKarel reference features should run");

    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1 });
    assert_eq!(host.world.direction(), Direction::East);
    assert_eq!(
        host.world.color_at(Position { x: 1, y: 1 }),
        Some(Color::Pink)
    );
    assert_eq!(
        host.world.color_at(Position { x: 2, y: 1 }),
        Some(Color::Magenta)
    );
    assert_eq!(host.world.beepers_at(Position { x: 2, y: 1 }), 0);
}

#[test]
fn superkarel_random_forms_use_host_only_for_nontrivial_probabilities() {
    let mut host = TestHost::new(3, 1);
    host.random_results.extend([true, false]);
    let source = r#"
public class RandomReference extends SuperKarel {
    public void run() {
        if (random()) {
            putBeeper();
        }
        move();
        if (random(0.25)) {
            putBeeper();
        } else {
            turnLeft();
        }
        if (random(0.0)) putBeeper();
        if (random(1.0)) putBeeper();
    }
}
"#;

    run(source, &mut host).expect("SuperKarel random conditions should run");

    assert_eq!(host.probabilities, vec![0.5, 0.25]);
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert_eq!(host.world.beepers_at(Position { x: 2, y: 1 }), 1);
    assert_eq!(host.world.direction(), Direction::North);
}

#[test]
fn explicit_seeds_reproduce_random_streams() {
    let mut first = World::default();
    let mut second = World::default();
    first.set_random_seed(42);
    second.set_random_seed(42);
    let first_seeded_samples: Vec<_> = (0..128).map(|_| first.random(0.5)).collect();
    let second_seeded_samples: Vec<_> = (0..128).map(|_| second.random(0.5)).collect();

    assert_eq!(first_seeded_samples, second_seeded_samples);
}

#[test]
fn borrowed_world_reports_sort_beepers_and_colors_by_row_then_column() {
    let mut world = World::new(4, 3).expect("reference world should initialize");
    world
        .set_beepers(Position { x: 2, y: 2 }, 1)
        .expect("beeper pile should fit");
    world
        .set_beepers(Position { x: 4, y: 1 }, 2)
        .expect("beeper pile should fit");
    world
        .set_beepers(Position { x: 1, y: 2 }, 3)
        .expect("beeper pile should fit");
    world
        .set_corner_color(Position { x: 1, y: 3 }, Some(Color::Red))
        .expect("colored corner should fit");
    world
        .set_corner_color(Position { x: 3, y: 1 }, Some(Color::Blue))
        .expect("colored corner should fit");
    world
        .set_corner_color(Position { x: 2, y: 2 }, Some(Color::Green))
        .expect("colored corner should fit");

    assert_eq!(
        world.beeper_piles_iter().collect::<Vec<_>>(),
        vec![
            (Position { x: 4, y: 1 }, 2),
            (Position { x: 1, y: 2 }, 3),
            (Position { x: 2, y: 2 }, 1),
        ]
    );
    assert_eq!(
        world.colored_corners_iter().collect::<Vec<_>>(),
        vec![
            (Position { x: 3, y: 1 }, Color::Blue),
            (Position { x: 2, y: 2 }, Color::Green),
            (Position { x: 1, y: 3 }, Color::Red),
        ]
    );
}

#[test]
fn all_reference_color_constants_are_accepted_and_null_clears_a_corner() {
    let colors = [
        ("BLACK", Color::Black),
        ("BLUE", Color::Blue),
        ("CYAN", Color::Cyan),
        ("DARK_GRAY", Color::DarkGray),
        ("GRAY", Color::Gray),
        ("GREEN", Color::Green),
        ("LIGHT_GRAY", Color::LightGray),
        ("MAGENTA", Color::Magenta),
        ("ORANGE", Color::Orange),
        ("PINK", Color::Pink),
        ("RED", Color::Red),
        ("WHITE", Color::White),
        ("YELLOW", Color::Yellow),
    ];
    let mut host = TestHost::new(colors.len() as u32 + 1, 1);
    let mut statements = String::new();
    for (name, _) in &colors {
        statements.push_str(&format!("paintCorner({name}); move();\n"));
    }
    statements.push_str("paintCorner(Color.NO_COLOR); paintCorner(null);");
    let source = format!(
        "public class Colors extends SuperKarel {{ public void run() {{ {statements} }} }}"
    );

    run(&source, &mut host).expect("all standard color constants should parse and run");

    for (index, (_, color)) in colors.iter().enumerate() {
        assert_eq!(
            host.world.color_at(Position {
                x: index as u32 + 1,
                y: 1,
            }),
            Some(*color)
        );
    }
    assert_eq!(host.world.color_at(Position { x: 14, y: 1 }), None);
}

#[test]
fn class_comments_boolean_short_circuit_and_typed_returning_helpers_work() {
    let mut host = TestHost::new(5, 1);
    let source = r#"
/* Karel comments are accepted in program text. */
public class Helpers extends SuperKarel {
    public void run() {
        int amount = calculate(2, 3);
        boolean ready = amount == 5 && frontIsClear();
        if (ready || random()) {
            move();
        }
    }

    private int calculate(int left, int right) {
        return left + right;
    }
}
"#;

    run(source, &mut host).expect("comment, boolean operators, and method calls should run");

    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1 });
    assert!(host.probabilities.is_empty(), "|| must short-circuit");
}

#[test]
fn clear_blocked_beeper_bag_and_not_facing_conditions_cover_both_truth_values() {
    let mut host = TestHost::new(5, 5);
    let center = Position { x: 3, y: 3 };
    host.world
        .set_robot(center, Direction::East)
        .expect("robot position is within the world");
    host.world
        .add_wall(center, Direction::North)
        .expect("north interior wall is valid");
    host.world
        .add_wall(center, Direction::South)
        .expect("south interior wall is valid");
    host.world.set_beeper_bag(Some(0));
    let source = r#"
public class ConditionMatrix extends SuperKarel {
    public void run() {
        if (frontIsClear()) random(0.01);
        if (frontIsBlocked()) random(0.02);
        if (leftIsBlocked()) random(0.03);
        if (leftIsClear()) random(0.04);
        if (rightIsBlocked()) random(0.05);
        if (rightIsClear()) random(0.06);
        if (beepersPresent()) random(0.07);
        if (noBeepersPresent()) random(0.08);
        if (beepersInBag()) random(0.09);
        if (noBeepersInBag()) random(0.10);
        if (facingEast()) random(0.11);
        if (notFacingNorth()) random(0.12);
        if (notFacingSouth()) random(0.13);
        if (notFacingWest()) random(0.14);
        if (facingNorth()) random(0.15);
        if (facingSouth()) random(0.16);
        if (facingWest()) random(0.17);
        if (notFacingEast()) random(0.18);
    }
}
"#;

    run(source, &mut host).expect("base Karel conditions should run in either profile");

    assert_eq!(
        host.probabilities,
        vec![0.01, 0.03, 0.05, 0.08, 0.10, 0.11, 0.12, 0.13, 0.14]
    );
    assert_eq!(host.world.robot_position(), center);
    assert_eq!(host.world.beepers_in_bag(), Some(0));
}

#[test]
fn direction_conditions_are_complementary_for_all_four_orientations() {
    let source = r#"
public class DirectionConditions extends SuperKarel {
    public void run() {
        if (facingNorth()) random(0.1);
        if (facingEast()) random(0.2);
        if (facingSouth()) random(0.3);
        if (facingWest()) random(0.4);
        if (notFacingNorth()) random(0.5);
        if (notFacingEast()) random(0.6);
        if (notFacingSouth()) random(0.7);
        if (notFacingWest()) random(0.8);
    }
}
"#;

    for direction in [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ] {
        let mut host = TestHost::new(3, 3);
        host.world
            .set_robot(Position { x: 2, y: 2 }, direction)
            .expect("robot position is within the world");
        run(source, &mut host).expect("direction conditions should run");
        assert_eq!(host.probabilities.len(), 4);
        assert_eq!(host.probabilities.iter().filter(|p| **p <= 0.4).count(), 1);
        assert_eq!(host.probabilities.iter().filter(|p| **p >= 0.5).count(), 3);
    }
}

#[test]
fn recursive_methods_scoped_variables_loops_and_all_local_types_work() {
    let mut host = TestHost::new(5, 5);
    let source = r#"
public class Methods extends Karel {
    public void run() {
        int result = factorial(5);
        int count = 0;
        for (int i = 0; i <= 2; i++) {
            count += i;
        }
        double amount = 1.5;
        amount *= 2.0;
        boolean ready = result == 120 && count == 3 && amount == 3.0;
        Color selected = Color.CYAN;
        if (ready && selected == Color.CYAN) {
            putBeeper();
        }
        if (false || !ready) turnLeft(); else turnLeft();
        {
            int local = 4;
            local *= 2;
        }
    }

    private int factorial(int value) {
        if (value <= 1) return 1;
        return value * factorial(value - 1);
    }
}
"#;

    run(source, &mut host).expect("recursive and typed helper methods should execute");

    let start = Position { x: 1, y: 1 };
    assert_eq!(host.world.beepers_at(start), 1);
    assert_eq!(host.world.direction(), Direction::North);
}

#[test]
fn world_boundaries_empty_bag_empty_pile_and_host_failures_are_reported() {
    let mut host = TestHost::new(2, 2);
    host.world.set_beeper_bag(Some(0));
    assert!(
        run(
            "public class EmptyBag extends Karel { public void run() { putBeeper(); } }",
            &mut host
        )
        .is_err()
    );
    assert!(
        run(
            "public class EmptyPile extends Karel { public void run() { pickBeeper(); } }",
            &mut host
        )
        .is_err()
    );
    let boundary =
        r#"public class Boundary extends Karel { public void run() { move(); move(); } }"#;
    assert!(run(boundary, &mut host).is_err());
    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1 });
    assert!(
        host.world
            .set_robot(Position { x: 3, y: 1 }, Direction::East)
            .is_err()
    );
    assert!(host.world.set_beepers(Position { x: 0, y: 0 }, 1).is_err());

    struct FailingHost(World);
    impl Host for FailingHost {
        fn world(&mut self) -> &mut World {
            &mut self.0
        }

        fn on_event(&mut self, _event: WorldEvent) -> Result<(), String> {
            Err("host rejected event".into())
        }
    }
    let mut failing = FailingHost(World::new(3, 3).expect("valid world"));
    assert!(
        run(
            "public class HostFailure extends Karel { public void run() { move(); } }",
            &mut failing
        )
        .is_err()
    );
}

#[test]
fn karel_allows_custom_turn_helpers_and_octal_literals() {
    let mut host = TestHost::new(3, 3);
    host.world
        .set_robot(Position { x: 1, y: 1 }, Direction::North)
        .unwrap();
    let source = r#"
public class Helpers extends Karel {
    public void run() {
        int count = 010;
        turnRight();
        if (count == 8) putBeeper();
    }
    private void turnRight() { turnLeft(); turnLeft(); turnLeft(); }
}
"#;
    run(source, &mut host).expect("custom turn should execute");
    assert_eq!(host.world.direction(), Direction::East);
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
}
