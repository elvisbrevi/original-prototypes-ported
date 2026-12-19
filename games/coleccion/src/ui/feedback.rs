use museo::{MAX_BOTONES, Pulsados};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Prev,
    Next,
    Play,
    Settings,
    Mute,
    Exhibit(usize),
    Pause,
    Option(usize),
    Audio(usize),
    Back,
}

#[derive(Clone, Copy)]
pub enum Action {
    Play,
    Settings,
    Pause,
    Resume,
    Retry,
    Leave,
    CloseAudio,
}

impl Action {
    pub fn sound(self) -> &'static str {
        match self {
            Self::Play | Self::Settings | Self::Retry => "confirmar",
            Self::Pause => "pausa",
            Self::Resume => "reanudar",
            Self::Leave | Self::CloseAudio => "volver",
        }
    }
}

struct Press {
    age: f32,
    release: f32,
    held: bool,
}

impl Default for Press {
    fn default() -> Self {
        Self {
            age: 1.,
            release: 1.,
            held: false,
        }
    }
}
impl Press {
    fn push(&mut self) {
        self.held = true;
        self.age = 0.;
        self.release = 0.;
    }
    fn update(&mut self, dt: f32, held: bool) {
        self.age += dt;
        self.held &= held;
        if !self.held && self.age > 0.055 {
            self.release += dt;
        }
    }
    fn depth(&self) -> f32 {
        // Even a tap that began and ended between frames gets a visible stroke.
        if self.release > 0.16 {
            return 0.;
        }
        let travel = (0.46 + self.age * 12.).min(1.);
        let t = self.release / 0.16;
        travel * (1. - t).powi(2) * (t * 4.2).cos()
    }
}

pub struct Feedback {
    active: Option<Button>,
    face: Press,
    next: Option<Action>,
    pub slide: f32,
    pub switched: f32,
    // Left, right, up, down, B, A. One spring per finger contact.
    controls: [Press; 4 + MAX_BOTONES],
}

impl Default for Feedback {
    fn default() -> Self {
        Self {
            active: None,
            face: Press::default(),
            next: None,
            slide: 0.,
            switched: 1.,
            controls: Default::default(),
        }
    }
}

impl Feedback {
    pub fn select(&mut self, direction: f32) {
        self.slide = direction;
        self.switched = 0.;
    }
    pub fn press(&mut self, button: Button) {
        self.active = Some(button);
        self.face.push();
    }
    pub fn depth(&self, button: Button) -> f32 {
        if self.active == Some(button) {
            self.face.depth()
        } else {
            0.
        }
    }
    pub fn queue(&mut self, button: Button, action: Action) {
        self.press(button);
        self.next = Some(action);
    }
    pub fn switching_track(&self) -> bool {
        matches!(self.next, Some(Action::Play | Action::Leave))
    }
    pub fn waiting(&self) -> bool {
        self.next.is_some()
    }

    pub fn advance(&mut self, dt: f32, held: bool) -> Option<Action> {
        self.slide = self.slide.signum() * (self.slide.abs() - dt / 0.22).max(0.);
        self.switched += dt;
        self.face.update(dt, held || self.waiting());
        // Only a screen change waits for the cap to depress. Simulation input
        // and the pause itself take effect on the original press frame.
        if self.waiting() && self.face.age >= 0.075 {
            self.active = None;
            return self.next.take();
        }
        None
    }

    pub fn pad(&mut self, dt: f32, p: &Pulsados) -> bool {
        let mut click = false;
        let inputs = [p.izquierda, p.derecha, p.arriba, p.abajo]
            .into_iter()
            .chain(p.botones);
        for (spring, down) in self.controls.iter_mut().zip(inputs) {
            if down && !spring.held {
                spring.push();
                click = true;
            }
            spring.update(dt, down);
        }
        click
    }
    pub fn travel(&self, index: usize) -> f32 {
        self.controls[index].depth()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_taps_depress_rebound_and_settle() {
        let mut ui = Feedback::default();
        ui.press(Button::Next);
        ui.advance(0.05, false);
        assert_eq!(ui.depth(Button::Next), 1.);
        assert_eq!(ui.depth(Button::Prev), 0.);
        ui.advance(0.08, false);
        assert!(ui.depth(Button::Next) < 0.);
        ui.advance(0.12, false);
        assert_eq!(ui.depth(Button::Next), 0.);
    }
    #[test]
    fn navigation_runs_once_and_controls_are_independent() {
        let mut ui = Feedback::default();
        ui.queue(Button::Play, Action::Play);
        assert!(ui.advance(0.04, false).is_none());
        assert!(matches!(ui.advance(0.04, false), Some(Action::Play)));
        assert!(ui.advance(1., true).is_none());
        let mut p = Pulsados {
            izquierda: true,
            ..Default::default()
        };
        assert!(ui.pad(0.05, &p));
        assert!(!ui.pad(0.05, &p));
        p.botones[0] = true;
        assert!(ui.pad(0.05, &p));
        p.izquierda = false;
        assert!(!ui.pad(0.2, &p));
        assert_eq!((ui.travel(0), ui.travel(4)), (0., 1.));
    }
}
