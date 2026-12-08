use super::*;

impl<'a> Machine<'a> {
    pub(super) fn move_robot(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if !world.front_is_clear() {
            return Err(Self::error(span, "Karel cannot move through a wall"));
        }
        let from = world.robot;
        let direction = world.direction;
        let to = World::neighbor(from, direction)
            .ok_or_else(|| Self::error(span, "Karel cannot move outside the world"))?;
        world.robot = to;
        self.event(host, WorldEvent::Moved { from, to }, span)
    }

    pub(super) fn turn(
        &mut self,
        right: bool,
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let world = host.world();
        world.direction = if right {
            world.direction.right()
        } else {
            world.direction.left()
        };
        let direction = world.direction;
        self.event(host, WorldEvent::Turned { direction }, span)
    }

    pub(super) fn put_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if world.beeper_bag == Some(0) {
            return Err(Self::error(span, "Karel's beeper bag is empty"));
        }
        let position = world.robot;
        let current = world.beepers_at(position);
        let next = current
            .checked_add(1)
            .ok_or_else(|| Self::error(span, "beeper pile count overflowed"))?;
        if let Some(bag) = &mut world.beeper_bag {
            *bag -= 1;
        }
        world.beepers.insert(position, next);
        self.event(host, WorldEvent::PutBeeper { position }, span)
    }

    pub(super) fn pick_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        let position = world.robot;
        let current = world.beepers_at(position);
        if current == 0 {
            return Err(Self::error(span, "there is no beeper on this corner"));
        }
        let bag = world.beeper_bag.unwrap_or(0);
        let next_bag = if world.beeper_bag.is_some() {
            Some(
                bag.checked_add(1)
                    .ok_or_else(|| Self::error(span, "Karel's beeper bag count overflowed"))?,
            )
        } else {
            None
        };
        if current == 1 {
            world.beepers.remove(&position);
        } else {
            world.beepers.insert(position, current - 1);
        }
        world.beeper_bag = next_bag;
        self.event(host, WorldEvent::PickedBeeper { position }, span)
    }

    pub(super) fn event(
        &self,
        host: &mut impl Host,
        event: WorldEvent,
        span: Span,
    ) -> Result<(), RunError> {
        host.on_event(event)
            .map_err(|message| Self::error(span, format!("world event handler failed: {message}")))
    }
}
