use iced::{
    Subscription,
    keyboard::{self, Key, key::Named},
};

/// Console-like navigation actions shared by keyboard, gamepad and both apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    Left,
    Right,
    Up,
    Down,
    Confirm,
    Back,
}

pub fn keyboard_action(event: &keyboard::Event) -> Option<NavAction> {
    let keyboard::Event::KeyPressed {
        key, repeat: false, ..
    } = event
    else {
        return None;
    };
    match key.as_ref() {
        Key::Named(Named::ArrowLeft) => Some(NavAction::Left),
        Key::Named(Named::ArrowRight) => Some(NavAction::Right),
        Key::Named(Named::ArrowUp) => Some(NavAction::Up),
        Key::Named(Named::ArrowDown) => Some(NavAction::Down),
        Key::Named(Named::Enter) => Some(NavAction::Confirm),
        Key::Named(Named::Escape) => Some(NavAction::Back),
        _ => None,
    }
}

pub fn keyboard_subscription() -> Subscription<NavAction> {
    keyboard::listen().filter_map(|event| keyboard_action(&event))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusEvent {
    Focused,
    Unfocused,
}

pub fn focus_event(event: &iced::Event) -> Option<FocusEvent> {
    match event {
        iced::Event::Window(iced::window::Event::Focused) => Some(FocusEvent::Focused),
        iced::Event::Window(iced::window::Event::Unfocused) => Some(FocusEvent::Unfocused),
        _ => None,
    }
}

fn focus_listener(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<FocusEvent> {
    focus_event(&event)
}

/// Tracks window focus so global evdev gamepad input only affects the focused app.
pub fn focus_subscription() -> Subscription<FocusEvent> {
    iced::event::listen_with(focus_listener)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        collections::HashSet,
        fs,
        path::PathBuf,
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };

    use evdev::{AbsInfo, AbsoluteAxisCode, Device, EventSummary, KeyCode};
    use iced::futures::Stream;
    use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

    use super::NavAction;

    pub fn gamepad_subscription() -> iced::Subscription<NavAction> {
        iced::Subscription::run(gamepad_stream)
    }

    fn gamepad_stream() -> impl Stream<Item = NavAction> {
        let (sender, receiver): (UnboundedSender<NavAction>, UnboundedReceiver<NavAction>) =
            unbounded();
        thread::spawn(move || scan_gamepads(sender));
        receiver
    }

    fn scan_gamepads(sender: UnboundedSender<NavAction>) {
        let active: Arc<Mutex<HashSet<PathBuf>>> = Arc::new(Mutex::new(HashSet::new()));
        loop {
            if sender.is_closed() {
                break;
            }
            let entries = match fs::read_dir("/dev/input") {
                Ok(entries) => entries,
                Err(_) => {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with("event") {
                    continue;
                }
                let path = entry.path();
                if active.lock().map(|set| set.contains(&path)).unwrap_or(true) {
                    continue;
                }
                let Ok(device) = Device::open(&path) else {
                    continue;
                };
                if !is_gamepad(&device) {
                    continue;
                }
                let axes = AxisRanges::from_device(&device);
                if let Ok(mut set) = active.lock()
                    && !set.insert(path.clone())
                {
                    continue;
                }
                let sender = sender.clone();
                let active = Arc::clone(&active);
                thread::spawn(move || {
                    run_device(device, axes, sender);
                    if let Ok(mut set) = active.lock() {
                        set.remove(&path);
                    }
                });
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    fn is_gamepad(device: &Device) -> bool {
        let has_buttons = device.supported_keys().is_some_and(|keys| {
            keys.contains(KeyCode::BTN_SOUTH)
                || keys.contains(KeyCode::BTN_EAST)
                || keys.contains(KeyCode::BTN_WEST)
                || keys.contains(KeyCode::BTN_NORTH)
                || keys.contains(KeyCode::BTN_DPAD_UP)
                || keys.contains(KeyCode::BTN_DPAD_DOWN)
                || keys.contains(KeyCode::BTN_DPAD_LEFT)
                || keys.contains(KeyCode::BTN_DPAD_RIGHT)
        });
        let has_axes = device.supported_absolute_axes().is_some_and(|axes| {
            axes.contains(AbsoluteAxisCode::ABS_X)
                || axes.contains(AbsoluteAxisCode::ABS_Y)
                || axes.contains(AbsoluteAxisCode::ABS_HAT0X)
                || axes.contains(AbsoluteAxisCode::ABS_HAT0Y)
        });
        has_buttons && has_axes
    }

    #[derive(Clone, Copy)]
    struct AxisRange {
        center: i32,
        threshold: i32,
        release: i32,
        last: i8,
    }

    impl AxisRange {
        fn new(min: i32, max: i32) -> Option<Self> {
            if max <= min {
                return None;
            }
            let center = min + (max - min) / 2;
            let half = (max - min) / 2;
            let threshold = (half / 3).max(1);
            Some(Self {
                center,
                threshold,
                release: (threshold / 2).max(1),
                last: 0,
            })
        }

        fn hat() -> Self {
            Self::new(-1, 1).unwrap_or(Self {
                center: 0,
                threshold: 1,
                release: 1,
                last: 0,
            })
        }

        fn update(&mut self, value: i32) -> Option<i8> {
            let delta = value - self.center;
            let next = if delta >= self.threshold {
                1
            } else if delta <= -self.threshold {
                -1
            } else if delta.abs() <= self.release {
                0
            } else {
                self.last
            };
            if next == self.last {
                return None;
            }
            self.last = next;
            (next != 0).then_some(next)
        }
    }

    #[derive(Clone, Copy)]
    struct AxisRanges {
        x: Option<AxisRange>,
        y: Option<AxisRange>,
        hat_x: AxisRange,
        hat_y: AxisRange,
    }

    impl AxisRanges {
        fn from_device(device: &Device) -> Self {
            let mut x = None;
            let mut y = None;
            if let Ok(infos) = device.get_absinfo() {
                for (axis, info) in infos {
                    let range = axis_range(&info);
                    if axis == AbsoluteAxisCode::ABS_X {
                        x = range;
                    } else if axis == AbsoluteAxisCode::ABS_Y {
                        y = range;
                    }
                }
            }
            Self {
                x,
                y,
                hat_x: AxisRange::hat(),
                hat_y: AxisRange::hat(),
            }
        }
    }

    fn axis_range(info: &AbsInfo) -> Option<AxisRange> {
        AxisRange::new(info.minimum(), info.maximum())
    }

    struct DeviceState {
        axes: AxisRanges,
        last_action: Option<NavAction>,
        last_at: Instant,
    }

    impl DeviceState {
        fn event(&mut self, event: EventSummary) -> Option<NavAction> {
            let action = match event {
                EventSummary::Key(_, code, value) => key_action(code, value),
                EventSummary::AbsoluteAxis(_, axis, value) => {
                    if axis == AbsoluteAxisCode::ABS_X {
                        let direction = self.axes.x.as_mut()?.update(value)?;
                        Some(if direction < 0 {
                            NavAction::Left
                        } else {
                            NavAction::Right
                        })
                    } else if axis == AbsoluteAxisCode::ABS_Y {
                        let direction = self.axes.y.as_mut()?.update(value)?;
                        Some(if direction < 0 {
                            NavAction::Up
                        } else {
                            NavAction::Down
                        })
                    } else if axis == AbsoluteAxisCode::ABS_HAT0X {
                        let direction = self.axes.hat_x.update(value)?;
                        Some(if direction < 0 {
                            NavAction::Left
                        } else {
                            NavAction::Right
                        })
                    } else if axis == AbsoluteAxisCode::ABS_HAT0Y {
                        let direction = self.axes.hat_y.update(value)?;
                        Some(if direction < 0 {
                            NavAction::Up
                        } else {
                            NavAction::Down
                        })
                    } else {
                        None
                    }
                }
                _ => None,
            }?;
            let now = Instant::now();
            if self.last_action == Some(action)
                && now.duration_since(self.last_at) < Duration::from_millis(120)
            {
                return None;
            }
            self.last_action = Some(action);
            self.last_at = now;
            Some(action)
        }
    }

    fn key_action(code: KeyCode, value: i32) -> Option<NavAction> {
        if value != 1 {
            return None;
        }
        match code {
            KeyCode::BTN_DPAD_LEFT => Some(NavAction::Left),
            KeyCode::BTN_DPAD_RIGHT => Some(NavAction::Right),
            KeyCode::BTN_DPAD_UP => Some(NavAction::Up),
            KeyCode::BTN_DPAD_DOWN => Some(NavAction::Down),
            KeyCode::BTN_SOUTH => Some(NavAction::Confirm),
            KeyCode::BTN_EAST | KeyCode::BTN_SELECT => Some(NavAction::Back),
            _ => None,
        }
    }

    fn run_device(mut device: Device, axes: AxisRanges, sender: UnboundedSender<NavAction>) {
        let mut state = DeviceState {
            axes,
            last_action: None,
            last_at: Instant::now(),
        };
        loop {
            let events = match device.fetch_events() {
                Ok(events) => events,
                Err(_) => break,
            };
            for event in events {
                if let Some(action) = state.event(EventSummary::from(event))
                    && sender.unbounded_send(action).is_err()
                {
                    return;
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn axis_range_uses_deadzone_and_triggers_once_per_tilt() {
            let mut x = AxisRange::new(-32768, 32767).unwrap();
            assert_eq!(x.update(0), None);
            assert_eq!(x.update(20000), Some(1));
            assert_eq!(x.update(25000), None);
            assert_eq!(x.update(0), None);
            assert_eq!(x.update(-20000), Some(-1));
            assert_eq!(x.update(-25000), None);
            assert_eq!(x.update(-100), None);
        }

        #[test]
        fn hat_range_triggers_on_minus_one_and_zero_releases() {
            let mut hat = AxisRange::hat();
            assert_eq!(hat.update(-1), Some(-1));
            assert_eq!(hat.update(-1), None);
            assert_eq!(hat.update(0), None);
            assert_eq!(hat.update(1), Some(1));
        }

        #[test]
        fn gamepad_buttons_map_to_console_actions() {
            assert_eq!(key_action(KeyCode::BTN_SOUTH, 1), Some(NavAction::Confirm));
            assert_eq!(key_action(KeyCode::BTN_EAST, 1), Some(NavAction::Back));
            assert_eq!(key_action(KeyCode::BTN_DPAD_LEFT, 1), Some(NavAction::Left));
            assert_eq!(key_action(KeyCode::BTN_DPAD_RIGHT, 0), None);
            assert_eq!(key_action(KeyCode::BTN_DPAD_RIGHT, 2), None);
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::gamepad_subscription;

#[cfg(not(target_os = "linux"))]
pub fn gamepad_subscription() -> Subscription<NavAction> {
    Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{
        Event, Key, Location, Modifiers,
        key::{Named, NativeCode, Physical},
    };

    fn press(key: Key) -> Event {
        Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Unidentified(NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::default(),
            text: None,
            repeat: false,
        }
    }

    #[test]
    fn keyboard_maps_arrows_enter_and_escape() {
        assert_eq!(
            keyboard_action(&press(Key::Named(Named::ArrowLeft))),
            Some(NavAction::Left)
        );
        assert_eq!(
            keyboard_action(&press(Key::Named(Named::Enter))),
            Some(NavAction::Confirm)
        );
        assert_eq!(
            keyboard_action(&press(Key::Named(Named::Escape))),
            Some(NavAction::Back)
        );
        assert_eq!(keyboard_action(&press(Key::Named(Named::Tab))), None);
    }

    #[test]
    fn focus_events_are_recognized() {
        let focused = iced::Event::Window(iced::window::Event::Focused);
        let unfocused = iced::Event::Window(iced::window::Event::Unfocused);
        assert_eq!(focus_event(&focused), Some(FocusEvent::Focused));
        assert_eq!(focus_event(&unfocused), Some(FocusEvent::Unfocused));
        let other = iced::Event::Window(iced::window::Event::CloseRequested);
        assert_eq!(focus_event(&other), None);
    }
}
