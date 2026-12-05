//! Gamepad sticks as a d-pad. Keys and pad buttons are bound in `controls`.

use gilrs::Axis;
use tinybird_core::GbaButton;

const AXIS_DEADZONE: f32 = 0.5;

/// Return the stick axes we treat as the primary directional input.
pub fn is_direction_axis(axis: Axis) -> bool {
    matches!(
        axis,
        Axis::LeftStickX | Axis::LeftStickY | Axis::DPadX | Axis::DPadY
    )
}

/// Convert stick and d-pad axes into directional button presses.
pub fn buttons_from_axes(left_x: f32, left_y: f32, dpad_x: f32, dpad_y: f32) -> GbaButton {
    let x = strongest_axis(left_x, dpad_x);
    let y = strongest_axis(left_y, dpad_y);

    let mut buttons = GbaButton::empty();
    if x <= -AXIS_DEADZONE {
        buttons |= GbaButton::LEFT;
    } else if x >= AXIS_DEADZONE {
        buttons |= GbaButton::RIGHT;
    }

    if y <= -AXIS_DEADZONE {
        buttons |= GbaButton::UP;
    } else if y >= AXIS_DEADZONE {
        buttons |= GbaButton::DOWN;
    }

    buttons
}

fn strongest_axis(a: f32, b: f32) -> f32 {
    if a.abs() >= b.abs() {
        a
    } else {
        b
    }
}
