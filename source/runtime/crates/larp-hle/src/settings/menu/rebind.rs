//! Modal capture policy only. No keyboard API, input synthesis, file writes or device mapping.
pub(super) type Window = (usize, u64);
const VK_ESC: u8 = 0x1B;
const VK_DELETE: u8 = 0x2E;
const PAD_B: u32 = 0x8;
const NEUTRAL_SAMPLES: u8 = 2;
const MOUSE_VKS: [u8; 5] = [1, 2, 4, 5, 6];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BindingDomain { KeyboardMouse, Controller }

pub(super) struct Frame<'a> {
    pub window: Option<Window>,
    pub navigation: u32,
    pub keys: &'a [u8],
    pub mouse_buttons: u8,
    /// Current digital inputs only; no synthetic movement and no analog drift.
    pub pad_buttons: u32,
    pub settings_vk: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Input { Key(u8), Mouse(u8), Controller(u32) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step { Wait, Ready, InvalidWindow, Ambiguous, Cancel, Clear, Candidate(Input) }

#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    window: Window,
    domain: BindingDomain,
    neutral: u8,
    finished: bool,
}

impl Capture {
    pub(super) fn new(window: Window, domain: BindingDomain) -> Self {
        Self { window, domain, neutral: 0, finished: false }
    }

    pub(super) fn window(self) -> Window { self.window }

    pub(super) fn step(&mut self, frame: Frame<'_>) -> Step {
        if self.finished { return Step::Wait; }
        if frame.window != Some(self.window) || self.window.0 == 0 {
            self.finished = true;
            return Step::InvalidWindow;
        }

        if self.neutral < NEUTRAL_SAMPLES {
            if frame.navigation == 0 && frame.pad_buttons == 0 && frame.mouse_buttons == 0 && frame.keys.is_empty() {
                self.neutral += 1;
                if self.neutral == NEUTRAL_SAMPLES { return Step::Ready; }
            } else {
                self.neutral = 0;
            }
            return Step::Wait;
        }

        // Cancel wins over every simultaneously sampled candidate.
        if frame.keys.contains(&VK_ESC) || frame.pad_buttons & PAD_B != 0 {
            self.finished = true;
            return Step::Cancel;
        }
        if frame.keys == [VK_DELETE] && frame.mouse_buttons == 0 && frame.pad_buttons == 0 {
            self.finished = true;
            return Step::Clear;
        }
        let eligible = |v: u8| v >= 8 && v != VK_DELETE && v != frame.settings_vk;
        let mut single_key = None;
        let mut keys = 0;
        for vk in frame.keys.iter().copied().filter(|&k| eligible(k)) {
            if Some(vk) != single_key {
                single_key = Some(vk);
                keys += 1;
            }
        }
        let mut mouse = frame.mouse_buttons & 0x1F;
        if let Some(i) = MOUSE_VKS.iter().position(|&vk| vk == frame.settings_vk) {
            mouse &= !(1 << i);
        }
        let pad = frame.pad_buttons;
        let candidate_count = keys + mouse.count_ones() + pad.count_ones();
        if candidate_count == 0 { return Step::Wait; }
        let requested_domain = if pad != 0 { BindingDomain::Controller } else { BindingDomain::KeyboardMouse };
        if candidate_count != 1 || requested_domain != self.domain {
            self.neutral = 0;
            return Step::Ambiguous;
        }
        self.finished = true;
        Step::Candidate(match requested_domain {
            BindingDomain::Controller => Input::Controller(pad),
            BindingDomain::KeyboardMouse if mouse != 0 => Input::Mouse(MOUSE_VKS[mouse.trailing_zeros() as usize]),
            BindingDomain::KeyboardMouse => match single_key {
                Some(vk) => Input::Key(vk),
                None => return Step::Wait,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Window = (123, 1);
    fn frame(keys: &[u8], mouse_buttons: u8, pad_buttons: u32) -> Frame<'_> {
        Frame { window: Some(W), navigation: 0, keys, mouse_buttons, pad_buttons, settings_vk: 0x79 }
    }
    fn arm(capture: &mut Capture) {
        assert_eq!(capture.step(frame(&[],0,0)), Step::Wait);
        assert_eq!(capture.step(frame(&[],0,0)), Step::Ready);
    }

    #[test]
    fn held_opener_and_every_device_have_to_go_neutral_first() {
        let mut c = Capture::new(W, BindingDomain::KeyboardMouse);
        assert_eq!(c.step(frame(&[13],0,0)), Step::Wait);
        assert_eq!(c.step(frame(&[],1,0)), Step::Wait);
        assert_eq!(c.step(frame(&[],0,4)), Step::Wait);
        arm(&mut c);
        assert_eq!(c.step(frame(&[],0x10,0)), Step::Candidate(Input::Mouse(6)));
    }

    #[test]
    fn cancel_is_first_and_both_focus_loss_and_resize_invalidate() {
        let mut c = Capture::new(W, BindingDomain::KeyboardMouse);
        arm(&mut c);
        assert_eq!(c.clone().step(frame(&[65, 27],1,0)), Step::Cancel);
        assert_eq!(c.clone().step(frame(&[65],1,PAD_B)), Step::Cancel);
        let mut f = frame(&[65],0,0); f.window = None;
        assert_eq!(c.clone().step(f), Step::InvalidWindow);
        let mut f = frame(&[65],0,0); f.window = Some((W.0, W.1 + 1));
        assert_eq!(c.step(f), Step::InvalidWindow);
    }

    #[test]
    fn ambiguous_devices_or_chords_require_neutral_again() {
        let mut c = Capture::new(W, BindingDomain::KeyboardMouse);
        arm(&mut c);
        assert_eq!(c.step(frame(&[65],4,0)), Step::Ambiguous);
        assert_eq!(c.step(frame(&[65],0,0)), Step::Wait);
        arm(&mut c);
        assert_eq!(c.step(frame(&[46],0,0)), Step::Clear);
    }

    #[test]
    fn controller_domain_returns_one_digital_button_only() {
        let mut c = Capture::new(W, BindingDomain::Controller);
        arm(&mut c);
        assert_eq!(c.clone().step(frame(&[],0,16|32)), Step::Ambiguous);
        assert_eq!(c.step(frame(&[],0,16)), Step::Candidate(Input::Controller(16)));
        assert_eq!(c.step(frame(&[],0,16)), Step::Wait);
    }
}
