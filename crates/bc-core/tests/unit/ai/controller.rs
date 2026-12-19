use super::*;
use crate::map::TerrainMap;
use crate::rng::SeededRng;
use crate::session::Pilot;
use crate::systems::input::{InputState, KeyCode, PlayerControls};
use crate::types::{Direction, TankSide};

const UP: KeyCode = KeyCode::new(1);
const DOWN: KeyCode = KeyCode::new(2);
const LEFT: KeyCode = KeyCode::new(3);
const RIGHT: KeyCode = KeyCode::new(4);
const FIRE: KeyCode = KeyCode::new(5);

fn controls() -> PlayerControls {
    PlayerControls::new(UP, DOWN, LEFT, RIGHT, FIRE)
}

struct FixedInput;

impl InputState for FixedInput {
    fn last_pressed(&self, codes: &[KeyCode]) -> Option<KeyCode> {
        codes.first().copied()
    }

    fn consume_fire(&self, _code: KeyCode) -> bool {
        true
    }

    fn fire_pressed(&self, _controls: &PlayerControls) -> bool {
        true
    }

    fn touched(&self, _controls: &PlayerControls) -> bool {
        true
    }

    fn held(&self, _controls: &PlayerControls) -> bool {
        true
    }

    fn end_tick(&mut self) {}
}

fn with_context(test: impl FnOnce(&mut AIContext<'_>)) {
    let terrain = TerrainMap::new();
    let mut rng = SeededRng::new(1);
    let mut context = AIContext {
        terrain: &terrain,
        tanks: &[],
        bullets: &[],
        power_ups: &[],
        restricted_areas: Vec::new(),
        spots: &[],
        random: &mut rng,
        time: 0.0,
        stage_number: 1,
        players: vec![None],
        pilots: vec![Pilot::Human],
    };
    test(&mut context);
}

#[test]
fn test_keyboard_controller_implements_the_trait() {
    let input = FixedInput;
    let controls = controls();
    let mut controller = KeyboardController::new(&input, &controls);
    let mut tank = Tank::new(1, TankSide::Player, 0.0, 0.0);
    tank.direction = Direction::Up;
    with_context(|context| {
        assert_eq!(
            TankController::movement(&mut controller, &tank, context, 16.0),
            Some(Input::Forward { max_distance: None })
        );
        assert!(TankController::fire(&mut controller, &tank, context, 16.0));
    });
}

struct MockController;

impl TankController for MockController {
    fn movement(
        &mut self,
        _tank: &Tank,
        _context: &mut AIContext<'_>,
        _delta: f64,
    ) -> Option<Input> {
        Some(Input::Turn {
            direction: Direction::Left,
        })
    }

    fn fire(&mut self, _tank: &Tank, _context: &mut AIContext<'_>, _delta: f64) -> bool {
        true
    }
}

#[test]
fn test_stores_controllers_as_trait_objects() {
    let mut controllers: Vec<Box<dyn TankController>> = vec![Box::new(MockController)];
    let tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
    with_context(|context| {
        assert_eq!(
            controllers[0].movement(&tank, context, 16.0),
            Some(Input::Turn {
                direction: Direction::Left
            })
        );
        assert!(controllers[0].fire(&tank, context, 16.0));
    });
}

#[test]
fn test_intent_records_both_outputs() {
    let intent = TankIntent {
        movement: Some(Input::Forward { max_distance: None }),
        fire: true,
    };
    assert_eq!(intent.movement, Some(Input::Forward { max_distance: None }));
    assert!(intent.fire);
}
