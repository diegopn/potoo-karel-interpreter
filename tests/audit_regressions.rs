use potoo_karel_interpreter::{
    Color, Direction, Host, Position, RunError, World, WorldEvent, parse, run,
};

struct RecordingHost {
    world: World,
    events: Vec<WorldEvent>,
    reject: bool,
}

impl RecordingHost {
    fn new() -> Self {
        Self {
            world: World::new(4, 2).unwrap(),
            events: Vec::new(),
            reject: false,
        }
    }
}

impl Host for RecordingHost {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }
    fn random(&mut self, _probability: f64) -> bool {
        panic!("endpoints must not call the host")
    }
    fn on_event(&mut self, event: WorldEvent) -> Result<(), String> {
        self.events.push(event);
        if self.reject {
            Err("rejected".into())
        } else {
            Ok(())
        }
    }
}

fn program(body: &str) -> String {
    format!("class A extends SuperKarel {{ public void run() {{ {body} }} }}")
}

#[test]
fn names_resolve_locals_before_color_convenience_and_calls() {
    let source = "class A extends SuperKarel { private int red() { return 3; } public void run() { int red = 1; int RED = 2; if (red + RED == red()) putBeeper(); paintCorner(Color.RED); } }";
    let mut host = RecordingHost::new();
    run(source, &mut host).unwrap();
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert_eq!(
        host.world.color_at(Position { x: 1, y: 1 }),
        Some(Color::Red)
    );
}

#[test]
fn compound_assignments_narrow_like_java_and_simple_assignment_stays_strict() {
    let mut host = RecordingHost::new();
    run(&program("int n = 3; n /= 2.0; n += 0.9; n *= 3.9; if (n == 3) putBeeper(); int large = 1; large /= 0.0; if (large == 2147483647) putBeeper(); int zero = 0; zero /= 0.0; if (zero == 0) putBeeper();"), &mut host).unwrap();
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 3);
    assert!(run(&program("int n = 1; n = 2.0;"), &mut host).is_err());
}

#[test]
fn floating_point_zero_and_nan_follow_ieee_but_integer_zero_fails() {
    let mut host = RecordingHost::new();
    run(&program("double infinity = 1.0 / 0.0; double nan = 0.0 % 0.0; if (infinity > 0.0 && nan != nan) putBeeper();"), &mut host).unwrap();
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert!(run(&program("int n = 1 / 0;"), &mut host).is_err());
    assert!(run(&program("int n = 1 % 0;"), &mut host).is_err());
}

#[test]
fn invalid_programs_are_rejected_before_world_effects_even_in_dead_code() {
    for body in [
        "move(); if (false) missing();",
        "move(); if (true || missing()) putBeeper();",
        "move(); if (1) putBeeper();",
        "move(); if (1 == true) putBeeper();",
        "move(); if (move() == move()) putBeeper();",
        "move(); move(putBeeper());",
        "move(); int n; if (false) putBeeper(); if (n == 0) putBeeper();",
        "move(); int n = 1; { int n = 2; }",
        "move(); for (int n = 0; n < 1; n++) { int n = 1; }",
    ] {
        let mut host = RecordingHost::new();
        let error = run(&program(body), &mut host).unwrap_err();
        assert!(matches!(error, RunError::Runtime(_)), "{body}: {error}");
        assert!(host.events.is_empty(), "{body}");
        assert_eq!(host.world.robot_position(), Position { x: 1, y: 1 });
    }
    let mut host = RecordingHost::new();
    let source = "class A extends Karel { public void run() { move(); } private int unused(int n) { { int n = 1; } return 0; } }";
    assert!(run(source, &mut host).is_err());
    assert!(host.events.is_empty());
}

#[test]
fn valid_scopes_and_branch_initialization_are_accepted() {
    let mut host = RecordingHost::new();
    run(&program("int n; if (frontIsClear()) { n = 1; } else { n = 2; } { int x = n; } { int x = n; } if (n == 1) putBeeper();"), &mut host).unwrap();
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert!(run("class A extends Karel { public void run() { move(); } private void f(int n) { int n = 1; } }", &mut host).is_err());
}

#[test]
fn host_errors_identify_callback_and_preserve_already_changed_world() {
    let mut host = RecordingHost::new();
    host.reject = true;
    let error = run(
        "class A extends Karel {\n public void run() { move(); }\n}",
        &mut host,
    )
    .unwrap_err();
    match error {
        RunError::Host(message) => {
            assert!(message.contains("2:"));
            assert!(message.contains("rejected"));
        }
        other => panic!("unexpected error {other}"),
    }
    assert_eq!(host.world.robot_position(), Position { x: 2, y: 1 });
}

#[test]
fn wall_queries_from_outside_are_blocked() {
    let world = World::new(2, 2).unwrap();
    for (position, direction) in [
        (Position { x: 0, y: 1 }, Direction::East),
        (Position { x: 3, y: 1 }, Direction::West),
        (Position { x: 1, y: 0 }, Direction::North),
        (Position { x: 1, y: 3 }, Direction::South),
    ] {
        assert!(world.has_wall(position, direction));
    }
}

#[test]
fn modifiers_and_directives_are_checked() {
    for source in [
        "class A extends Karel { public private void run() {} }",
        "class A extends Karel { public public void run() {} }",
        "class A extends Karel { public static void run() {} }",
        "private class A extends Karel { public void run() {} }",
        "import ; class A extends Karel { public void run() {} }",
        "import stanford.karel class A extends Karel { public void run() {} }",
        "package foo.*; class A extends Karel { public void run() {} }",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
    parse("package school.karel; import stanford.karel.*; import static java.lang.Math.PI; public final class A extends Karel { public void run() {} }").unwrap();
    let mut host = RecordingHost::new();
    assert!(run("class A extends Karel { public void run() {} private static void helper() { move(); } }", &mut host).is_err());
}

#[test]
fn real_literal_forms_endpoints_and_expression_depth() {
    let mut host = RecordingHost::new();
    run(&program("double half = .5; double tenth = 1e-1; if (half == 0.5 && tenth == 0.1 && !random(0.0) && random(1.0)) putBeeper();"), &mut host).unwrap();
    assert_eq!(host.world.beepers_at(Position { x: 1, y: 1 }), 1);
    assert!(parse(&program("double n = 1e-;")).is_err());
    let flat = format!("int n = {}1;", "1 + ".repeat(100));
    assert!(parse(&program(&flat)).is_err());
    parse(&program("int n = 1 + 2 + 3;")).unwrap();
}

#[test]
fn repeated_execution_preserves_validation_and_world_effects() {
    use potoo_karel_interpreter::{Direction, World, execute, parse};

    let program = parse("class Test extends Karel { public void run() { turnLeft(); } }").unwrap();
    let mut world = World::new(1, 1).unwrap();
    execute(&program, &mut world).unwrap();
    assert_eq!(world.direction(), Direction::North);
    execute(&program, &mut world).unwrap();
    assert_eq!(world.direction(), Direction::West);

    let invalid = parse("class Test extends Karel { public void run() { missing(); } }").unwrap();
    let first = execute(&invalid, &mut world).unwrap_err().to_string();
    let second = execute(&invalid, &mut world).unwrap_err().to_string();
    assert_eq!(first, second);
    assert_eq!(world.direction(), Direction::West);
}
