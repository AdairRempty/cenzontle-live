//! The scoreboard of a TikTok battle: the points of each side, the time left and who is helping the most.
//! TikTok documents none of this: what does not come, or comes in another way, is left out instead of being made up.

use crate::protobuf::Fields;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The longest that makes sense. With more, the time came in another way.
const MAX_MS: i64 = 60 * 60_000;
/// After its time, TikTok still takes a moment to say the last points.
const GRACE_MS: u64 = 10_000;
/// How long the result stays.
const REST_MS: u64 = 15_000;
/// Without news for this long and without knowing when it ends, it ended.
const SILENCE_MS: u64 = 5 * 60_000;
const MAX_HELPERS: usize = 3;
/// At most eight people go live together.
const MAX_PEOPLE: usize = 8;

/// What one message says. What it does not say stays empty.
#[derive(Debug, Default, PartialEq, Clone, Serialize, Deserialize)]
pub struct Report {
    battle: i64,
    /// Whoever is live here.
    host: i64,
    what: What,
    left_ms: Option<u64>,
    /// Number and nick.
    names: Vec<(i64, String)>,
    /// Number and points.
    points: Vec<(i64, i64)>,
    /// Those of the host's side, from most to least.
    helpers: Vec<Helper>,
    /// Who goes together. Empty if everyone goes on their own.
    teams: Vec<Vec<i64>>,
}

#[derive(Debug, Default, PartialEq, Clone, Copy, Serialize, Deserialize)]
enum What {
    #[default]
    Points,
    Start,
    End,
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub struct Helper {
    pub nick: String,
    points: i64,
}

/// `WebcastLinkMicBattle`: it starts, it ends or it is being arranged.
pub fn read_battle(body: &[u8], host: i64) -> Option<Report> {
    let mut r = Report { host, ..Default::default() };
    let (mut sent, mut settings, mut action) = (0, None, 0);
    for (n, v) in Fields(body) {
        match n {
            1 => sent = number(v.bytes(), 4),
            2 => r.battle = v.integer(),
            3 => settings = Some(v.bytes()),
            4 => action = v.integer(),
            5 => r.add_points(number(v.bytes(), 1), find(v.bytes(), 2).map_or(0, |result| number(result, 3))),
            9 => r.read_army(v.bytes()),
            10 => {
                let user = find(v.bytes(), 2).and_then(|info| find(info, 1)).unwrap_or_default();
                let nick = Fields(user).find(|(n, _)| *n == 2).map(|(_, v)| v.text()).unwrap_or_default();
                if r.names.len() < MAX_PEOPLE && number(user, 1) != 0 {
                    r.names.push((number(user, 1), nick));
                }
            }
            14 => {
                let mut team = vec![];
                for (_, v) in Fields(v.bytes()).filter(|(n, _)| *n == 2) {
                    // Several numbers in a row come packed.
                    match v.bytes() {
                        [] => team.push(v.integer()),
                        packed => team.extend(varints(packed)),
                    }
                }
                r.add_team(team);
            }
            18 => r.read_team(v.bytes()),
            _ => {}
        }
    }
    r.left_ms = settings.and_then(|s| left(s, sent));
    r.what = match action {
        4 => What::Start,
        5 | 6 => What::End,
        // Invitations and what is agreed before: there is no battle yet.
        1..=3 | 7.. => return None,
        _ => What::Points,
    };
    (r.battle != 0).then_some(r)
}

/// `WebcastLinkMicArmies`: how the points are going. It is also the first thing whoever connects in the middle sees.
pub fn read_points(body: &[u8], host: i64) -> Option<Report> {
    let mut r = Report { host, ..Default::default() };
    let (mut sent, mut settings) = (0, None);
    for (n, v) in Fields(body) {
        match n {
            1 => sent = number(v.bytes(), 4),
            2 => r.battle = v.integer(),
            3 => r.read_army(v.bytes()),
            7 if v.integer() == 2 => r.what = What::End,
            14 => r.read_team(v.bytes()),
            18 => settings = Some(v.bytes()),
            _ => {}
        }
    }
    r.left_ms = settings.and_then(|s| left(s, sent));
    (r.battle != 0).then_some(r)
}

impl Report {
    fn add_points(&mut self, who: i64, points: i64) {
        if who != 0 && self.points.len() < MAX_PEOPLE && !self.points.iter().any(|(id, _)| *id == who) {
            self.points.push((who, points.max(0)));
        }
    }

    fn add_team(&mut self, mut team: Vec<i64>) {
        team.retain(|id| *id != 0);
        if self.teams.len() < MAX_PEOPLE && team.len() > 1 && team.len() <= MAX_PEOPLE && !self.teams.contains(&team) {
            self.teams.push(team);
        }
    }

    /// Whose they are, their points and who gave them.
    fn read_army(&mut self, entry: &[u8]) {
        let (who, army) = (number(entry, 1), find(entry, 2).unwrap_or_default());
        self.add_points(who, number(army, 2));
        if who == self.host && who != 0 && self.helpers.is_empty() {
            let mut all: Vec<_> = Fields(army)
                .filter(|(n, _)| *n == 1)
                .map(|(_, v)| Helper {
                    nick: Fields(v.bytes()).find(|(n, _)| *n == 3).map(|(_, v)| v.text()).unwrap_or_default(),
                    points: number(v.bytes(), 2),
                })
                .filter(|h| !h.nick.is_empty() && h.points > 0)
                .collect();
            all.sort_by_key(|h| std::cmp::Reverse(h.points));
            // More than those shown, because some may be blocked.
            all.truncate(MAX_HELPERS * 3);
            self.helpers = all;
        }
    }

    fn read_team(&mut self, team: &[u8]) {
        let people: Vec<_> = Fields(team).filter(|(n, _)| *n == 2).map(|(_, v)| (number(v.bytes(), 1), number(v.bytes(), 2))).collect();
        people.iter().for_each(|(who, points)| self.add_points(*who, *points));
        self.add_team(people.into_iter().map(|(who, _)| who).collect());
    }
}

/// What is left of it, by TikTok's own clock: the computer's may be wrong.
fn left(settings: &[u8], sent: i64) -> Option<u64> {
    let (mut start, mut seconds, mut end) = (0, 0, 0);
    for (n, v) in Fields(settings) {
        match n {
            2 => start = v.integer(),
            3 => seconds = v.integer(),
            10 => end = v.integer(),
            _ => {}
        }
    }
    if end == 0 && start > 0 && seconds > 0 {
        end = start.saturating_add(seconds.saturating_mul(1000));
    }
    let left = end.saturating_sub(sent);
    (end > 0 && sent > 0 && (0..=MAX_MS).contains(&left)).then_some(left as u64)
}

fn find(data: &[u8], field: u32) -> Option<&[u8]> {
    Fields(data).find(|(n, _)| *n == field).map(|(_, v)| v.bytes())
}

fn number(data: &[u8], field: u32) -> i64 {
    Fields(data).find(|(n, _)| *n == field).map_or(0, |(_, v)| v.integer())
}

fn varints(packed: &[u8]) -> Vec<i64> {
    let (mut all, mut n, mut shift) = (vec![], 0u64, 0);
    for b in packed {
        n |= u64::from(b & 0x7f).checked_shl(shift).unwrap_or(0);
        shift += 7;
        if b & 0x80 == 0 {
            all.push(n as i64);
            (n, shift) = (0, 0);
        }
    }
    all.truncate(MAX_PEOPLE);
    all
}

/// The battle on screen, or none.
#[derive(Default)]
pub struct Battle {
    now: Option<Going>,
    /// The one that ended last: its late messages must not bring it back.
    ended: i64,
}

struct Going {
    report: Report,
    ends: Option<u64>,
    heard: u64,
    /// When its result leaves.
    over: Option<u64>,
}

/// One side, for the overlay and the API.
#[derive(Debug, PartialEq, Clone)]
pub struct Side {
    pub nicks: Vec<String>,
    pub points: i64,
    pub ours: bool,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Started,
    Ended,
}

impl Battle {
    pub fn hear(&mut self, r: &Report, now: u64) -> Option<News> {
        if r.battle == self.ended {
            // The final points may arrive after its end.
            if let Some(g) = self.now.as_mut().filter(|g| g.report.battle == r.battle) {
                g.add(r);
            }
            return None;
        }
        let new = self.now.as_ref().is_none_or(|g| g.report.battle != r.battle);
        if new && r.what == What::End {
            return None;
        }
        if new {
            self.now = Some(Going { report: Report { battle: r.battle, host: r.host, ..Default::default() }, ends: None, heard: now, over: None });
        }
        let g = self.now.as_mut()?;
        g.heard = now;
        g.ends = r.left_ms.map(|left| now + left).or(g.ends);
        g.add(r);
        if r.what == What::End {
            return self.end(now);
        }
        new.then_some(News::Started)
    }

    fn end(&mut self, now: u64) -> Option<News> {
        let g = self.now.as_mut()?;
        g.over = Some(now + REST_MS);
        self.ended = g.report.battle;
        Some(News::Ended)
    }

    /// What is due by now: the end nobody announced, or its result leaving.
    pub fn step(&mut self, now: u64) -> Option<News> {
        if self.next().is_none_or(|t| t > now) {
            return None;
        }
        if self.now.as_ref().is_some_and(|g| g.over.is_some()) {
            self.now = None;
            return None;
        }
        self.end(now)
    }

    pub fn next(&self) -> Option<u64> {
        self.now.as_ref().map(|g| g.over.unwrap_or(g.ends.map_or(g.heard + SILENCE_MS, |t| t + GRACE_MS)))
    }

    /// The host's side goes first. A nick nobody said is empty.
    pub fn sides(&self) -> Vec<Side> {
        let Some(r) = self.now.as_ref().map(|g| &g.report) else { return vec![] };
        let mut people: Vec<i64> = r.points.iter().map(|p| p.0).collect();
        people.extend(r.names.iter().map(|p| p.0));
        let mut sides: Vec<Vec<i64>> = r.teams.clone();
        for id in people {
            if !sides.iter().any(|s| s.contains(&id)) {
                sides.push(vec![id]);
            }
        }
        sides.sort_by_key(|s| !s.contains(&r.host));
        let side = |ids: Vec<i64>| Side {
            nicks: ids.iter().map(|id| r.names.iter().find(|n| n.0 == *id).map(|n| n.1.clone()).unwrap_or_default()).collect(),
            points: ids.iter().filter_map(|id| r.points.iter().find(|p| p.0 == *id)).fold(0, |all: i64, p| all.saturating_add(p.1)),
            ours: r.host != 0 && ids.contains(&r.host),
        };
        sides.into_iter().map(side).collect()
    }

    /// `nick`: how a nick is shown. `shown`: whether a helper can be.
    pub fn json(&self, nick: impl Fn(&Side) -> String, shown: impl Fn(&str) -> bool, now: u64) -> Value {
        let Some(g) = &self.now else { return Value::Null };
        let sides: Vec<_> = self.sides().iter().map(|s| json!({"nick": nick(s), "points": s.points, "ours": s.ours})).collect();
        let helpers: Vec<_> = g.report.helpers.iter().map(|h| &h.nick).filter(|n| shown(n)).take(MAX_HELPERS).collect();
        let left = g.ends.filter(|_| g.over.is_none()).map(|t| t.saturating_sub(now));
        json!({"open": g.over.is_none(), "t": left, "sides": sides, "helpers": helpers})
    }
}

impl Going {
    /// Points only go up: a late message must not take them down.
    fn add(&mut self, r: &Report) {
        for (id, points) in &r.points {
            let known = &mut self.report.points;
            match known.iter().position(|p| p.0 == *id) {
                Some(i) => known[i].1 = known[i].1.max(*points),
                None if known.len() < MAX_PEOPLE => known.push((*id, *points)),
                None => {}
            }
        }
        for (id, nick) in r.names.iter().filter(|n| !n.1.is_empty()) {
            let known = &mut self.report.names;
            match known.iter().position(|n| n.0 == *id) {
                Some(i) => known[i].1.clone_from(nick),
                None if known.len() < MAX_PEOPLE => known.push((*id, nick.clone())),
                None => {}
            }
        }
        if !r.helpers.is_empty() {
            self.report.helpers.clone_from(&r.helpers);
        }
        if !r.teams.is_empty() {
            self.report.teams.clone_from(&r.teams);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protobuf::Writer;

    const SENT: u64 = 1_790_000_000_000;

    fn e() -> Writer {
        Writer::default()
    }

    fn head() -> Vec<u8> {
        e().integer(4, SENT).0
    }

    fn settings(left: u64) -> Vec<u8> {
        e().integer(1, 9).integer(2, SENT - 1000).integer(3, 300).integer(10, SENT + left).0
    }

    fn person(id: u64, nick: &str) -> Vec<u8> {
        e().integer(1, id).bytes(2, &e().bytes(1, &e().integer(1, id).bytes(2, nick.as_bytes()).0).0).0
    }

    fn army(id: u64, points: u64, helpers: &[(&str, u64)]) -> Vec<u8> {
        let all = helpers.iter().fold(e(), |w, (nick, n)| w.bytes(1, &e().integer(1, 5).integer(2, *n).bytes(3, nick.as_bytes()).0));
        e().integer(1, id).bytes(2, &all.integer(2, points).0).0
    }

    fn start() -> Report {
        let body = e().bytes(1, &head()).integer(2, 9).bytes(3, &settings(300_000)).integer(4, 4).bytes(10, &person(2, "Rival")).bytes(10, &person(1, "Me"));
        read_battle(&body.0, 1).unwrap()
    }

    fn points(mine: u64, theirs: u64) -> Report {
        let body = e().bytes(1, &head()).integer(2, 9).bytes(3, &army(2, theirs, &[("Zoe", 900)])).bytes(3, &army(1, mine, &[("Ana", 3), ("Beto", 40)]));
        read_points(&body.0, 1).unwrap()
    }

    fn shown(b: &Battle) -> Vec<(String, i64, bool)> {
        b.sides().into_iter().map(|s| (s.nicks.join("+"), s.points, s.ours)).collect()
    }

    fn see(b: &Battle, now: u64) -> Value {
        b.json(|s| s.nicks.join("+"), |n| n != "Zoe", now)
    }

    #[test]
    fn from_start_to_end() {
        let mut b = Battle::default();
        assert_eq!((b.next(), see(&b, 0)), (None, Value::Null));
        assert_eq!(b.hear(&start(), 1_000), Some(News::Started));
        assert_eq!(b.hear(&points(43, 900), 2_000), None);
        assert_eq!(shown(&b), [("Me".to_string(), 43, true), ("Rival".to_string(), 900, false)]);
        let v = see(&b, 3_000);
        assert_eq!((v["t"].as_u64(), v["open"].as_bool(), &v["helpers"]), (Some(298_000), Some(true), &json!(["Beto", "Ana"])));
        // A late message never takes points down.
        b.hear(&points(40, 950), 3_000);
        assert_eq!(b.sides().iter().map(|s| s.points).collect::<Vec<_>>(), [43, 950]);
        let end = e().integer(2, 9).integer(4, 5).bytes(5, &e().integer(1, 1).bytes(2, &e().integer(1, 1).integer(3, 1200).0).0);
        assert_eq!(b.hear(&read_battle(&end.0, 1).unwrap(), 4_000), Some(News::Ended));
        // Its result stays for a while, and what arrives late changes the points but does not start it again.
        assert_eq!(b.hear(&points(1200, 1000), 5_000), None);
        assert_eq!((b.sides()[1].points, see(&b, 5_000)["open"].as_bool()), (1000, Some(false)));
        assert_eq!((b.step(5_000), b.next()), (None, Some(4_000 + REST_MS)));
        assert_eq!((b.step(4_000 + REST_MS), b.next()), (None, None));
        assert_eq!((b.hear(&points(1300, 1000), 30_000), b.next()), (None, None));
    }

    #[test]
    fn arriving_in_the_middle_and_without_an_end() {
        let mut b = Battle::default();
        // The nicks are not known yet, nor how long is left.
        assert_eq!(b.hear(&points(5, 6), 0), Some(News::Started));
        assert_eq!(shown(&b), [(String::new(), 5, true), (String::new(), 6, false)]);
        assert_eq!((see(&b, 0)["t"].is_null(), b.next()), (true, Some(SILENCE_MS)));
        let with_time = e().bytes(1, &head()).integer(2, 9).bytes(18, &settings(20_000));
        b.hear(&read_points(&with_time.0, 1).unwrap(), 1_000);
        assert_eq!(b.next(), Some(21_000 + GRACE_MS));
        assert_eq!(b.step(21_000), None);
        assert_eq!(b.step(21_000 + GRACE_MS), Some(News::Ended));
    }

    #[test]
    fn an_invitation_is_not_a_battle() {
        for action in [1, 2, 3, 7, 11] {
            assert_eq!(read_battle(&e().integer(2, 9).integer(4, action).0, 1), None, "{action}");
        }
        assert_eq!(read_points(&e().bytes(3, &army(1, 5, &[])).0, 1), None);
        // Nor one that was already ending when the app connected.
        let mut b = Battle::default();
        assert_eq!((b.hear(&read_points(&e().integer(2, 9).integer(7, 2).0, 1).unwrap(), 0), b.next()), (None, None));
    }

    #[test]
    fn in_teams_the_points_are_added_up() {
        let team = |ids: &[(u64, u64)]| ids.iter().fold(e(), |w, (id, n)| w.bytes(2, &e().integer(1, *id).integer(2, *n).0)).0;
        let mut b = Battle::default();
        let packed = |ids: &[u8]| e().integer(1, 1).bytes(2, ids).0;
        let first =
            e().integer(2, 9).integer(4, 4).bytes(14, &packed(&[3, 4])).bytes(14, &packed(&[1, 2])).bytes(10, &person(1, "Me")).bytes(10, &person(2, "Pal"));
        b.hear(&read_battle(&first.0, 1).unwrap(), 0);
        b.hear(&read_points(&e().integer(2, 9).bytes(14, &team(&[(3, 10), (4, 5)])).bytes(14, &team(&[(1, 7), (2, 1)])).0, 1).unwrap(), 0);
        assert_eq!(shown(&b), [("Me+Pal".to_string(), 8, true), ("+".to_string(), 15, false)]);
    }

    #[test]
    fn strange_times_are_not_shown() {
        assert_eq!(left(&settings(5_000), SENT as i64), Some(5_000));
        assert_eq!(left(&e().integer(2, SENT).integer(3, 60).0, SENT as i64), Some(60_000));
        assert_eq!((left(&settings(5_000), 0), left(&settings(MAX_MS as u64 + 1), SENT as i64), left(&[], 5)), (None, None, None));
        assert_eq!(varints(&[0x96, 0x01, 0x05]), [150, 5]);
    }

    #[test]
    fn impossible_points_do_not_wrap_around() {
        let huge = i64::MAX as u64;
        let team = [1, 2].iter().fold(e(), |w, id| w.bytes(2, &e().integer(1, *id).integer(2, huge).0));
        let mut b = Battle::default();
        b.hear(&read_points(&e().integer(2, 9).bytes(14, &team.0).0, 1).unwrap(), 0);
        assert_eq!(b.sides()[0].points, i64::MAX);
    }

    #[test]
    fn whatever_arrives_it_goes_on() {
        let team = e().integer(1, 1).bytes(2, &e().integer(1, 1).integer(2, 5).0).bytes(2, &e().integer(1, 2).integer(2, 6).0).0;
        let body = e()
            .bytes(1, &head())
            .integer(2, 9)
            .bytes(3, &army(2, 7, &[("Zoe", 900)]))
            .bytes(3, &army(1, 8, &[("Ana", 3)]))
            .bytes(14, &team)
            .bytes(18, &settings(5000));
        let start = e()
            .bytes(1, &head())
            .integer(2, 9)
            .bytes(3, &settings(300_000))
            .integer(4, 4)
            .bytes(10, &person(2, "Rival"))
            .bytes(14, &e().integer(2, 1).integer(2, 2).0);
        for (whole, read) in [(body.0, read_points as fn(&[u8], i64) -> _), (start.0, read_battle)] {
            let (mut b, mut now) = (Battle::default(), 0);
            crate::damage::damage(&whole, |data| {
                now += 500;
                if let Some(r) = read(data, 1) {
                    b.hear(&r, now);
                }
                b.step(now);
                assert!(b.sides().iter().all(|s| s.points >= 0));
                see(&b, now);
            });
        }
    }
}
