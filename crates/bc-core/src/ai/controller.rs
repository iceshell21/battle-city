//! Tank controller contract shared by keyboard, bot and teammate drivers.

use crate::entities::Tank;
use crate::systems::input::KeyboardController;
use crate::types::Input;

use super::context::AIContext;

/// One tick of driver output, recorded for debugging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankIntent {
    /// Movement intent; `None` means the direction keys were released.
    pub movement: Option<Input>,
    /// Whether fire was requested.
    pub fire: bool,
}

/// Something that drives one tank: a keyboard, a bot brain or a teammate
/// brain.
///
/// The scene calls [`TankController::movement`], applies the movement,
/// decays the tank timers and only then calls [`TankController::fire`], so a
/// fire decision sees the direction and position after this tick's move.
/// Controllers are stateful across ticks.
pub trait TankController {
    /// Movement intent of this tick.
    fn movement(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> Option<Input>;
    /// Whether fire is requested this tick.
    fn fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool;

    /// Called when a bullet of this controller hit the eagle or its guard
    /// wall. Brains react to it; most controllers ignore it.
    fn on_base_hit(&mut self) {}
}

impl TankController for KeyboardController<'_> {
    fn movement(
        &mut self,
        tank: &Tank,
        _context: &mut AIContext<'_>,
        _delta: f64,
    ) -> Option<Input> {
        KeyboardController::movement(self, tank)
    }

    fn fire(&mut self, _tank: &Tank, _context: &mut AIContext<'_>, _delta: f64) -> bool {
        KeyboardController::fire(self)
    }
}

#[cfg(test)]
mod tests {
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
}
