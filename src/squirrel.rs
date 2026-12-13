use crate::{
    model::{OrnamentKind, Silhouette, SquirrelMode, Theme},
    platform::scale,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::RECT;

pub const LEGACY_TICK_MS: u32 = 56;
pub const IDLE_TICK_MS: u32 = 180;
pub const BASE_EXPLORING_DURATION_MS: u64 = 2700;
pub const BASE_HUNGRY_DURATION_MS: u64 = 6000;
pub const BASE_EATING_DURATION_MS: u64 = 3600;
const ROUTE_COUNT: usize = 3;

pub const fn supports_pack(silhouette: Silhouette, theme: Theme) -> bool {
    matches!(silhouette, Silhouette::Spruce) && matches!(theme, Theme::Classic)
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reward {
    Acorn,
    Lantern,
    SnowGlobe,
    Fireflies,
    PolarStar,
}

impl Reward {
    const ALL: [Self; 5] = [
        Self::Acorn,
        Self::Lantern,
        Self::SnowGlobe,
        Self::Fireflies,
        Self::PolarStar,
    ];

    pub const fn unlocked(self, days: usize) -> bool {
        days >= self.day()
    }

    pub const fn for_ornament(kind: OrnamentKind) -> Option<Self> {
        match kind {
            OrnamentKind::Acorn => Some(Self::Acorn),
            OrnamentKind::ForestLantern => Some(Self::Lantern),
            OrnamentKind::SnowGlobe => Some(Self::SnowGlobe),
            _ => None,
        }
    }

    pub fn ornament_available(kind: OrnamentKind, days: usize) -> bool {
        Self::for_ornament(kind).is_none_or(|reward| reward.unlocked(days))
    }

    pub const fn day(self) -> usize {
        match self {
            Self::Acorn => 1,
            Self::Lantern => 2,
            Self::SnowGlobe => 4,
            Self::Fireflies => 7,
            Self::PolarStar => 8,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Acorn => "жёлудь",
            Self::Lantern => "лесной фонарь",
            Self::SnowGlobe => "снежный шар",
            Self::Fireflies => "гирлянда «Светлячки»",
            Self::PolarStar => "Полярная звезда",
        }
    }

    const fn thanks(self) -> &'static str {
        match self {
            Self::Acorn => "Дарю жёлудь!\nИщи в подарках.",
            Self::Lantern => "Дарю лесной фонарь!\nПовесь его на ветку.",
            Self::SnowGlobe => "Снежный шар тебе.\nВнутри своя ёлочка!",
            Self::Fireflies => "Светлячки прилетели!\nПоищи их в гирлянде.",
            Self::PolarStar => "Вот тебе звезда!\nИщи её среди верхушек.",
        }
    }

    pub fn earned_on(days: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|reward| reward.day() == days)
    }

    pub fn next_after(days: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|reward| reward.day() > days)
    }
}

#[derive(Debug, Default)]
pub struct Squirrel {
    hover_since: Option<Instant>,
    hover_used: bool,
    next_visit: Option<Instant>,
    visit: Option<Visit>,
    packed_visit: Option<crate::packed_squirrel::Visit>,
    queued_feed: bool,
    next_preview: usize,
    next_ambient: usize,
    sniff_next_r0: bool,
    next_route: usize,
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
    initial_opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Exploring,
    Hungry,
    Eating,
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

impl Pose {
    pub fn shows_eating_phrase(&self) -> bool {
        self.opacity >= 0.27 && self.mood == Mood::Eating && self.frame == 3
    }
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
        self.packed_visit = None;
        self.queued_feed = false;
        self.next_visit = None;
        self.hover_since = None;
        self.hover_used = false;
    }

    fn start(&mut self, now: Instant, mood: Mood, reward: Option<Reward>) {
        self.packed_visit = None;
        self.queued_feed = false;
        let prev = self.visit.as_ref().filter(|visit| now < visit.end);
        let perch = prev.filter(|visit| mood == Mood::Eating && visit.mood == Mood::Hungry);
        let route = if let Some(visit) = perch {
            visit.route
        } else {
            let route = self.next_route;
            self.next_route = (route + 1) % ROUTE_COUNT;
            route
        };
        let same_perch = perch.is_some();
        let stay = same_perch || mood == Mood::Hungry;
        let initial_opacity = if same_perch {
            prev.map_or(0.0, |visit| visit_opacity(visit, now))
        } else {
            0.0
        };
        let duration = match mood {
            Mood::Exploring => BASE_EXPLORING_DURATION_MS,
            Mood::Hungry => BASE_HUNGRY_DURATION_MS,
            Mood::Eating => BASE_EATING_DURATION_MS,
        };
        let phrase = self.phrase(mood, reward);
        self.visit = Some(Visit {
            start: now,
            end: now + Duration::from_millis(duration),
            mood,
            stay,
            route,
            phrase,
            initial_opacity,
        });
        self.schedule_route(now, route);
    }

    fn schedule_route(&mut self, now: Instant, route: usize) {
        self.next_visit = Some(now + Duration::from_secs(240 + (route as u64 * 41)));
    }

    fn phrase(&mut self, mood: Mood, reward: Option<Reward>) -> Option<&'static str> {
        match mood {
            Mood::Exploring => None,
            Mood::Hungry => {
                let phrase = REQUESTS[self.request_index];
                self.request_index = (self.request_index + 1) % REQUESTS.len();
                Some(phrase)
            }
            Mood::Eating => Some(if let Some(reward) = reward {
                reward.thanks()
            } else {
                let phrase = THANKS[self.thanks_index];
                self.thanks_index = (self.thanks_index + 1) % THANKS.len();
                phrase
            }),
        }
    }

    fn start_packed(&mut self, now: Instant, mood: Mood, reward: Option<Reward>) {
        self.visit = None;
        let route = self.next_route;
        self.schedule_route(now, route);
        let visit = match mood {
            Mood::Exploring => {
                let visit = crate::packed_squirrel::Visit::autonomous(now, self.next_ambient, true);
                self.next_ambient += 1;
                visit
            }
            Mood::Hungry | Mood::Eating => {
                self.next_route = (route + 1) % ROUTE_COUNT;
                let sniff = if route == 0 && mood == Mood::Hungry {
                    let sniff = self.sniff_next_r0;
                    self.sniff_next_r0 = !sniff;
                    sniff
                } else {
                    false
                };
                let phrase = self.phrase(mood, reward);
                crate::packed_squirrel::Visit::interactive(
                    now,
                    route,
                    sniff,
                    phrase.filter(|_| mood == Mood::Hungry),
                    phrase.filter(|_| mood == Mood::Eating),
                )
            }
        };
        self.packed_visit = Some(visit);
    }

    pub fn preview_long_visit(&mut self, now: Instant) {
        self.packed_visit = Some(crate::packed_squirrel::Visit::autonomous(
            now,
            self.next_preview,
            false,
        ));
        self.next_preview += 1;
    }

    pub fn packed_pose(&self) -> Option<crate::packed_squirrel::Pose> {
        self.packed_visit.as_ref()?.pose()
    }

    pub fn has_packed_visit(&self) -> bool {
        self.packed_visit.is_some()
    }

    pub fn feed_queued(&self) -> bool {
        self.queued_feed
    }

    pub fn can_feed_packed(&self) -> bool {
        self.packed_visit
            .as_ref()
            .is_none_or(|visit| visit.can_feed() || (visit.is_autonomous() && !self.feed_queued()))
    }

    pub fn feed_packed(&mut self, now: Instant, reward: Option<Reward>) -> bool {
        if !self.can_feed_packed() {
            return false;
        }
        match self.packed_visit.as_ref() {
            Some(visit) if visit.is_autonomous() => self.queued_feed = true,
            Some(_) => {
                let phrase = self.phrase(Mood::Eating, reward).unwrap();
                self.packed_visit.as_mut().unwrap().feed(phrase);
            }
            None => self.start_packed(now, Mood::Eating, reward),
        }
        true
    }

    #[cfg(test)]
    pub fn feed(&mut self, now: Instant) {
        self.feed_with(now, None);
    }

    pub fn feed_with(&mut self, now: Instant, reward: Option<Reward>) {
        self.start(now, Mood::Eating, reward);
    }

    #[cfg(test)]
    pub fn poll(
        &mut self,
        mode: SquirrelMode,
        over_tree: bool,
        over_pet: bool,
        now: Instant,
        fed_today: bool,
    ) -> bool {
        self.poll_with_pack(mode, over_tree, over_pet, now, fed_today, false)
    }

    pub fn poll_with_pack(
        &mut self,
        mode: SquirrelMode,
        over_tree: bool,
        over_pet: bool,
        now: Instant,
        fed_today: bool,
        full_pack: bool,
    ) -> bool {
        if let Some(visit) = &mut self.packed_visit {
            if mode != SquirrelMode::Off && full_pack && visit.advance(now, over_pet) {
                return false;
            }
            self.packed_visit = None;
            // The desktop starts an accepted queued feed after the visit.
            // That is when the local day (and therefore the reward) is known.
            self.queued_feed = false;
            return true;
        }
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
        let due = match mode {
            SquirrelMode::Hover if over_tree => {
                !self.hover_used
                    && now - *self.hover_since.get_or_insert(now) >= Duration::from_millis(480)
            }
            SquirrelMode::Hover => {
                self.hover_since = None;
                self.hover_used = false;
                false
            }
            SquirrelMode::Rare => {
                now >= *self
                    .next_visit
                    .get_or_insert(now + Duration::from_secs(120))
            }
            SquirrelMode::Off => false,
        };
        if self.visit.is_none() && due {
            self.hover_used = mode == SquirrelMode::Hover;
            let mood = if fed_today {
                Mood::Exploring
            } else {
                Mood::Hungry
            };
            if full_pack {
                self.start_packed(now, mood, None);
            } else {
                self.start(now, mood, None);
            }
            return true;
        }
        redraw
    }

    pub fn active(&self) -> bool {
        self.visit.is_some() || self.packed_visit.is_some()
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
            opacity: visit_opacity(visit, now),
            mood: visit.mood,
            phrase: visit.phrase,
        })
    }
}

fn visit_opacity(visit: &Visit, now: Instant) -> f32 {
    let t = now.saturating_duration_since(visit.start).as_secs_f32();
    let fade_in = visit.initial_opacity + t * 6.0;
    let fade_out = visit.end.saturating_duration_since(now).as_secs_f32() * 4.0;
    fade_in.min(fade_out).clamp(0.0, 1.0)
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
    fn packed_feeding_accepts_once_and_rejects_repeated_or_departing_visits() {
        let start = Instant::now();
        let mut pet = Squirrel::default();
        assert!(pet.feed_packed(start, Some(Reward::Acorn)));
        assert!(!pet.feed_packed(start, None));
        pet.reset();
        pet.preview_long_visit(start);
        assert!(pet.feed_packed(start, None));
        assert!(pet.feed_queued());
        assert!(!pet.feed_packed(start, None));
        pet.reset();
        assert!(!pet.feed_queued());
        pet.start_packed(start, Mood::Hungry, None);
        for tick in 1..900 {
            let time = start + Duration::from_millis(tick * 42);
            pet.poll_with_pack(SquirrelMode::Hover, false, false, time, false, true);
            if pet.has_packed_visit() && !pet.can_feed_packed() {
                assert!(!pet.feed_packed(time, Some(Reward::Acorn)));
                return;
            }
        }
        panic!("no exit phase reached");
    }

    #[test]
    fn rare_visits_wait_for_the_timer_despite_mouse_activity() {
        let start = Instant::now();
        let mut squirrel = Squirrel::default();
        assert!(!squirrel.poll(SquirrelMode::Rare, true, false, start, false));
        assert!(!squirrel.poll(
            SquirrelMode::Rare,
            true,
            false,
            start + Duration::from_secs(1),
            false,
        ));
        let due = start + Duration::from_secs(120);
        assert!(squirrel.poll(SquirrelMode::Rare, false, false, due, false));
        assert_eq!(
            squirrel.pose(Silhouette::Spruce, due).unwrap().mood,
            Mood::Hungry
        );
    }

    #[test]
    fn reward_messages_are_shown_in_the_thanks_phase() {
        let start = Instant::now();
        let mut squirrel = Squirrel::default();
        for reward in Reward::ALL {
            let day = reward.day();
            assert_eq!(Reward::earned_on(day), Some(reward));
            assert_eq!(Reward::next_after(day - 1), Some(reward));
            let fed = start + Duration::from_secs(day as u64 * 8);
            squirrel.feed_with(fed, Some(reward));
            let pickup = squirrel
                .pose(Silhouette::Spruce, fed + Duration::from_millis(900))
                .unwrap();
            let thanks = squirrel
                .pose(Silhouette::Spruce, fed + Duration::from_millis(2700))
                .unwrap();
            assert!(!pickup.shows_eating_phrase());
            assert!(thanks.shows_eating_phrase());
            assert_eq!(thanks.phrase, Some(reward.thanks()));
        }
        assert_eq!(Reward::earned_on(6), None);
        assert_eq!(Reward::next_after(8), None);
        assert!(!Reward::ornament_available(OrnamentKind::ForestLantern, 1));
        assert!(Reward::ornament_available(OrnamentKind::ForestLantern, 2));
        assert!(!Reward::ornament_available(OrnamentKind::SnowGlobe, 3));
        assert!(Reward::ornament_available(OrnamentKind::SnowGlobe, 4));
    }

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
    fn feeding_changes_routes_and_finishes_with_the_nut_pose() {
        let now = Instant::now();
        let mut squirrel = Squirrel::default();
        squirrel.feed(now);
        let elapsed = now + Duration::from_secs(2);
        let first = squirrel.pose(Silhouette::Spruce, elapsed).unwrap();
        assert_eq!(first.frame, 3);
        squirrel.feed(now);
        let new_route = squirrel.pose(Silhouette::Spruce, elapsed).unwrap();
        let fir = squirrel.pose(Silhouette::Fir, elapsed).unwrap();
        assert_ne!(first.foot, new_route.foot);
        assert!((fir.foot[0] - 0.5).abs() < (new_route.foot[0] - 0.5).abs());
    }

    #[test]
    fn hungry_squirrel_waits_under_the_cursor_and_eats_on_the_same_branch() {
        let now = Instant::now();
        let mut squirrel = Squirrel::default();
        squirrel.poll(SquirrelMode::Hover, true, false, now, false);
        let visit = now + Duration::from_millis(500);
        assert!(squirrel.poll(SquirrelMode::Hover, true, false, visit, false));
        let before_exit = visit + Duration::from_millis(5750);
        squirrel.poll(SquirrelMode::Hover, false, true, before_exit, false);
        let after_exit = visit + Duration::from_millis(6700);
        let hungry = squirrel.pose(Silhouette::Spruce, after_exit).unwrap();
        assert_eq!(hungry.mood, Mood::Hungry);
        assert!(
            squirrel
                .pose(Silhouette::Spruce, after_exit + Duration::from_secs(1))
                .is_none()
        );
        squirrel.feed(after_exit);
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
                squirrel.start(visit, mood, None);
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

    #[test]
    fn built_in_sprites_use_all_three_routes_without_feeding_progress() {
        let now = Instant::now();
        let mut squirrel = Squirrel::default();
        let ends: Vec<_> = (0..3)
            .map(|step| {
                let start = now + Duration::from_secs(step * 10);
                squirrel.feed(start);
                let leap = squirrel
                    .pose(Silhouette::Spruce, start + Duration::from_millis(650))
                    .unwrap();
                assert!(matches!(leap.frame, 1 | 2));
                let end = squirrel
                    .pose(Silhouette::Spruce, start + Duration::from_secs(2))
                    .unwrap();
                assert_eq!(end.frame, 3);
                end.foot
            })
            .collect();
        assert_eq!(ends, [[0.69, 0.75], [0.29, 0.72], [0.67, 0.60]]);
    }
}
