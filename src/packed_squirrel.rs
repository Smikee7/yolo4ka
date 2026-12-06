use crate::long_visits::Frame;
use std::time::Instant;

const FPS: u32 = 24;
const WAIT_TICKS: u64 = 3 * FPS as u64;
const RARE_INTERVAL: usize = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Segment {
    block: usize,
    first: usize,
    last: usize,
}

const fn segment(block: usize, first: usize, last: usize) -> Segment {
    Segment { block, first, last }
}

impl Segment {
    const fn len(self) -> u64 {
        (self.last - self.first + 1) as u64
    }

    fn frame(self, offset: u64) -> Frame {
        Frame {
            clip: self.block,
            index: self.first + offset as usize,
            fade: 255,
        }
    }
}

struct Request {
    lead_in: Segment,
    wait: Segment,
    bridge: Segment,
    bridge_from: usize,
    phrase_frames: (usize, usize),
}

struct Feeding {
    action: Segment,
    thanks: (usize, usize),
    exit: Option<Segment>,
}

struct Route {
    approach: Segment,
    request: Request,
    feed_a: Feeding,
    feed_b: Feeding,
    leave: Segment,
}

// Inclusive frame indexes from the full ELOVIS1 catalog. The sentinel slots at
// the edges of intermediate blocks must never become part of the timeline.
const ROUTES: [Route; 3] = [
    Route {
        approach: segment(7, 0, 136),
        request: Request {
            lead_in: segment(8, 1, 128),
            wait: segment(8, 129, 153),
            bridge: segment(9, 1, 10),
            bridge_from: 129,
            phrase_frames: (17, 47),
        },
        feed_a: Feeding {
            action: segment(12, 1, 197),
            thanks: (66, 94),
            exit: Some(segment(13, 1, 76)),
        },
        feed_b: Feeding {
            action: segment(14, 1, 189),
            thanks: (77, 89),
            exit: Some(segment(15, 1, 64)),
        },
        leave: segment(16, 1, 103),
    },
    Route {
        approach: segment(3, 0, 131),
        request: Request {
            lead_in: segment(17, 1, 133),
            wait: segment(17, 134, 154),
            bridge: segment(18, 1, 8),
            bridge_from: 134,
            phrase_frames: (13, 109),
        },
        feed_a: Feeding {
            action: segment(19, 1, 248),
            thanks: (44, 73),
            exit: None,
        },
        feed_b: Feeding {
            action: segment(20, 1, 283),
            thanks: (89, 111),
            exit: None,
        },
        leave: segment(21, 1, 166),
    },
    Route {
        approach: segment(4, 0, 106),
        request: Request {
            lead_in: segment(23, 1, 130),
            wait: segment(23, 131, 151),
            bridge: segment(24, 1, 4),
            bridge_from: 131,
            phrase_frames: (1, 84),
        },
        feed_a: Feeding {
            action: segment(25, 1, 246),
            thanks: (44, 79),
            exit: None,
        },
        feed_b: Feeding {
            action: segment(26, 1, 248),
            thanks: (74, 97),
            exit: None,
        },
        leave: segment(27, 1, 173),
    },
];

const R0_SNIFF: Request = Request {
    lead_in: segment(10, 1, 134),
    wait: segment(10, 135, 159),
    bridge: segment(11, 1, 8),
    bridge_from: 159,
    phrase_frames: (78, 159),
};
const R0_SNIFF_RETURN: Segment = segment(10, 160, 246);

const AUTONOMOUS: [Segment; 7] = [
    segment(0, 0, 211),
    segment(1, 0, 204),
    segment(2, 0, 213),
    segment(3, 0, 219),
    segment(4, 0, 193),
    segment(5, 0, 216),
    segment(6, 0, 84),
];
const DUO: [Segment; 2] = [ROUTES[1].approach, segment(22, 1, 222)];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Request,
    FeedA,
    FeedB,
    Leave,
}

#[derive(Debug)]
enum Phase {
    Approach,
    Request,
    Wait,
    Bridge,
    SniffReturn,
    Feeding,
    Exit(Segment),
    Autonomous {
        segment: Segment,
        next: Option<Segment>,
    },
    Done,
}

#[derive(Debug)]
pub struct Visit {
    route: usize,
    sniff: bool,
    start: Instant,
    phase_start: u64,
    presented_tick: u64,
    phase: Phase,
    action: Action,
    wait_until: u64,
    exit_wait_at: Option<u64>,
    request_phrase: Option<&'static str>,
    thanks_phrase: Option<&'static str>,
}

pub struct Pose {
    pub frame: Frame,
    pub clickable: bool,
    pub phrase: Option<&'static str>,
}

impl Visit {
    pub fn interactive(
        now: Instant,
        route: usize,
        sniff: bool,
        request_phrase: Option<&'static str>,
        thanks_phrase: Option<&'static str>,
    ) -> Self {
        Self {
            route,
            sniff,
            start: now,
            phase_start: 0,
            presented_tick: 0,
            phase: Phase::Approach,
            action: if thanks_phrase.is_some() {
                Action::FeedB
            } else {
                Action::Request
            },
            wait_until: 0,
            exit_wait_at: None,
            request_phrase,
            thanks_phrase,
        }
    }

    pub fn autonomous(now: Instant, index: usize, automatic: bool) -> Self {
        let mut visit = Self::interactive(now, 0, false, None, None);
        visit.phase = if automatic && (index + 1).is_multiple_of(RARE_INTERVAL) {
            Phase::Autonomous {
                segment: DUO[0],
                next: Some(DUO[1]),
            }
        } else {
            let index = index - if automatic { index / RARE_INTERVAL } else { 0 };
            Phase::Autonomous {
                segment: AUTONOMOUS[index % AUTONOMOUS.len()],
                next: None,
            }
        };
        visit
    }

    fn ticks(&self, now: Instant) -> u64 {
        (now.saturating_duration_since(self.start).as_micros() * u128::from(FPS) / 1_000_000) as u64
    }

    fn request(&self) -> &'static Request {
        if self.sniff {
            &R0_SNIFF
        } else {
            &ROUTES[self.route].request
        }
    }

    fn feeding(&self) -> &'static Feeding {
        let route = &ROUTES[self.route];
        if self.action == Action::FeedB {
            &route.feed_b
        } else {
            &route.feed_a
        }
    }

    pub fn can_feed(&self) -> bool {
        self.action == Action::Request
            && matches!(self.phase, Phase::Approach | Phase::Request | Phase::Wait)
    }

    pub fn feed(&mut self, phrase: &'static str) {
        self.action = Action::FeedA;
        self.thanks_phrase = Some(phrase);
    }

    pub fn is_autonomous(&self) -> bool {
        matches!(self.phase, Phase::Autonomous { .. })
    }

    fn after_bridge(&self) -> Phase {
        match self.action {
            Action::FeedA | Action::FeedB => Phase::Feeding,
            Action::Leave => Phase::Exit(ROUTES[self.route].leave),
            Action::Request => unreachable!(),
        }
    }

    pub fn advance(&mut self, now: Instant, hovered: bool) -> bool {
        let tick = self.ticks(now);
        let route = &ROUTES[self.route];
        let request = self.request();
        loop {
            let elapsed = tick.saturating_sub(self.phase_start);
            let (length, next) = match self.phase {
                Phase::Approach => (
                    route.approach.len(),
                    if self.action == Action::FeedB {
                        Phase::Feeding
                    } else {
                        Phase::Request
                    },
                ),
                Phase::Request => (request.lead_in.len(), Phase::Wait),
                Phase::Wait => {
                    if self.action == Action::Request && tick >= self.wait_until {
                        self.action = Action::Leave;
                    }
                    if self.action == Action::Request {
                        if hovered {
                            self.wait_until = self.wait_until.max(tick + FPS as u64);
                        }
                        self.presented_tick = tick;
                        return true;
                    }
                    if self.sniff && self.action == Action::Leave {
                        let end = *self.exit_wait_at.get_or_insert_with(|| {
                            (elapsed / request.wait.len() + 1) * request.wait.len()
                        });
                        // The sniff takes its own direct return to the approach
                        // anchor, then continues with the normal unfed exit.
                        (end, Phase::SniffReturn)
                    } else {
                        let cycle = request.wait.len();
                        let anchor = (request.bridge_from - request.wait.first) as u64;
                        let last = *self.exit_wait_at.get_or_insert_with(|| {
                            elapsed + (anchor + cycle - elapsed % cycle) % cycle
                        });
                        (last + 1, Phase::Bridge)
                    }
                }
                Phase::Bridge => (request.bridge.len(), self.after_bridge()),
                Phase::Feeding => {
                    let feed = self.feeding();
                    (
                        feed.action.len(),
                        feed.exit.map_or(Phase::Done, Phase::Exit),
                    )
                }
                Phase::Exit(segment) => (segment.len(), Phase::Done),
                Phase::SniffReturn => (R0_SNIFF_RETURN.len(), self.after_bridge()),
                Phase::Autonomous { segment, next } => (
                    segment.len(),
                    next.map_or(Phase::Done, |segment| Phase::Autonomous {
                        segment,
                        next: None,
                    }),
                ),
                Phase::Done => return false,
            };
            if elapsed < length {
                self.presented_tick = tick;
                return true;
            }
            if self.presented_tick < self.phase_start + length - 1 {
                // A late WM_TIMER must still display the anchor that the next
                // segment was stitched to. Catch up within the segment only.
                self.phase_start = tick - (length - 1);
                self.presented_tick = tick;
                return true;
            }
            self.phase_start += length;
            if matches!(next, Phase::Wait) {
                self.wait_until = self.phase_start + WAIT_TICKS;
            }
            self.phase = next;
        }
    }

    pub fn pose(&self) -> Option<Pose> {
        let request = self.request();
        let elapsed = self.presented_tick.saturating_sub(self.phase_start);
        let segment = match self.phase {
            Phase::Approach => ROUTES[self.route].approach,
            Phase::Request => request.lead_in,
            Phase::Wait => request.wait,
            Phase::Bridge => request.bridge,
            Phase::Feeding => self.feeding().action,
            Phase::SniffReturn => R0_SNIFF_RETURN,
            Phase::Exit(segment) | Phase::Autonomous { segment, .. } => segment,
            Phase::Done => return None,
        };
        let offset = if matches!(self.phase, Phase::Wait) {
            elapsed % segment.len()
        } else {
            elapsed.min(segment.len() - 1)
        };
        let frame = segment.frame(offset);
        let clickable =
            self.action == Action::Request && matches!(self.phase, Phase::Request | Phase::Wait);
        let phrase = if clickable
            && (matches!(self.phase, Phase::Wait)
                || (request.phrase_frames.0..=request.phrase_frames.1).contains(&frame.index))
        {
            self.request_phrase
        } else if matches!(self.phase, Phase::Feeding) {
            let (first, last) = self.feeding().thanks;
            self.thanks_phrase
                .filter(|_| (first..=last).contains(&frame.index))
        } else {
            None
        };
        Some(Pose {
            frame,
            clickable,
            phrase,
        })
    }

    pub fn timer_ms() -> u32 {
        1000 / FPS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(start: Instant, tick: u64) -> Instant {
        start + Duration::from_micros((tick * 1_000_000).div_ceil(u64::from(FPS)))
    }

    #[test]
    fn clicks_in_request_and_wait_preserve_the_anchor_on_every_route() {
        for (route_index, route) in ROUTES.iter().enumerate() {
            for sniff in [false, true]
                .into_iter()
                .filter(|sniff| !sniff || route_index == 0)
            {
                let request = if sniff { &R0_SNIFF } else { &route.request };
                let first = route.approach.len();
                let wait = first + request.lead_in.len();
                for clicked in [first, first + 25, wait, wait + 12, wait + 39] {
                    let start = Instant::now();
                    let mut visit =
                        Visit::interactive(start, route_index, sniff, Some("request"), None);
                    let mut previous = None;
                    let mut entered_bridge = false;
                    let mut thanked = false;
                    let mut final_frame = None;
                    for tick in 0..800 {
                        if !visit.advance(at(start, tick), false) {
                            break;
                        }
                        let pose = visit.pose().unwrap();
                        let current = (pose.frame.clip, pose.frame.index);
                        if tick == clicked {
                            assert!(pose.clickable);
                            visit.feed("thanks");
                            assert_eq!(visit.pose().unwrap().frame.index, pose.frame.index);
                            assert!(!visit.pose().unwrap().clickable);
                        }
                        if current.0 == request.bridge.block && !entered_bridge {
                            assert_eq!(previous, Some((request.wait.block, request.bridge_from)));
                            assert_eq!(current.1, request.bridge.first);
                            entered_bridge = true;
                        }
                        if pose.phrase == Some("thanks") {
                            assert_eq!(current.0, route.feed_a.action.block);
                            assert!(
                                (route.feed_a.thanks.0..=route.feed_a.thanks.1)
                                    .contains(&current.1)
                            );
                            thanked = true;
                        }
                        previous = Some(current);
                        final_frame = Some(current);
                    }
                    let last = route.feed_a.exit.unwrap_or(route.feed_a.action);
                    assert_eq!(final_frame, Some((last.block, last.last)));
                    assert!(entered_bridge && thanked);
                }
            }
        }
    }

    #[test]
    fn timer_jitter_retains_the_exit_anchor_and_autonomous_duo_uses_two_slices() {
        let start = Instant::now();
        let route = &ROUTES[0];
        let mut visit = Visit::interactive(start, 0, false, None, Some("thanks"));
        let mut last = (0, 0);
        for tick in (0..700).step_by(3) {
            if !visit.advance(at(start, tick), false) {
                break;
            }
            let frame = visit.pose().unwrap().frame;
            if frame.clip == route.feed_b.exit.unwrap().block && last.0 == route.feed_b.action.block
            {
                assert_eq!(last.1, route.feed_b.action.last);
            }
            last = (frame.clip, frame.index);
        }
        assert_eq!(last, (15, 64));
        let mut duo = Visit::autonomous(start, RARE_INTERVAL - 1, true);
        assert_eq!(duo.pose().unwrap().frame.clip, 3);
        assert!(duo.advance(at(start, 131), false));
        assert_eq!(duo.pose().unwrap().frame.index, 131);
        assert!(duo.advance(at(start, 132), false));
        let pose = duo.pose().unwrap();
        assert_eq!((pose.frame.clip, pose.frame.index), (22, 1));
        assert!(!pose.clickable);
    }

    #[test]
    fn unfed_visits_leave_after_the_wait_without_skipping_the_return() {
        for (index, sniff) in [(0, false), (0, true), (1, false), (2, false)] {
            let start = Instant::now();
            let mut visit = Visit::interactive(start, index, sniff, Some("request"), None);
            let mut last = None;
            let mut returned = false;
            for tick in 0..800 {
                if !visit.advance(at(start, tick), false) {
                    break;
                }
                let pose = visit.pose().unwrap();
                assert_ne!(pose.frame.clip, ROUTES[index].feed_a.action.block);
                assert_ne!(pose.frame.clip, ROUTES[index].feed_b.action.block);
                returned |= if sniff {
                    pose.frame.clip == R0_SNIFF_RETURN.block
                        && pose.frame.index == R0_SNIFF_RETURN.last
                } else {
                    pose.frame.clip == ROUTES[index].request.bridge.block
                };
                last = Some((pose.frame.clip, pose.frame.index));
            }
            let leave = ROUTES[index].leave;
            assert!(returned);
            assert_eq!(last, Some((leave.block, leave.last)));
        }
    }
}
