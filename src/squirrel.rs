use crate::{
    model::{Silhouette, SquirrelMode, Theme},
    platform::scale,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;

const CLASSIC_JUMP_FRAMES: u32 = 36;
const CLASSIC_JUMP_FPS: u128 = 24;
const CLASSIC_JUMP_START_MS: u128 = 200;
const CLASSIC_LANDING_MS: u128 = CLASSIC_JUMP_START_MS + 1500;
const PERCH_FPS: u128 = 12;
const FEED_PICKUP_FRAMES: u32 = 6;
const FEED_CHEW_FRAMES: u32 = 8;

const REQUESTS: &[&str] = &[
    "Орехи где,\nЛебовски?",
    "Орех. Это база.",
    "Бюджет на орехи\nгде?",
    "Жду орех.\nДедлайн сегодня.",
    "Слышь, человек.\nОрех есть?",
    "С тебя орех.\nС меня хвост.",
    "План на день.\nНайти орех.",
    "Алло, это склад?\nОрехи подвезли?",
    "Нужен орех.\nСрочно и вкусно.",
    "Где мой\nореховый бонус?",
    "Бартер?\nЯ милая. Ты с орехом.",
    "Орехи есть?\nА если найду?",
    "Откройте.\nОреховый контроль.",
    "Не трогай ёлку.\nТрогай белку.",
    "Я на ветке.\nОрех в пути?",
    "Ореховый отдел\nждёт ответа.",
    "Не хватает\nодного хруста.",
    "Орех сам себя\nне съест.",
    "Орех бы.\nЯ за него всё.",
    "Премия нужна.\nВ орехах.",
    "Проверь карман.\nВдруг там орех.",
    "Нашла ёлку.\nПотеряла орех.",
    "Ты. Я. Орех.\nПредложение века.",
    "Хочу орех.\nЭто не учения.",
];

const THANKS: &[&str] = &[
    "Хрум. Сделка закрыта.",
    "Орех принят.",
    "Хрум\nи порядок.",
    "Спасибо, коллега.",
    "Квест закрыт.\nОрех мой.",
    "Орех зачтён.\nХвост доволен.",
    "Хрум. Вот это\nпремия.",
    "Вкусно. И точка.",
    "Кормёжка\nнереально хороша.",
    "Орех получен.\nРаботаю хвостом.",
    "Спасибо.\nЯ запомню этот хрум.",
    "Ну всё.\nЯ в ореховом раю.",
];

#[derive(Debug, Default)]
pub struct Squirrel {
    hover_since: Option<Instant>,
    hover_used: bool,
    next_visit: Option<Instant>,
    visit: Option<Visit>,
    route: usize,
    request_index: usize,
    thanks_index: usize,
}

#[derive(Debug)]
struct Visit {
    start: Instant,
    end: Instant,
    mood: Mood,
    stay: bool,
    route: usize,
    phrase: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Exploring,
    Hungry,
    Eating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassicClip {
    Jump,
    Wait,
    FeedStart,
    FeedLand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassicPose {
    pub route: usize,
    pub clip: ClassicClip,
    pub frame: u32,
}

#[derive(Clone, Copy)]
pub struct Pose {
    pub foot: [f32; 2],
    pub frame: usize,
    pub left: bool,
    pub opacity: f32,
    pub mood: Mood,
    pub phrase: Option<&'static str>,
}

impl Squirrel {
    pub fn new(seed: usize) -> Self {
        Self {
            request_index: seed % REQUESTS.len(),
            thanks_index: seed % THANKS.len(),
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        self.visit = None;
        self.next_visit = None;
        self.hover_since = None;
        self.hover_used = false;
    }

    fn start(&mut self, now: Instant, mood: Mood, days: usize) {
        let same_perch = mood == Mood::Eating
            && self
                .visit
                .as_ref()
                .is_some_and(|visit| visit.mood == Mood::Hungry);
        if !same_perch {
            let routes = if days >= 3 { 3 } else { 1 };
            self.route = (self.route + 1) % routes;
        }
        let duration = match mood {
            Mood::Exploring => 2700,
            Mood::Hungry => 6000,
            Mood::Eating => 3600,
        };
        let phrase = match mood {
            Mood::Exploring => None,
            Mood::Hungry => {
                let phrase = REQUESTS[self.request_index];
                self.request_index = (self.request_index + 1) % REQUESTS.len();
                Some(phrase)
            }
            Mood::Eating => {
                let phrase = THANKS[self.thanks_index];
                self.thanks_index = (self.thanks_index + 1) % THANKS.len();
                Some(phrase)
            }
        };
        self.visit = Some(Visit {
            start: now,
            end: now + Duration::from_millis(duration),
            mood,
            stay: same_perch || mood == Mood::Hungry || days == 0,
            route: self.route,
            phrase,
        });
        self.next_visit = Some(now + Duration::from_secs(240 + (self.route as u64 * 41)));
    }

    pub fn feed(&mut self, now: Instant, days: usize) {
        self.start(now, Mood::Eating, days);
    }

    pub fn poll(
        &mut self,
        mode: SquirrelMode,
        over_tree: bool,
        over_pet: bool,
        now: Instant,
        days: usize,
        fed_today: bool,
    ) -> bool {
        let mut redraw = false;
        if let Some(visit) = &mut self.visit
            && visit.mood == Mood::Hungry
            && over_pet
        {
            visit.end = visit.end.max(now + Duration::from_millis(1450));
        }
        if self.visit.as_ref().is_some_and(|visit| now >= visit.end) {
            self.visit = None;
            redraw = true;
        }
        let over_tree = over_tree || over_pet;
        if !over_tree {
            self.hover_since = None;
            self.hover_used = false;
        }
        let hover = over_tree
            && !self.hover_used
            && now - *self.hover_since.get_or_insert(now) >= Duration::from_millis(480);
        let rare = mode == SquirrelMode::Rare
            && now
                >= *self
                    .next_visit
                    .get_or_insert(now + Duration::from_secs(120));
        if self.visit.is_none() && (hover || rare) {
            self.hover_used = over_tree;
            self.start(
                now,
                if fed_today {
                    Mood::Exploring
                } else {
                    Mood::Hungry
                },
                days,
            );
            return true;
        }
        redraw
    }

    pub fn active(&self) -> bool {
        self.visit.is_some()
    }

    pub fn classic_pose(
        &self,
        theme: Theme,
        silhouette: Silhouette,
        now: Instant,
    ) -> Option<ClassicPose> {
        let visit = self.visit.as_ref()?;
        if theme != Theme::Classic || silhouette != Silhouette::Spruce || now >= visit.end {
            return None;
        }
        let elapsed = now.saturating_duration_since(visit.start).as_millis();
        let perch_frame = |ms| (ms * PERCH_FPS / 1000) as u32;
        let feed_frame = |ms| {
            let frame = perch_frame(ms);
            // After picking up the acorn, only repeat the chewing section.
            if frame < FEED_PICKUP_FRAMES {
                frame
            } else {
                FEED_PICKUP_FRAMES + (frame - FEED_PICKUP_FRAMES) % FEED_CHEW_FRAMES
            }
        };
        let (clip, frame) = match (visit.mood, visit.stay) {
            (Mood::Hungry, _) | (Mood::Exploring, true) => {
                (ClassicClip::Wait, perch_frame(elapsed) % 12)
            }
            (Mood::Eating, true) => (ClassicClip::FeedStart, feed_frame(elapsed)),
            (Mood::Eating, false) if elapsed >= CLASSIC_LANDING_MS => (
                ClassicClip::FeedLand,
                feed_frame(elapsed - CLASSIC_LANDING_MS),
            ),
            _ => {
                let elapsed = elapsed.saturating_sub(CLASSIC_JUMP_START_MS);
                let frame = (elapsed * CLASSIC_JUMP_FPS / 1000)
                    .min(u128::from(CLASSIC_JUMP_FRAMES - 1)) as u32;
                (ClassicClip::Jump, frame)
            }
        };
        Some(ClassicPose {
            route: visit.route,
            clip,
            frame,
        })
    }

    pub fn pose(&self, silhouette: Silhouette, now: Instant) -> Option<Pose> {
        let visit = self.visit.as_ref()?;
        if now >= visit.end {
            return None;
        }
        let t = (now - visit.start).as_secs_f32();
        let path = match visit.route {
            1 => [[0.63, 0.58], [0.50, 0.64], [0.29, 0.72]],
            2 => [[0.36, 0.48], [0.49, 0.52], [0.67, 0.60]],
            _ => [[0.28, 0.71], [0.47, 0.67], [0.69, 0.75]],
        };
        let mut foot = path[0];
        let mut frame = if visit.stay && visit.mood == Mood::Eating {
            3
        } else {
            0
        };
        let running = !visit.stay && (0.62..1.70).contains(&t);
        if running {
            let along = (t - 0.62) / 1.08 * 2.0;
            let i = if along < 1.0 { 0 } else { 1 };
            let a = along - i as f32;
            foot = std::array::from_fn(|j| path[i][j] + (path[i + 1][j] - path[i][j]) * a);
            foot[1] -= (a * std::f32::consts::PI).sin() * 0.055;
            frame = 1 + (t * 12.0) as usize % 2;
        } else if !visit.stay && t >= 1.70 {
            foot = path[2];
            frame = if visit.mood == Mood::Eating { 3 } else { 0 };
        }
        foot[0] = 0.5 + (foot[0] - 0.5) * silhouette.branch_width();
        Some(Pose {
            foot,
            frame,
            left: if running {
                path[2][0] < path[0][0]
            } else {
                !visit.stay && t >= 1.70
            },
            opacity: (t * 6.0)
                .min((visit.end - now).as_secs_f32() * 4.0)
                .clamp(0.0, 1.0),
            mood: visit.mood,
            phrase: visit.phrase,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BubbleLayout {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub tail: i32,
    pub tail_height: i32,
    pub below: bool,
    pub title_size: i32,
    pub hint_size: i32,
    pub padding: i32,
}

impl BubbleLayout {
    pub fn new(
        work: RECT,
        pet: RECT,
        dpi: u32,
        tree_height: i32,
        phrase: &str,
        hungry: bool,
    ) -> Self {
        let work_width = (work.right - work.left).max(1);
        let work_height = (work.bottom - work.top).max(1);
        let margin = scale(10, dpi).min(work_width / 8).min(work_height / 8);
        let logical_tree = tree_height * 96 / dpi.max(1) as i32;
        let title_size = scale((20 + logical_tree / 52).clamp(22, 33), dpi);
        let hint_size = scale((14 + logical_tree / 145).clamp(15, 19), dpi);
        let padding = scale(12, dpi);
        let lines = phrase.lines().count().max(1) as i32;
        let longest = phrase
            .lines()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0) as i32;
        let width = (longest * title_size * 63 / 100 + padding * 2)
            .max(scale(if hungry { 212 } else { 170 }, dpi))
            .min(scale(455, dpi))
            .min(work_width - margin * 2);
        let tail_height = scale(9, dpi).min((work_height - margin * 2) / 6);
        let height = (padding * 2
            + lines * title_size * 6 / 5
            + if hungry {
                hint_size * 6 / 5 + scale(4, dpi)
            } else {
                0
            }
            + tail_height)
            .min(work_height - margin * 2);
        let midpoint = pet.left + (pet.right - pet.left) / 2;
        let x = (midpoint - width / 2).clamp(work.left + margin, work.right - margin - width);
        let gap = scale(3, dpi);
        let above = pet.top - gap - height;
        let below = above < work.top + margin;
        let desired_y = if below { pet.bottom + gap } else { above };
        let y = desired_y.clamp(work.top + margin, work.bottom - margin - height);
        let corner = padding.min(width / 2);
        let tail = (midpoint - x).clamp(corner, width - corner);
        Self {
            x,
            y,
            width,
            height,
            tail,
            tail_height,
            below,
            title_size,
            hint_size,
            padding,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_requires_a_dwell_and_a_fresh_entry_for_the_next_visit() {
        let start = Instant::now();
        let mut squirrel = Squirrel::default();
        let mut poll = |ms, over| {
            squirrel.poll(
                SquirrelMode::Hover,
                over,
                false,
                start + Duration::from_millis(ms),
                0,
                true,
            )
        };
        assert!(!poll(0, true));
        assert!(!poll(479, true));
        assert!(poll(480, true));
        assert!(poll(3180, true));
        assert!(!poll(4500, true));
        assert!(!poll(4600, false));
        assert!(!poll(4700, true));
        assert!(poll(5180, true));
    }

    #[test]
    fn classic_spruce_jump_uses_the_approved_timeline() {
        let start = Instant::now();
        let mut squirrel = Squirrel::default();
        squirrel.start(start, Mood::Exploring, 1);
        let frame = |ms| {
            squirrel
                .classic_pose(
                    Theme::Classic,
                    Silhouette::Spruce,
                    start + Duration::from_millis(ms),
                )
                .map(|pose| pose.frame)
        };
        assert_eq!(frame(0), Some(0));
        assert_eq!(frame(241), Some(0));
        assert_eq!(frame(242), Some(1));
        assert_eq!(frame(950), Some(18));
        assert_eq!(frame(1699), Some(35));
        assert_eq!(frame(2699), Some(35));
        assert_eq!(frame(2700), None);
        assert!(
            squirrel
                .classic_pose(Theme::Retro, Silhouette::Spruce, start)
                .is_none()
        );
        assert!(
            squirrel
                .classic_pose(Theme::Classic, Silhouette::Fir, start)
                .is_none()
        );
        assert!(
            squirrel
                .classic_pose(Theme::Classic, Silhouette::Pine, start)
                .is_none()
        );
    }

    #[test]
    fn classic_routes_advance_and_feeding_keeps_the_hungry_perch() {
        let start = Instant::now();
        let mut squirrel = Squirrel::default();
        let at = |squirrel: &Squirrel, ms| {
            squirrel
                .classic_pose(
                    Theme::Classic,
                    Silhouette::Spruce,
                    start + Duration::from_millis(ms),
                )
                .unwrap()
        };
        for route in [1, 2, 0] {
            squirrel.start(start, Mood::Exploring, 3);
            assert_eq!(
                at(&squirrel, 950),
                ClassicPose {
                    route,
                    clip: ClassicClip::Jump,
                    frame: 18
                }
            );
        }
        squirrel.start(start, Mood::Hungry, 4);
        let hungry = squirrel.pose(Silhouette::Spruce, start).unwrap();
        let waiting = at(&squirrel, 0);
        assert_eq!(waiting.clip, ClassicClip::Wait);
        assert_ne!(at(&squirrel, 300).frame, waiting.frame);
        assert!(hungry.phrase.is_some());
        squirrel.feed(start, 5);
        let eating = squirrel.pose(Silhouette::Spruce, start).unwrap();
        assert_eq!(
            at(&squirrel, 0),
            ClassicPose {
                route: waiting.route,
                clip: ClassicClip::FeedStart,
                frame: 0
            }
        );
        assert_eq!(at(&squirrel, 500).frame, 6);
        assert_eq!(at(&squirrel, 1167).frame, 6);
        assert_eq!(eating.foot, hungry.foot);
        assert_eq!((eating.frame, eating.mood), (3, Mood::Eating));
        assert!(eating.phrase.is_some());

        squirrel.feed(start, 5);
        let in_flight = at(&squirrel, 1699);
        let landed = at(&squirrel, 1700);
        assert_eq!(in_flight.clip, ClassicClip::Jump);
        assert_eq!(
            landed,
            ClassicPose {
                route: in_flight.route,
                clip: ClassicClip::FeedLand,
                frame: 0
            }
        );
    }

    #[test]
    fn feeding_unlocks_routes_and_finishes_with_the_nut_pose() {
        let now = Instant::now();
        let mut squirrel = Squirrel::default();
        squirrel.feed(now, 2);
        let elapsed = now + Duration::from_secs(2);
        let first = squirrel.pose(Silhouette::Spruce, elapsed).unwrap();
        assert_eq!(first.frame, 3);
        squirrel.feed(now, 3);
        let new_route = squirrel.pose(Silhouette::Spruce, elapsed).unwrap();
        let fir = squirrel.pose(Silhouette::Fir, elapsed).unwrap();
        assert_ne!(first.foot, new_route.foot);
        assert!((fir.foot[0] - 0.5).abs() < (new_route.foot[0] - 0.5).abs());
    }

    #[test]
    fn hungry_squirrel_waits_under_the_cursor_and_eats_on_the_same_branch() {
        let now = Instant::now();
        let mut squirrel = Squirrel::default();
        squirrel.poll(SquirrelMode::Hover, true, false, now, 4, false);
        let visit = now + Duration::from_millis(500);
        assert!(squirrel.poll(SquirrelMode::Hover, true, false, visit, 4, false));
        let before_exit = visit + Duration::from_millis(5750);
        squirrel.poll(SquirrelMode::Hover, false, true, before_exit, 4, false);
        let after_exit = visit + Duration::from_millis(6700);
        let hungry = squirrel.pose(Silhouette::Spruce, after_exit).unwrap();
        assert_eq!(hungry.mood, Mood::Hungry);
        assert!(
            squirrel
                .pose(Silhouette::Spruce, after_exit + Duration::from_secs(1))
                .is_none()
        );
        squirrel.feed(after_exit, 5);
        let eating = squirrel
            .pose(Silhouette::Spruce, after_exit + Duration::from_millis(100))
            .unwrap();
        assert_eq!(eating.mood, Mood::Eating);
        assert_eq!(eating.foot, hungry.foot);
        assert_eq!(eating.frame, 3);
    }

    #[test]
    fn captions_change_between_visits_and_stay_fixed_during_one_visit() {
        let start = Instant::now();
        let mut squirrel = Squirrel::new(15);
        for mood in [Mood::Hungry, Mood::Eating] {
            let mut previous = None;
            for i in 0..6 {
                let visit = start + Duration::from_secs(i * 8);
                squirrel.start(visit, mood, 1);
                let first = squirrel.pose(Silhouette::Spruce, visit).unwrap().phrase;
                assert!(first.is_some() && first != previous);
                let later = squirrel
                    .pose(Silhouette::Spruce, visit + Duration::from_secs(2))
                    .unwrap();
                assert_eq!(later.phrase, first);
                previous = first;
            }
        }
    }

    #[test]
    fn bubble_can_widen_the_small_tree_and_stays_in_the_monitor_work_area() {
        let work = RECT {
            left: -1920,
            top: -120,
            right: 0,
            bottom: 1120,
        };
        let pet = RECT {
            left: -1907,
            top: -110,
            right: -1884,
            bottom: -88,
        };
        let small = BubbleLayout::new(work, pet, 96, 148, "Орехи где,\nЛебовски?", true);
        assert!(small.width > 148 && small.title_size >= 22);
        assert!(small.below && small.y >= pet.bottom);
        assert!(small.x >= work.left && small.x + small.width <= work.right);
        let pet = RECT {
            left: -40,
            top: 1000,
            right: -11,
            bottom: 1050,
        };
        let large = BubbleLayout::new(work, pet, 144, 900, "Бюджет на орехи\nгде?", true);
        assert!(!large.below && large.y + large.height < pet.top);
        assert!(large.x >= work.left && large.x + large.width <= work.right);
        assert!(large.title_size > small.title_size);
    }
}
