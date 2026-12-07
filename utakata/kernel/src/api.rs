//! The JSON command boundary. Everything a host (browser Observatory, tests,
//! later the game engine) can do to a world goes through [`Session::handle`]:
//! one JSON request in, one JSON response out. Responses are always an object
//! with `"ok": true|false`; failures carry `"error"`.
//!
//! Commands (all take `{"cmd": "<name>", ...}`):
//! `ping`, `new`, `step`, `summary`, `map`, `settlement`, `people`, `person`,
//! `chronicle`, `search`, `state_hash`, `save`, `load`, `metrics`,
//! `calendar`, `travel`, `wait`, `scene`, `graveyard`, `lore`, `knows`.
//! Shapes are additive-only: fields may be added later, never changed.
//!
//! M1b additions (all additive): `lore {settlement?, limit?, stage?}` — what
//! a place tells, each entry as told there, with the carrier who brought it
//! and (for debugging / the Observatory) the truth when the telling differs;
//! `knows {person, event}` — the pure knowledge query; `person` gains `ties`,
//! `late_spouse`, `byname`; `scene.heard[]` and `wait.news[]` items gain
//! `via {person, from}` and `stage`; `scene.people[]` gains `kind`, `with`,
//! `event`; `metrics` gains `m1b`.
//!
//! The mage (additive): `persona {name?, trade?}`, `magic {omniscient?}`,
//! `grimoire`, `compose {working, target?, source?, props?, venue?, slot?,
//! send_away?, proxy?}` (the mage's own expectation), `cast {same}` (always
//! cast; returns what was seen), `study {topic, days}`, `analyse {working?}`,
//! `notebook {limit?, omniscient?}`, `save_working {name, working}`,
//! `talk {person}`, `say {choice}`. `scene` gains `slot`, `weather`,
//! `trouble`, `about_you`, `remembrance`, `approach`, `land`, `self`.

use crate::economy;
use crate::events::{Event, EventKind};
use crate::ids::*;
use crate::lore;
use crate::mage;
use crate::magic::{self, Args, How};
use crate::talk;
use crate::metrics;
use crate::model::*;
use crate::narrate::{self as n, RefStyle};
use crate::scene;
use crate::time::*;
use crate::world::{World, PREROLL_YEARS};
use crate::worldgen;
use serde_json::{json, Map, Value};
use std::io::Write;

/// Kernel API version. Bump when a command or response shape changes incompatibly.
pub const API_VERSION: u32 = 1;

/// Longest single `step` / `wait` (a hundred years).
pub const MAX_STEP_DAYS: i64 = 36_000;
const STEP_EVENT_CAP: usize = 200;
const NEWS_CAP: usize = 200;

/// One host session: holds at most one world, and the journal of what was
/// done to it since `new` (the request that made it, then every command that
/// can change it, with the day before and after). The journal is what an
/// unravelling replays: the world is deterministic from its seed and the
/// traveller's actions.
#[derive(Default)]
pub struct Session {
    world: Option<World>,
    journal: Option<Journal>,
}

#[derive(Clone, Debug)]
struct Journal {
    /// The `new` request, and the day the world it made stood at.
    new: Value,
    start: Day,
    entries: Vec<Entry>,
}

#[derive(Clone, Debug)]
struct Entry {
    req: Value,
    before: Day,
    after: Day,
}

/// Commands that can change the world (the rest only read it).
const CHANGES: [&str; 17] = ["step", "travel", "wait", "pass", "cast", "study", "analyse", "save_working", "persona", "talk", "say", "pray", "accept", "dwell", "court", "trace", "unravel"];

/// Run one world command.
fn run(w: &mut World, cmd: &str, req: &Value) -> Result<Value, String> {
    match cmd {
        "step" => cmd_step(w, req),
        "summary" => Ok(summary(w)),
        "map" => Ok(cmd_map(w)),
        "settlement" => cmd_settlement(w, req),
        "people" => cmd_people(w, req),
        "person" => cmd_person(w, req),
        "chronicle" => cmd_chronicle(w, req),
        "search" => cmd_search(w, req),
        "state_hash" => Ok(json!({ "hash": state_hash(w) })),
        "save" => serde_json::to_string(w).map(|data| json!({ "data": data })).map_err(|e| format!("save failed: {e}")),
        "metrics" => Ok(cmd_metrics(w, req)),
        "calendar" => cmd_calendar(w, req),
        "travel" => cmd_travel(w, req),
        "wait" => cmd_wait(w, req),
        "scene" => cmd_scene(w, req),
        "lore" => cmd_lore(w, req),
        "knows" => cmd_knows(w, req),
        "persona" => cmd_persona(w, req),
        "grimoire" => cmd_grimoire(w),
        "magic" => cmd_magic(w, req),
        "compose" => cmd_compose(w, req),
        "cast" => cmd_cast(w, req),
        "study" => cmd_study(w, req),
        "analyse" => cmd_analyse(w, req),
        "notebook" => cmd_notebook(w, req),
        "save_working" => cmd_save_working(w, req),
        "talk" => cmd_talk(w, req),
        "say" => cmd_say(w, req),
        "pray" => cmd_pray(w, req),
        "accept" => cmd_accept(w, req),
        "dwell" => cmd_dwell(w, req),
        "mages" => cmd_mages(w, req),
        "court" => cmd_court(w, req),
        "trace" => cmd_trace(w),
        "route" => cmd_route(w, req),
        "pass" => cmd_pass(w, req),
        _ => cmd_graveyard(w, req),
    }
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// A session over a world already made (native tools and tests).
    pub fn from_world(w: World) -> Session {
        Session { world: Some(w), journal: None }
    }

    /// The world, for native tools and tests.
    pub fn world(&self) -> Option<&World> {
        self.world.as_ref()
    }

    /// Handle one request. Never panics on malformed input.
    pub fn handle(&mut self, request: &str) -> String {
        let response = match serde_json::from_str::<Value>(request) {
            Ok(req) => self.dispatch(&req),
            Err(e) => fail(format!("invalid JSON request: {e}")),
        };
        response.to_string()
    }

    fn dispatch(&mut self, req: &Value) -> Value {
        let cmd = match req.get("cmd").and_then(Value::as_str) {
            Some(c) => c,
            None => return fail("request needs a string field \"cmd\"".to_string()),
        };
        let result = match cmd {
            "ping" => return json!({ "ok": true, "kernel": "utakata", "api": API_VERSION }),
            "new" => self.cmd_new(req),
            "load" => self.cmd_load(req),
            "unravel" => self.cmd_unravel(req),
            "step" | "summary" | "map" | "settlement" | "people" | "person" | "chronicle" | "search" | "state_hash" | "save" | "metrics" | "calendar" | "travel" | "wait" | "scene" | "graveyard" | "lore" | "knows" | "persona" | "grimoire" | "magic" | "compose" | "cast" | "study" | "analyse" | "notebook" | "save_working" | "talk" | "say" | "pray" | "accept" | "dwell" | "mages" | "court" | "trace" | "route" | "pass" => match self.world.as_mut() {
                None => Err("no world yet: send {\"cmd\":\"new\",\"seed\":1} first".to_string()),
                Some(w) => {
                    let before = w.day;
                    let r = run(w, cmd, req);
                    if CHANGES.contains(&cmd) {
                        let after = w.day;
                        if let Some(j) = self.journal.as_mut() {
                            j.entries.push(Entry { req: req.clone(), before, after });
                        }
                    }
                    r
                }
            },
            other => Err(format!("unknown cmd: {other}")),
        };
        match result {
            Ok(Value::Object(mut m)) => {
                m.insert("ok".to_string(), Value::Bool(true));
                Value::Object(m)
            }
            Ok(other) => json!({ "ok": true, "result": other }),
            Err(e) => fail(e),
        }
    }

    fn cmd_new(&mut self, req: &Value) -> Result<Value, String> {
        let seed = match req.get("seed") {
            None | Some(Value::Null) => 1,
            Some(Value::Number(x)) => x.as_u64().ok_or("seed must be a non-negative integer")?,
            Some(Value::String(s)) => s.trim().parse::<u64>().map_err(|_| "seed must be a decimal u64".to_string())?,
            Some(_) => return Err("seed must be a number or a decimal string".to_string()),
        };
        let preroll = match opt_int(req, "preroll_years")? {
            Some(y) if (20..=400).contains(&y) => y as i32,
            Some(_) => return Err("preroll_years must be 20..=400".to_string()),
            None => PREROLL_YEARS,
        };
        let w = worldgen::generate_with(seed, preroll);
        let out = summary(&w);
        let start = w.day;
        self.world = Some(w);
        self.journal = Some(Journal { new: json!({ "cmd": "new", "seed": seed.to_string(), "preroll_years": preroll }), start, entries: Vec::new() });
        Ok(out)
    }

    fn cmd_load(&mut self, req: &Value) -> Result<Value, String> {
        let data = req.get("data").and_then(Value::as_str).ok_or("load needs a string field \"data\" (from save)")?;
        let mut w: World = serde_json::from_str(data).map_err(|e| format!("load failed: {e}"))?;
        w.after_load();
        let out = summary(&w);
        self.world = Some(w);
        // a loaded world has no journal: it cannot be unravelled (replay its actions instead)
        self.journal = None;
        Ok(out)
    }
}

impl Session {
    /// The traveller uses an old power's leave to unravel time: the world goes
    /// back to the morning of `day` (at most `powers::UNRAVEL_DAYS` back, and
    /// not before the start of the present course), rebuilt by replaying the
    /// journal from the seed. The traveller keeps what they knew and remember
    /// (notebook, workings, insights, theory, people met, conversations) and
    /// the memory of the unlived days; no one else remembers. The power
    /// remembers. The leave is spent, and its price paid, in the new course.
    /// The client's journal for this world is its old one with this request
    /// appended (`append`): replaying that reproduces this state.
    fn cmd_unravel(&mut self, req: &Value) -> Result<Value, String> {
        let w = self.world.as_ref().ok_or("no world yet")?;
        let j = self.journal.clone().ok_or("this world was loaded from saved data; unravelling needs its journal (replay the actions from new instead)")?;
        if w.player.travelling.is_some() {
            return Err("on the road".into());
        }
        let i = w.player.dispensations.iter().position(|d| d.state == 1 && d.domain == crate::magic::DOM_TIME && d.uses > 0 && (d.until == 0 || d.until >= w.day)).ok_or("no leave to unravel time is held")?;
        let k = w.player.dispensations[i].grantor as usize;
        let to = match opt_int(req, "day")? {
            Some(d) => d as Day,
            None => w.day - need_int(req, "days_back")? as Day,
        };
        // the present course: since the world was made, or since the last unravelling landed
        let last = j.entries.iter().rposition(|e| e.req.get("cmd").and_then(Value::as_str) == Some("unravel"));
        let course_start = match last {
            Some(u) => j.entries[u].after,
            None => j.start,
        };
        let floor = (w.day - crate::powers::UNRAVEL_DAYS).max(course_start);
        if to >= w.day || to < floor {
            return Err(format!("day must be in {floor}..{} (the leave reaches {} days back, not before this course began)", w.day - 1, crate::powers::UNRAVEL_DAYS));
        }
        // rebuild: everything up to the last unravelling, then this course's actions that ended by `to`
        let mut s2 = Session::new();
        let r = s2.dispatch(&j.new);
        if r.get("ok") != Some(&Value::Bool(true)) {
            return Err("could not remake the world".into());
        }
        let keep_upto = last.map_or(0, |u| u + 1);
        for e in &j.entries[..keep_upto] {
            s2.dispatch(&e.req);
        }
        for e in &j.entries[keep_upto..] {
            if e.before < to && e.after <= to {
                s2.dispatch(&e.req);
            } else {
                break;
            }
        }
        let old = self.world.take().expect("checked");
        let mut nw = s2.world.take().expect("made");
        if nw.day < to {
            nw.step(to - nw.day);
        }
        nw.player.slot = 0;
        let from = old.day;
        // what the traveller carries back
        let same_event = |id: EventId| -> bool {
            id.is_some() && id.ix() < nw.log.len() && id.ix() < old.log.len() && {
                let (a, b) = (&nw.log.events[id.ix()], &old.log.events[id.ix()]);
                a.kind == b.kind && a.day == b.day && a.place == b.place && a.actor == b.actor
            }
        };
        let mut notebook = old.player.notebook.clone();
        for o in notebook.iter_mut() {
            if !same_event(o.event) {
                o.event = EventId::NONE;
            }
        }
        let mut grimoire = old.player.grimoire.clone();
        for g in grimoire.iter_mut() {
            if !same_event(g.event) {
                g.event = EventId::NONE;
            }
        }
        let lines: Vec<String> = old.log.events.iter().filter(|e| e.day >= to && e.people().any(|p| p == crate::mage::PLAYER) && !same_event(e.id)).map(|e| n::render_event(&old, e)).take(60).collect();
        {
            let p = &mut nw.player;
            p.notebook = notebook;
            p.grimoire = grimoire;
            p.insights = old.player.insights.clone();
            p.grasp = old.player.grasp.clone();
            p.theory = old.player.theory.clone();
            p.theory_local = old.player.theory_local.clone();
            p.played = old.player.played.clone();
            p.sight = old.player.sight.max(p.sight);
            for &m in &old.player.met {
                if !p.met.contains(&m) && m.ix() < nw.persons.len() {
                    p.met.push(m);
                }
            }
            p.met.sort();
            p.dispensations = old.player.dispensations.clone();
            p.unlived = old.player.unlived.clone();
            p.unlived.push(Unlived { to, from, lines: lines.clone() });
            p.conv = None;
        }
        // the powers stand outside the thread: what they remember, they keep
        for (q, op) in old.powers.iter().enumerate() {
            if let Some(np) = nw.powers.get_mut(q) {
                np.unravelled = op.unravelled.clone();
                np.favour = op.favour;
            }
        }
        if let Some(np) = nw.powers.get_mut(k) {
            np.unravelled.push((from, to));
        }
        let mut ev = nw.ev(EventKind::Unravelled, nw.player.loc).actor(crate::mage::PLAYER).a(from as i32).b(k as i32).sig(1).reason(crate::events::Reason::Magic);
        ev.witnesses = Vec::new();
        let id = nw.commit(ev);
        crate::magic::spend_dispensation(&mut nw, i, id);
        let here = nw.player.loc;
        let out = json!({
            "from_day": from,
            "to_day": nw.day,
            "date": n::date_text(nw.day),
            "event": id.0,
            "text": n::render_event(&nw, &nw.log.events[id.ix()]),
            "memories": lines,
            "append": req.clone(),
            "journal": std::iter::once(j.new.clone()).chain(j.entries.iter().map(|e| e.req.clone())).chain(std::iter::once(req.clone())).collect::<Vec<Value>>(),
            "scene": scene_json(&nw, here),
        });
        let mut j2 = j;
        j2.entries.push(Entry { req: req.clone(), before: from, after: nw.day });
        self.world = Some(nw);
        self.journal = Some(j2);
        Ok(out)
    }
}

/// Build a failure response.
pub fn fail(message: String) -> Value {
    json!({ "ok": false, "error": message })
}

// ----- the state hash -------------------------------------------------------------------------------

struct Fnv(u64);

impl Write for Fnv {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut h = self.0;
        for &b in buf {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = h;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 64-bit FNV-1a over the canonical serde_json bytes of the whole world
/// (every person, household, settlement, the full log and the queue), as 16
/// hex digits. Streamed: no copy of the state is built.
pub fn state_hash(w: &World) -> String {
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    serde_json::to_writer(&mut h, w).expect("hashing cannot fail");
    format!("{:016x}", h.0)
}

// ----- argument helpers -------------------------------------------------------------------------------

fn opt_int(req: &Value, key: &str) -> Result<Option<i64>, String> {
    match req.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(x)) => x.as_i64().map(Some).ok_or(format!("{key} must be an integer")),
        Some(Value::String(s)) => s.trim().parse::<i64>().map(Some).map_err(|_| format!("{key} must be an integer")),
        Some(_) => Err(format!("{key} must be an integer")),
    }
}

fn need_int(req: &Value, key: &str) -> Result<i64, String> {
    opt_int(req, key)?.ok_or(format!("missing field \"{key}\""))
}

fn settle_arg(w: &World, v: i64) -> Result<SettleId, String> {
    if v < 0 || v as usize >= w.settlements.len() {
        Err(format!("no settlement {v} (there are {})", w.settlements.len()))
    } else {
        Ok(SettleId(v as u16))
    }
}

/// Settlement named by `key`, or where the player stands.
fn settle_or_here(w: &World, req: &Value, key: &str) -> Result<SettleId, String> {
    match opt_int(req, key)? {
        Some(v) => settle_arg(w, v),
        None => Ok(w.player.loc),
    }
}

fn person_arg(w: &World, v: i64) -> Result<PersonId, String> {
    if v < 0 || v as usize >= w.persons.len() {
        Err(format!("no person {v}"))
    } else {
        Ok(PersonId(v as u32))
    }
}

// ----- stable keys ----------------------------------------------------------------------------------

pub fn occ_key(o: Occupation) -> &'static str {
    use Occupation::*;
    match o {
        Child => "child",
        Farmer => "farmer",
        Herder => "herder",
        Hunter => "hunter",
        Fisher => "fisher",
        Woodcutter => "woodcutter",
        Miller => "miller",
        Smith => "smith",
        Carpenter => "carpenter",
        Weaver => "weaver",
        Brewer => "brewer",
        Merchant => "merchant",
        Healer => "healer",
        ShrineKeeper => "shrine_keeper",
        Guard => "guard",
        Clerk => "clerk",
        Laborer => "laborer",
        Apprentice => "apprentice",
        Elder => "elder",
    }
}

fn settle_kind_key(k: SettleKind) -> &'static str {
    match k {
        SettleKind::Hamlet => "hamlet",
        SettleKind::Village => "village",
        SettleKind::Town => "town",
    }
}

fn terrain_key(t: Terrain) -> &'static str {
    match t {
        Terrain::Plain => "plain",
        Terrain::Hill => "hill",
        Terrain::Forest => "forest",
        Terrain::Coast => "coast",
        Terrain::River => "river",
        Terrain::Mountain => "mountain",
    }
}

fn terrain_name(t: Terrain) -> &'static str {
    match t {
        Terrain::Plain => "平野",
        Terrain::Hill => "丘陵",
        Terrain::Forest => "森",
        Terrain::Coast => "海辺",
        Terrain::River => "川辺",
        Terrain::Mountain => "山あい",
    }
}

fn cause_key(c: DeathCause) -> &'static str {
    match c {
        DeathCause::OldAge => "old_age",
        DeathCause::Illness => "illness",
        DeathCause::Childbirth => "childbirth",
        DeathCause::Hunger => "hunger",
        DeathCause::Cold => "cold",
        DeathCause::Drowning => "drowning",
        DeathCause::Fall => "fall",
        DeathCause::Mishap => "mishap",
        DeathCause::Plague => "plague",
        DeathCause::Withered => "withered",
        DeathCause::Calamity => "calamity",
    }
}

fn cause_name(c: DeathCause) -> &'static str {
    match c {
        DeathCause::OldAge => "老衰",
        DeathCause::Illness => "病",
        DeathCause::Childbirth => "お産",
        DeathCause::Hunger => "飢え",
        DeathCause::Cold => "寒さ",
        DeathCause::Drowning => "水の事故",
        DeathCause::Fall => "転落",
        DeathCause::Mishap => "不慮の事故",
        DeathCause::Plague => "流行り病",
        DeathCause::Withered => "急な衰え",
        DeathCause::Calamity => "地崩れ",
    }
}

fn health_key(p: &Person) -> &'static str {
    if p.died.is_some() {
        return "dead";
    }
    if p.left.is_some() {
        return "gone";
    }
    match p.health {
        Health::Well => "well",
        Health::Frail => "frail",
        Health::Ill { .. } => "ill",
        Health::Failing { .. } => "failing",
        Health::Bedridden { .. } => "bedridden",
    }
}

const WEALTH_KEYS: [&str; 4] = ["poor", "modest", "comfortable", "rich"];
const WEALTH_NAMES: [&str; 4] = ["貧しい", "つましい", "ゆとりがある", "裕福"];

// ----- shared row builders ---------------------------------------------------------------------------

fn sid(s: SettleId) -> Value {
    if s.is_some() {
        json!(s.0)
    } else {
        Value::Null
    }
}

/// `{id, name, alive}` or null.
fn pref(w: &World, p: PersonId) -> Value {
    if p.is_none() {
        return Value::Null;
    }
    if p.ix() >= w.persons.len() {
        // the traveller, the shrine's god, heaven, a nameless traveller: figures, not records
        return json!({ "id": p.0, "name": n::person_ref(w, p, RefStyle::Trade, w.day), "alive": true, "figure": true });
    }
    let x = w.p(p);
    json!({ "id": p.0, "name": n::full_name(w, p), "alive": x.died.is_none() })
}

fn prefs(w: &World, ps: &[PersonId]) -> Value {
    Value::Array(ps.iter().filter(|p| p.is_some()).map(|&p| pref(w, p)).collect())
}

/// One chronicle row.
fn event_row(w: &World, ev: &Event) -> Value {
    json!({
        "id": ev.id.0,
        "day": ev.day,
        "date": n::date_text(ev.day),
        "sig": ev.sig,
        "kind": scene::kind_key(ev.kind),
        "place": sid(ev.place),
        "place_name": if ev.place.is_some() { Value::String(n::sname(w, ev.place)) } else { Value::Null },
        "text": n::render_event_with(w, ev, true),
        "actors": ev.people().map(|p| p.0).collect::<Vec<u32>>(),
        "omniscient_aside": n::deed_aside(w, ev),
    })
}

fn player_json(w: &World) -> Value {
    let loc = w.player.loc;
    let kin: Vec<Value> = w.player.kin.iter().filter(|k| k.1.ix() < w.persons.len()).map(|&(r, p)| json!({ "role": crate::folk::KIN_ROLES.get(r as usize).copied().unwrap_or(""), "id": p.0, "name": n::full_name(w, p), "alive": w.p(p).died.is_none(), "home": w.p(p).home.0 })).collect();
    json!({
        "settlement": loc.0,
        "name": n::sname(w, loc),
        "arrived": w.player.arrived,
        "days_here": w.day - w.player.arrived,
        "folk": "エルフ",
        "years": (w.day - w.player.born) / DAYS_PER_YEAR,
        "born_in": if w.player.born_in.is_some() { json!({ "id": w.player.born_in.0, "name": n::sname(w, w.player.born_in) }) } else { Value::Null },
        "kin": kin,
        "dwelling": crate::dwell::ROLES.get(w.player.dwelling as usize).map_or("none", |r| r.0),
        "courts": w.player.pursuits.iter().enumerate().map(|(i, p)| json!({ "realm": p.realm.0, "realm_name": w.realms[p.realm.ix()].name, "stage": crate::gift::PURSUIT[(p.stage as usize).min(crate::gift::PURSUIT.len() - 1)], "status": crate::court::STATUS[(p.status as usize).min(crate::court::STATUS.len() - 1)], "awaiting": crate::court::AWAIT[(p.awaiting as usize).min(4)], "attempt": attempt_json(w, i) })).collect::<Vec<_>>(),
        "unravel": w.player.dispensations.iter().position(|d| d.state == 1 && d.domain == crate::magic::DOM_TIME && d.uses > 0 && (d.until == 0 || d.until >= w.day)).map(|i| {
            let last = w.log.events.iter().rev().take(200_000).find(|e| e.kind == EventKind::Unravelled).map_or(0, |e| e.day);
            json!({ "index": i, "earliest": (w.day - crate::powers::UNRAVEL_DAYS).max(last), "latest": w.day - 1, "power": w.powers.get(w.player.dispensations[i].grantor as usize).map(|p| p.name.clone()) })
        }),
        "unlived": w.player.unlived.iter().map(|u| json!({ "to": u.to, "from": u.from, "lines": u.lines })).collect::<Vec<_>>(),
    })
}

pub fn summary(w: &World) -> Value {
    let d = Date::from_day(w.day);
    let (mut b, mut dd, mut m) = (0, 0, 0);
    for s in &w.settlements {
        b += s.year_births;
        dd += s.year_deaths;
        m += s.year_marriages;
    }
    json!({
        "seed": w.seed.to_string(),
        "day": w.day,
        "date": n::date_text(w.day),
        "year": World::era_year(w.day),
        "month": d.month,
        "month_name": n::month_name(w.day),
        "day_of_month": d.day,
        "season": n::season_name(season_of(w.day)),
        "sky_state": crate::presence::sky(w, w.player.loc),
        "slot_key": crate::mage::slot_key(w.player.slot),
        "era": n::ERA_NAME,
        "play_start": w.play_start,
        "play_days": w.day - w.play_start,
        "play_years": (w.day - w.play_start) / DAYS_PER_YEAR,
        "population": w.population(),
        "settlements": w.settlements.len(),
        "households": w.settlements.iter().map(|s| s.households.len()).sum::<usize>(),
        "persons_ever": w.persons.len(),
        "events": w.log.len(),
        "births_ytd": b,
        "deaths_ytd": dd,
        "marriages_ytd": m,
        "player": player_json(w),
    })
}

// ----- commands -----------------------------------------------------------------------------------------

fn days_arg(req: &Value) -> Result<i32, String> {
    let days = opt_int(req, "days")?.unwrap_or(1);
    if !(0..=MAX_STEP_DAYS).contains(&days) {
        return Err(format!("days must be 0..={MAX_STEP_DAYS}"));
    }
    Ok(days as i32)
}

fn cmd_step(w: &mut World, req: &Value) -> Result<Value, String> {
    let days = days_arg(req)?;
    let first = w.log.len();
    w.step(days);
    let notable: Vec<&Event> = w.log.events[first..].iter().filter(|e| e.sig >= 2).collect();
    let omitted = notable.len().saturating_sub(STEP_EVENT_CAP);
    let rows: Vec<Value> = notable[omitted..].iter().map(|e| event_row(w, e)).collect();
    Ok(json!({ "day": w.day, "date": n::date_text(w.day), "events": rows, "omitted": omitted }))
}

fn cmd_map(w: &World) -> Value {
    let settlements: Vec<Value> = w
        .settlements
        .iter()
        .map(|s| {
            json!({
                "id": s.id.0,
                "name": n::settle_name(s),
                "bare_name": s.name,
                "kind": settle_kind_key(s.kind),
                "x": s.x,
                "y": s.y,
                "realm": s.realm.0,
                "culture": s.culture,
                "terrain": terrain_key(s.terrain),
                "pop": s.residents.len(),
                "households": s.households.len(),
                "prosperity": s.prosperity,
                "shortage": s.shortage_since.is_some(),
                "here": s.id == w.player.loc,
            })
        })
        .collect();
    let routes: Vec<Value> = w.routes.iter().map(|r| json!({ "a": r.a.0, "b": r.b.0, "days": r.days })).collect();
    let realms: Vec<Value> = w.realms.iter().map(|r| json!({ "id": r.id.0, "name": r.name, "capital": r.capital.0 })).collect();
    json!({ "settlements": settlements, "routes": routes, "realms": realms, "player": player_json(w), "width": 1000, "height": 1000 })
}

fn food_status(w: &World, s: SettleId) -> Value {
    let st = w.s(s);
    let weeks = economy::weeks_of_food(w, s);
    let to_harvest = economy::weeks_to_harvest(w, s);
    let (key, text) = if st.shortage_since.is_some() {
        ("shortage", "蔵は底を見せ、どの家も粥を薄くしている。")
    } else if weeks < to_harvest {
        ("low", "蓄えは次の刈り入れまでもつかどうかというところだ。")
    } else if weeks >= to_harvest + 30 {
        ("ample", "蔵には十分な蓄えがある。")
    } else {
        ("enough", "蓄えは次の刈り入れまで足りている。")
    };
    json!({ "weeks": weeks, "weeks_to_harvest": to_harvest, "status": key, "text": text, "shortage_since": st.shortage_since })
}

fn weather_json(w: &World, s: SettleId) -> Value {
    let st = w.s(s);
    // only weather that has shown itself is anyone's knowledge
    let shown = w.log.get(st.weather_event).filter(|e| year_of(e.day) == year_of(w.day));
    let known = shown.map(|e| scene::kind_key(e.kind));
    let hard_winter = st.hard_winter_until >= w.day && w.log.get(st.winter_event).is_some();
    json!({
        "known": known,
        "since": shown.map(|e| e.day),
        "hard_winter": hard_winter,
        "text": scene::sky_line(w, s),
    })
}

fn cmd_settlement(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_arg(w, need_int(req, "id")?)?;
    let st = w.s(s);
    let now = w.day;
    let (mut children, mut youths, mut adults, mut elders, mut male, mut female) = (0, 0, 0, 0, 0, 0);
    for &r in &st.residents {
        let p = w.p(r);
        match p.age_on(now) {
            0..=11 => children += 1,
            12..=15 => youths += 1,
            16..=59 => adults += 1,
            _ => elders += 1,
        }
        if p.sex == Sex::Male {
            male += 1;
        } else {
            female += 1;
        }
    }
    let (have, learning) = economy::trade_counts(w, s);
    let mut trades: Vec<Value> = Vec::new();
    for occ in Occupation::ALL {
        let i = occ.code() as usize;
        if occ.is_working() && (have[i] > 0 || learning[i] > 0) {
            trades.push(json!({ "occupation": occ_key(occ), "name": n::occ_name(occ, Sex::Male), "count": have[i], "apprentices": learning[i] }));
        }
    }
    let pop = st.residents.len() as i32;
    let missing: Vec<Value> = economy::essential(st, pop).into_iter().filter(|o| have[o.code() as usize] == 0).map(|o| json!({ "occupation": occ_key(o), "name": n::occ_name(o, Sex::Male) })).collect();
    let mut classes = [0; 4];
    for &h in &st.households {
        classes[economy::wealth_class(w, h) as usize] += 1;
    }
    let recent: Vec<Value> = {
        let mut ids: Vec<EventId> = w.log.at(s).iter().rev().copied().filter(|&e| w.log.events[e.ix()].sig >= 2).take(12).collect();
        ids.reverse();
        ids.iter().map(|&e| event_row(w, &w.log.events[e.ix()])).collect()
    };
    let years = opt_int(req, "history_years")?.unwrap_or(60).clamp(0, 1000) as usize;
    let skip = st.history.len().saturating_sub(years);
    let history: Vec<Value> = st.history[skip..]
        .iter()
        .map(|r| json!({ "year": r.year + crate::world::ERA_OFFSET, "pop": r.pop, "births": r.births, "deaths": r.deaths, "marriages": r.marriages, "harvest": r.harvest, "prosperity": r.prosperity }))
        .collect();
    // notable residents: the eldest, the best hand of each craft, the head of the wealthiest house
    let mut notable: Vec<Value> = Vec::new();
    let mut seen: Vec<PersonId> = Vec::new();
    let mut add = |p: PersonId, role: String, notable: &mut Vec<Value>| {
        if p.is_some() && !seen.contains(&p) {
            seen.push(p);
            notable.push(json!({ "id": p.0, "name": n::full_name(w, p), "age": w.age(p), "role": role }));
        }
    };
    if let Some(&eldest) = st.residents.iter().min_by_key(|&&r| (w.p(r).born, r)) {
        add(eldest, format!("{}の最年長", n::kind_word(st)), &mut notable);
    }
    for occ in Occupation::ALL {
        if !occ.is_craft() {
            continue;
        }
        let best = st.residents.iter().copied().filter(|&r| w.p(r).occupation == occ).max_by_key(|&r| (w.p(r).skill, std::cmp::Reverse(r)));
        if let Some(b) = best {
            let n_of = have[occ.code() as usize];
            let role = if n_of > 1 { format!("腕利きの{}", n::occ_name(occ, w.p(b).sex)) } else { format!("{}でただひとりの{}", n::kind_word(st), n::occ_name(occ, w.p(b).sex)) };
            add(b, role, &mut notable);
        }
    }
    if let Some(&rich) = st.households.iter().max_by_key(|&&h| (w.h(h).wealth / w.h(h).members.len().max(1) as i32, std::cmp::Reverse(h))) {
        add(w.h(rich).head, "いちばん裕福な家の主".to_string(), &mut notable);
    }
    let neighbours: Vec<Value> = w.neighbours(s).into_iter().map(|(o, d)| json!({ "id": o.0, "name": n::sname(w, o), "days": d })).collect();
    let realm = &w.realms[st.realm.0 as usize % w.realms.len().max(1)];
    let magic_here = json!({
        "practitioners": crate::gift::practitioners(w, s).iter().map(|&p| mage_row(w, p, false)).collect::<Vec<_>>(),
        "shrine": crate::powers::power_at(w, s).map(|k| json!({ "name": w.powers[k as usize].name, "domain": crate::powers::DOMAINS[w.powers[k as usize].domain as usize].1 })),
        "folk": crate::folk::FOLKS[crate::folk::folk_of_culture(st.culture) as usize],
    });
    Ok(json!({
        "magic": magic_here,
        "id": s.0,
        "name": n::settle_name(st),
        "long_name": n::sname_long(w, s),
        "bare_name": st.name,
        "kind": settle_kind_key(st.kind),
        "terrain": terrain_key(st.terrain),
        "terrain_name": terrain_name(st.terrain),
        "realm": { "id": realm.id.0, "name": realm.name },
        "culture": st.culture,
        "founded_year": World::era_year(st.founded),
        "population": pop,
        "households": st.households.len(),
        "age_bands": { "children": children, "youths": youths, "adults": adults, "elders": elders },
        "sexes": { "male": male, "female": female },
        "trades": trades,
        "missing_trades": missing,
        "food": food_status(w, s),
        "weather": weather_json(w, s),
        "prosperity": st.prosperity,
        "plots": st.plots_total,
        "capacity": st.capacity,
        "wealth_classes": { "poor": classes[0], "modest": classes[1], "comfortable": classes[2], "rich": classes[3] },
        "year_to_date": { "births": st.year_births, "deaths": st.year_deaths, "marriages": st.year_marriages },
        "graves": st.graves.len(),
        "recent": recent,
        "history": history,
        "notable": notable,
        "neighbours": neighbours,
        "here": s == w.player.loc,
    }))
}

fn person_row(w: &World, r: PersonId) -> Value {
    let p = w.p(r);
    let alive = p.died.is_none();
    let hh_head = p.household.is_some() && w.h(p.household).head == r && p.present();
    json!({
        "id": r.0,
        "name": n::full_name(w, r),
        "given": p.given,
        "age": w.age(r),
        "sex": if p.sex == Sex::Male { "m" } else { "f" },
        "occupation": occ_key(p.occupation),
        "occupation_name": occupation_name(p),
        "household": if p.household.is_some() { json!(p.household.0) } else { Value::Null },
        "head": hh_head,
        "alive": alive,
    })
}

/// 鍛冶屋 / 鍛冶屋見習い / 隠居 / 子ども
fn occupation_name(p: &Person) -> String {
    match p.occupation {
        Occupation::Apprentice => format!("{}見習い", n::occ_name(p.trade, p.sex)),
        o => n::occ_name(o, p.sex).to_string(),
    }
}

fn cmd_people(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_or_here(w, req, "settlement")?;
    let offset = opt_int(req, "offset")?.unwrap_or(0).max(0) as usize;
    let limit = opt_int(req, "limit")?.unwrap_or(100).clamp(1, 2000) as usize;
    let sort = req.get("sort").and_then(Value::as_str).unwrap_or("id");
    let mut ids: Vec<PersonId> = w.s(s).residents.clone();
    match sort {
        "id" => {}
        "age" => ids.sort_by_key(|&r| (w.p(r).born, r)),
        "name" => ids.sort_by(|&a, &b| (n::full_name(w, a), a).cmp(&(n::full_name(w, b), b))),
        "occupation" => ids.sort_by_key(|&r| (w.p(r).occupation.code(), r)),
        "household" => ids.sort_by_key(|&r| (w.p(r).household, w.h(w.p(r).household).head != r, w.p(r).born, r)),
        other => return Err(format!("unknown sort \"{other}\" (id, age, name, occupation, household)")),
    }
    let rows: Vec<Value> = ids.iter().skip(offset).take(limit).map(|&r| person_row(w, r)).collect();
    Ok(json!({ "settlement": s.0, "name": n::sname(w, s), "total": ids.len(), "offset": offset, "rows": rows }))
}

fn cmd_person(w: &World, req: &Value) -> Result<Value, String> {
    let id = person_arg(w, need_int(req, "id")?)?;
    let p = w.p(id);
    let now = w.day;
    let died = p.died.map(|d| {
        let c = p.death_cause.unwrap_or(DeathCause::Illness);
        json!({ "day": d, "date": n::date_text(d), "cause": cause_key(c), "cause_name": cause_name(c), "age": p.age_on(d) })
    });
    let household = if p.household.is_some() {
        let h = w.h(p.household);
        let class = economy::wealth_class(w, p.household) as usize;
        let members: Vec<Value> = h
            .members
            .iter()
            .map(|&m| {
                let relation = if m == id { Some("本人".to_string()) } else { n::kin_label(w, id, m) };
                json!({ "id": m.0, "name": n::full_name(w, m), "alive": w.p(m).died.is_none(), "age": w.age(m), "relation": relation })
            })
            .collect();
        json!({
            "id": h.id.0,
            "live": h.dissolved.is_none(),
            "head": pref(w, h.head),
            "members": members,
            "wealth": h.wealth,
            "wealth_class": WEALTH_KEYS[class],
            "wealth_class_name": WEALTH_NAMES[class],
            "plots": h.plots,
        })
    } else {
        Value::Null
    };
    let t = p.traits;
    let pregnancy = match p.pregnancy {
        Some(pg) if p.present() && w.showing(&pg) => json!({ "due_month": n::month_name(pg.due) }),
        _ => Value::Null,
    };
    let betrothed = if p.present() && p.betrothed.is_some() { json!({ "to": pref(w, p.betrothed), "wedding_day": p.wedding_day, "wedding_date": n::date_text(p.wedding_day) }) } else { Value::Null };
    let health_since = match p.health {
        Health::Ill { since, .. } | Health::Bedridden { since, .. } | Health::Failing { since, .. } if p.present() => Some(since),
        _ => None,
    };
    let mut out = Map::new();
    let mut put = |k: &str, v: Value| {
        out.insert(k.to_string(), v);
    };
    put("id", json!(id.0));
    put("name", json!(n::full_name(w, id)));
    put("given", json!(p.given));
    put("house", json!(w.house_name(p.house)));
    put("born_house", json!(w.house_name(p.born_house)));
    put("sex", json!(if p.sex == Sex::Male { "m" } else { "f" }));
    put("alive", json!(p.died.is_none()));
    put("left", json!(p.left.map(|d| json!({ "day": d, "date": n::date_text(d) }))));
    put("label", json!(n::person_ref(w, id, RefStyle::Trade, p.died.or(p.left).unwrap_or(now))));
    put("age", json!(p.age_on(p.died.or(p.left).unwrap_or(now))));
    put("born", json!({ "day": p.born, "date": n::date_text(p.born), "place": sid(p.born_in), "place_name": n::sname(w, p.born_in) }));
    put("died", json!(died));
    put("home", json!({ "id": p.home.0, "name": n::sname(w, p.home) }));
    put("household", household);
    put("mother", pref(w, p.mother));
    put("father", pref(w, p.father));
    put("spouse", pref(w, p.spouse));
    // the husband or wife they buried (null while the spouse lives, or if they never married / married again)
    put("late_spouse", if p.spouse.is_none() { pref(w, p.late_spouse) } else { Value::Null });
    put("byname", if p.byname.is_empty() { Value::Null } else { json!(p.byname) });
    let ties: Vec<Value> = n::ties_text(w, id, 6).into_iter().map(|t| json!({ "who": pref(w, t.who), "feeling": t.feeling, "because": t.because })).collect();
    put("ties", json!(ties));
    put("betrothed", betrothed);
    put("children", prefs(w, &p.children));
    put("siblings", prefs(w, &w.siblings(id)));
    put("occupation", json!(occ_key(p.occupation)));
    put("occupation_name", json!(occupation_name(p)));
    put("trade", json!(occ_key(p.trade)));
    put("skill", json!(p.skill));
    put("adult", json!(p.adult));
    put("culture", json!(p.culture));
    put("traits", json!({ "sociable": t.sociable, "kind": t.kind, "bold": t.bold, "diligent": t.diligent, "honest": t.honest, "traditional": t.traditional }));
    put("traits_text", json!(n::traits_text(t)));
    put("health", json!({ "state": health_key(p), "text": n::health_text(w, id), "since": health_since }));
    put("with_child", pregnancy);
    put("biography", json!(n::biography(w, id)));
    put("epitaph", if p.died.is_some() { json!(n::epitaph(w, id)) } else { Value::Null });
    put("events", json!(p.life.len()));
    Ok(Value::Object(out))
}

fn cmd_chronicle(w: &World, req: &Value) -> Result<Value, String> {
    let since = opt_int(req, "since_event")?;
    let limit = opt_int(req, "limit")?.unwrap_or(100).clamp(1, 1000) as usize;
    let settlement = match opt_int(req, "settlement")? {
        Some(v) => Some(settle_arg(w, v)?),
        None => None,
    };
    let person = match opt_int(req, "person")? {
        Some(v) => Some(person_arg(w, v)?),
        None => None,
    };
    let min_sig = opt_int(req, "min_sig")?.unwrap_or(if person.is_some() { 0 } else { 2 }).clamp(0, 9) as u8;
    let floor = since.unwrap_or(0).max(0) as u32;
    let keep = |ev: &Event| ev.id.0 >= floor && ev.sig >= min_sig && settlement.map_or(true, |s| ev.place == s || (ev.kind == EventKind::Moved && ev.a == s.0 as i32)) && person.map_or(true, |p| ev.people().any(|x| x == p));
    // the narrowest index available, ascending ids
    let all: Vec<EventId>;
    let ids: &[EventId] = if let Some(p) = person {
        &w.p(p).life
    } else if let Some(s) = settlement {
        w.log.at(s)
    } else if min_sig >= 2 {
        &w.log.notable
    } else {
        all = (floor as usize..w.log.len()).map(EventId::from_ix).collect();
        &all
    };
    let start = ids.partition_point(|e| e.0 < floor);
    let matching: Vec<&Event> = ids[start..].iter().map(|&e| &w.log.events[e.ix()]).filter(|e| keep(e)).collect();
    let total = matching.len();
    // paging forward from `since_event` returns the oldest `limit`; otherwise the newest `limit`
    let page: &[&Event] = if since.is_some() { &matching[..total.min(limit)] } else { &matching[total.saturating_sub(limit)..] };
    let rows: Vec<Value> = page.iter().map(|e| event_row(w, e)).collect();
    let next = if since.is_some() && total > limit { page.last().map(|e| e.id.0 + 1) } else { Some(w.log.len() as u32) };
    Ok(json!({ "events": rows, "total": total, "omitted": total - page.len(), "next_event": next }))
}

fn cmd_search(w: &World, req: &Value) -> Result<Value, String> {
    let text = req.get("text").and_then(Value::as_str).ok_or("search needs a string field \"text\"")?.trim();
    if text.is_empty() {
        return Err("search text is empty".to_string());
    }
    let limit = opt_int(req, "limit")?.unwrap_or(50).clamp(1, 500) as usize;
    let mut total = 0;
    let mut rows: Vec<Value> = Vec::new();
    // the living first, then the dead, newest first
    let mut hits: Vec<PersonId> = Vec::new();
    for p in &w.persons {
        if p.given.contains(text) || n::full_name(w, p.id).contains(text) {
            hits.push(p.id);
        }
    }
    hits.sort_by_key(|&h| (w.p(h).died.is_some() || w.p(h).left.is_some(), std::cmp::Reverse(w.p(h).born), h));
    for h in hits {
        total += 1;
        if rows.len() < limit {
            let p = w.p(h);
            let end = p.died.or(p.left);
            rows.push(json!({
                "id": h.0,
                "name": n::full_name(w, h),
                "alive": p.died.is_none(),
                "present": p.present(),
                "age": p.age_on(end.unwrap_or(w.day)),
                "born_year": World::era_year(p.born),
                "died_year": p.died.map(World::era_year),
                "home": p.home.0,
                "home_name": n::sname(w, p.home),
                "label": n::person_ref(w, h, RefStyle::Trade, end.unwrap_or(w.day)),
            }));
        }
    }
    Ok(json!({ "total": total, "rows": rows }))
}

fn cmd_metrics(w: &World, req: &Value) -> Value {
    // default window: since play began, or (while play is young and the
    // ratios would be noise) the last sixty years
    let default_from = if w.day - w.play_start >= 30 * DAYS_PER_YEAR { w.play_start } else { w.day - 60 * DAYS_PER_YEAR };
    let from = opt_int(req, "from_day").ok().flatten().map(|d| d as i32).unwrap_or(default_from).clamp(0, w.day);
    let m = metrics::metrics(w, from);
    let t = &w.tally;
    // decisions that ties took part in, counted since this session built or loaded the world (not saved)
    let m1b = json!({
        "courtships": { "at_odds": t.courtships[0], "good_terms": t.courtships[1], "neutral": t.courtships[2] },
        "weddings_called_off_in_dispute": t.called_off,
        "helpers": { "picked": t.help_picks, "picked_warm": t.help_warm, "candidates": t.help_cands, "candidates_warm": t.help_cands_warm },
        "why": t.why,
        "retellings": t.ops,
        "lore_entries": w.settlements.iter().map(|s| s.lore.len()).sum::<usize>(),
        "ties": w.persons.iter().filter(|p| p.present()).map(|p| p.ties.len()).sum::<usize>(),
    });
    json!({ "metrics": m, "report": metrics::report(&m), "band_failures": metrics::band_failures(&m), "m1b": m1b })
}

fn cmd_calendar(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_or_here(w, req, "settlement")?;
    let days = opt_int(req, "days")?.unwrap_or(30).clamp(1, 720) as i32;
    Ok(json!({ "day": w.day, "date": n::date_text(w.day), "settlement": s.0, "name": n::sname(w, s), "days": days, "entries": scene::calendar(w, s, days) }))
}

fn scene_json(w: &World, s: SettleId) -> Value {
    let mut v = serde_json::to_value(scene::scene(w, s)).unwrap_or(Value::Null);
    if let Value::Object(m) = &mut v {
        let slot = w.player.slot;
        let about: Vec<Value> = w.s(s).residents.iter().copied().filter(|&p| w.present(p)).map(|p| json!({ "id": p.0, "name": n::full_name(w, p), "at": crate::presence::whereabouts(w, p, s, slot) })).collect();
        let out: Vec<u32> = about.iter().filter(|a| !matches!(a["at"].as_str(), Some("home" | "bed" | "away" | "lodging"))).filter_map(|a| a["id"].as_u64().map(|x| x as u32)).collect();
        m.insert("slot_key".into(), json!(crate::mage::slot_key(slot)));
        m.insert("whereabouts".into(), json!(about));
        m.insert("out_and_about".into(), json!(out));
        m.insert("sky_state".into(), serde_json::to_value(crate::presence::sky(w, s)).unwrap_or(Value::Null));
        m.insert("fields".into(), serde_json::to_value(crate::presence::fields(w, s)).unwrap_or(Value::Null));
        m.insert("marks".into(), serde_json::to_value(crate::presence::marks(w, s)).unwrap_or(Value::Null));
        let attempts: Vec<Value> = (0..w.player.pursuits.len()).filter(|&i| w.player.pursuits[i].attempt.is_some()).map(|i| {
            let mut a = attempt_json(w, i);
            a["realm"] = json!(w.player.pursuits[i].realm.0);
            a
        }).collect();
        m.insert("attempts".into(), json!(attempts));
    }
    v
}

fn cmd_scene(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_or_here(w, req, "settlement")?;
    Ok(scene_json(w, s))
}

/// What a place tells: its lore, strongest first within each stage (legends,
/// then hearsay, then living memory).
fn cmd_lore(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_or_here(w, req, "settlement")?;
    let limit = opt_int(req, "limit")?.unwrap_or(40).clamp(1, 400) as usize;
    let only = match req.get("stage").and_then(Value::as_str) {
        None => None,
        Some("living") => Some(Stage::Living),
        Some("hearsay") => Some(Stage::Hearsay),
        Some("legend") => Some(Stage::Legend),
        Some(other) => return Err(format!("unknown stage \"{other}\" (living, hearsay, legend)")),
    };
    let now = w.day;
    let st = w.s(s);
    let mut entries: Vec<&Lore> = st.lore.iter().filter(|l| only.map_or(true, |o| l.stage == o)).collect();
    entries.sort_by_key(|l| (std::cmp::Reverse(l.stage), std::cmp::Reverse(l.strength), l.event));
    let count = |x: Stage| st.lore.iter().filter(|l| l.stage == x).count();
    let rows: Vec<Value> = entries
        .iter()
        .take(limit)
        .map(|l| {
            let ev = &w.log.events[l.event.ix()];
            let (text, truth) = n::lore_text(w, s, l, now);
            let told = lore::apply(l.var, ev);
            json!({
                "event": ev.id.0,
                "kind": scene::kind_key(ev.kind),
                "day": ev.day,
                "date": n::date_text(ev.day),
                "age": n::age_label(w, s, ev.day, now),
                "place": sid(ev.place),
                "place_name": if ev.place.is_some() { Value::String(n::sname(w, ev.place)) } else { Value::Null },
                "stage": scene::stage_key(l.stage),
                "strength": l.strength,
                "text": text,
                "local": l.from.is_none(),
                "learned_day": l.learned,
                "via": scene::via_of(w, l),
                "hops": l.hops,
                "variant": variant_key(l.var.op),
                "changed": lore::changed_fields(l.var.op, ev.kind),
                "truth": truth,
                "actors": told.people().filter(|&p| p != lore::UNKNOWN_TRAVELLER).map(|p| p.0).collect::<Vec<u32>>(),
            })
        })
        .collect();
    Ok(json!({
        "settlement": s.0,
        "name": n::sname(w, s),
        "day": now,
        "date": n::date_text(now),
        "total": entries.len(),
        "counts": { "living": count(Stage::Living), "hearsay": count(Stage::Hearsay), "legend": count(Stage::Legend) },
        "entries": rows,
    }))
}

fn variant_key(op: VarOp) -> &'static str {
    match op {
        VarOp::None => "none",
        VarOp::NumberDrift => "number_drift",
        VarOp::CauseSwap => "cause_swap",
        VarOp::WhoSwap => "who_swap",
        VarOp::PlaceLocal => "place_local",
        VarOp::Moralized => "moralized",
    }
}

/// Whether a person knows of an event (pure; see `lore::knows`).
fn cmd_knows(w: &World, req: &Value) -> Result<Value, String> {
    let p = person_arg(w, need_int(req, "person")?)?;
    let e = need_int(req, "event")?;
    if e < 0 || e as usize >= w.log.len() {
        return Err(format!("no event {e}"));
    }
    Ok(json!({ "person": p.0, "event": e, "knows": lore::knows(w, p, EventId(e as u32)) }))
}

fn cap_news(mut news: Vec<scene::News>) -> (Vec<scene::News>, usize) {
    let total = news.len();
    let mut floor = 1;
    while news.len() > NEWS_CAP && floor < 4 {
        floor += 1;
        news.retain(|x| x.sig >= floor);
    }
    if news.len() > NEWS_CAP {
        news.drain(..news.len() - NEWS_CAP);
    }
    let omitted = total - news.len();
    (news, omitted)
}

/// Lets the hours pass: to the given time of day (morning, midday, evening,
/// night), or to the next one. Past night it is the next day's morning (the
/// world steps a day); a time already passed today is reached tomorrow.
fn cmd_pass(w: &mut World, req: &Value) -> Result<Value, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".into());
    }
    let cur = w.player.slot.min(3);
    let want = match req.get("until").and_then(Value::as_str) {
        Some(k) => mage::slot_from_key(k).ok_or("until: morning, midday, evening or night")?,
        None => (cur + 1) % 4,
    };
    let from = w.day;
    let here = w.player.loc;
    if want <= cur {
        w.step(1);
    }
    w.player.slot = want;
    let (news, omitted) = cap_news(scene::news_between(w, here, from, w.day));
    Ok(json!({ "day": w.day, "date": n::date_text(w.day), "slot": mage::slot_key(want), "days_passed": w.day - from, "news": news, "omitted": omitted, "scene": scene_json(w, here) }))
}

fn cmd_wait(w: &mut World, req: &Value) -> Result<Value, String> {
    let days = days_arg(req)?;
    let from = w.day;
    let here = w.player.loc;
    w.step(days);
    let (news, omitted) = cap_news(scene::news_between(w, here, from, w.day));
    Ok(json!({ "day": w.day, "date": n::date_text(w.day), "settlement": here.0, "name": n::sname(w, here), "news": news, "omitted": omitted }))
}

/// The legs of the shortest way by road from `from` to `to` (each: the place reached, and days on the road).
fn route_legs(w: &World, from: SettleId, to: SettleId) -> Vec<(SettleId, i32)> {
    let mut legs = Vec::new();
    let mut at = from;
    while at != to && legs.len() < 64 {
        let Some((next, d)) = w.neighbours(at).into_iter().min_by_key(|&(o, d)| (d as i32 + w.travel_days[o.ix()][to.ix()] as i32, o)) else { break };
        legs.push((next, d as i32));
        at = next;
    }
    legs
}

/// The way by road to a place: the legs, and the days in all.
fn cmd_route(w: &World, req: &Value) -> Result<Value, String> {
    let to = settle_arg(w, need_int(req, "to")?)?;
    let legs = route_legs(w, w.player.loc, to);
    let total: i32 = legs.iter().map(|l| l.1).sum();
    Ok(json!({ "from": w.player.loc.0, "to": to.0, "days": total, "legs": legs.iter().map(|&(s, d)| json!({ "to": s.0, "name": n::sname(w, s), "days": d })).collect::<Vec<_>>() }))
}

fn cmd_travel(w: &mut World, req: &Value) -> Result<Value, String> {
    let to = settle_arg(w, need_int(req, "to")?)?;
    let from = w.player.loc;
    if to == from {
        return Err("already there".to_string());
    }
    // with "route": true, a far place is reached leg by leg, arriving at each place on the way
    if req.get("route").and_then(Value::as_bool).unwrap_or(false) && !w.neighbours(from).iter().any(|&(o, _)| o == to) {
        let legs = route_legs(w, from, to);
        let mut done = Vec::new();
        let mut last = Value::Null;
        for (next, _) in legs {
            let r = cmd_travel(w, &json!({ "to": next.0 }))?;
            done.push(json!({ "to": r["to"], "to_name": r["to_name"], "days": r["days"], "date": r["date"], "road": r["road"] }));
            last = r;
        }
        let mut out = last;
        out["from"] = json!(from.0);
        out["from_name"] = json!(n::sname(w, from));
        out["legs"] = json!(done);
        return Ok(out);
    }
    let days = match w.neighbours(from).into_iter().find(|&(o, _)| o == to) {
        Some((_, d)) => d as i32,
        None => {
            let reachable: Vec<String> = w.neighbours(from).into_iter().map(|(o, d)| format!("{} ({}: {}日)", o.0, n::sname(w, o), d)).collect();
            return Err(format!("no direct road from {} to {}; roads lead to: {}", n::sname(w, from), n::sname(w, to), reachable.join(", ")));
        }
    };
    let left = w.day;
    w.player.travelling = Some(Travel { from, to, arrive_day: left + days });
    w.step(days);
    w.player.travelling = None;
    w.player.loc = to;
    w.player.arrived = w.day;
    mage::arrive(w, to, from);
    let road = scene::road_notes(w, from, to, left);
    Ok(json!({
        "from": from.0,
        "from_name": n::sname(w, from),
        "to": to.0,
        "to_name": n::sname(w, to),
        "days": days,
        "day": w.day,
        "date": n::date_text(w.day),
        "road": road,
        "scene": scene_json(w, to),
    }))
}

fn cmd_graveyard(w: &World, req: &Value) -> Result<Value, String> {
    let s = settle_or_here(w, req, "settlement")?;
    let offset = opt_int(req, "offset")?.unwrap_or(0).max(0) as usize;
    let limit = opt_int(req, "limit")?.unwrap_or(50).clamp(1, 500) as usize;
    let (total, graves) = scene::graveyard(w, s, offset, limit);
    Ok(json!({ "settlement": s.0, "name": n::sname(w, s), "total": total, "offset": offset, "graves": graves }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(s: &mut Session, req: &str) -> Value {
        serde_json::from_str(&s.handle(req)).unwrap()
    }

    #[test]
    fn ping_and_errors() {
        let mut s = Session::new();
        let v = call(&mut s, r#"{"cmd":"ping"}"#);
        assert_eq!(v["ok"], true);
        assert_eq!(v["api"], API_VERSION);
        for bad in ["", "{", "[]", r#"{"cmd":1}"#, r#"{"cmd":"nope"}"#, r#"{"cmd":"summary"}"#, r#"{"cmd":"new","seed":-1}"#, r#"{"cmd":"new","seed":"x"}"#] {
            let v: Value = serde_json::from_str(&s.handle(bad)).unwrap();
            assert_eq!(v["ok"], false, "{bad}");
            assert!(v["error"].is_string());
        }
    }
}

// ----- the mage ------------------------------------------------------------------------------------

/// A chronicle sentence split into what anyone could tell and the aside only the
/// world knows (「（誰も知らないが、…）」), if any.
fn split_aside(t: &str) -> (String, Option<String>) {
    match t.find("（誰も知らないが、") {
        Some(i) => {
            let rest = &t[i..];
            let end = rest.find('）').map_or(rest.len(), |j| j + '）'.len_utf8());
            let aside = rest[..end].trim_start_matches('（').trim_end_matches('）').trim_start_matches("誰も知らないが、").to_string();
            (format!("{}{}", &t[..i], &rest[end..]), Some(aside))
        }
        None => (t.to_string(), None),
    }
}

fn working_json(c: &Comp) -> Value {
    json!({
        "op": magic::OPS[c.op as usize].0,
        "quantity": magic::qkey(c.quantity),
        "scope": magic::SCOPES[c.scope as usize].0,
        "duration": magic::DURATIONS[c.duration as usize].0,
        "power": c.power,
        "share": c.share,
        "words": magic::comp_words(c),
    })
}

fn key_arg(v: &Value, key: &str, f: fn(&str) -> Option<u8>, all: &[&str]) -> Result<u8, String> {
    match v.get(key) {
        Some(Value::String(s)) => f(s).ok_or_else(|| format!("unknown {key} \"{s}\" (one of {})", all.join(", "))),
        Some(Value::Number(x)) => x.as_u64().filter(|&x| (x as usize) < all.len()).map(|x| x as u8).ok_or_else(|| format!("{key} out of range")),
        _ => Err(format!("working needs \"{key}\"")),
    }
}

/// A working from JSON: an object of keys, or the name of a saved one.
fn working_arg(w: &World, req: &Value) -> Result<Comp, String> {
    let v = req.get("working").ok_or("request needs \"working\"")?;
    if let Some(name) = v.as_str() {
        return w.player.grimoire.iter().find(|s| s.name == name).map(|s| s.comp).ok_or_else(|| format!("no working named \"{name}\" in the grimoire"));
    }
    let keys = |t: &[(&'static str, &'static str)]| t.iter().map(|x| x.0).collect::<Vec<_>>();
    let op = key_arg(v, "op", magic::op_by_key, &keys(&magic::OPS))?;
    let quantity = key_arg(v, "quantity", magic::q_by_key, &keys(&magic::QUANTITIES))?;
    let scope = key_arg(v, "scope", magic::scope_by_key, &keys(&magic::SCOPES))?;
    let durs: Vec<&str> = magic::DURATIONS.iter().map(|x| x.0).collect();
    let duration = key_arg(v, "duration", magic::dur_by_key, &durs)?;
    let power = match v.get("power") {
        None => 2,
        Some(Value::String(s)) => magic::power_by_key(s).ok_or("power: faint, firm or overwhelming")?,
        Some(x) => x.as_u64().filter(|p| (1..=3).contains(p)).ok_or("power must be 1..=3")? as u8,
    };
    let share = match v.get("share") {
        None => 0,
        Some(x) => x.as_u64().filter(|s| *s <= 100).ok_or("share must be 0..=100 (percent; 0 = all)")? as u8,
    };
    Ok(Comp { op, quantity, scope, duration, power, share })
}

fn args_arg(w: &World, req: &Value) -> Result<Args, String> {
    let p = |k: &str| -> Result<PersonId, String> {
        match opt_int(req, k)? {
            Some(v) => person_arg(w, v),
            None => Ok(PersonId::NONE),
        }
    };
    let props = match req.get("props") {
        None => None,
        Some(Value::Array(a)) if a.len() >= 7 => {
            let mut x = [0u8; 8];
            for (i, v) in a.iter().take(7).enumerate() {
                x[i] = v.as_u64().filter(|&n| n <= 100).ok_or("props are 0..=100")? as u8;
            }
            Some(x)
        }
        Some(Value::Object(o)) => {
            let mut x = [0u8; 8];
            for (i, k) in ["density", "hardness", "lustre", "colour", "melting", "corrosion", "workability"].iter().enumerate() {
                x[i] = o.get(*k).and_then(Value::as_u64).filter(|&n| n <= 100).ok_or_else(|| format!("props.{k} (0..=100) missing"))? as u8;
            }
            Some(x)
        }
        _ => return Err("props: an object {density, hardness, lustre, colour, melting, corrosion, workability} or an array of seven".to_string()),
    };
    Ok(Args { target: p("target")?, source: p("source")?, props })
}

fn how_arg(req: &Value) -> Result<How, String> {
    let venue = match req.get("venue").and_then(Value::as_str) {
        None => 0,
        Some(k) => magic::venue_by_key(k).ok_or_else(|| format!("unknown venue \"{k}\" (one of {})", magic::VENUES.iter().map(|v| v.0).collect::<Vec<_>>().join(", ")))?,
    };
    let slot = match req.get("slot").and_then(Value::as_str) {
        None => 1,
        Some(k) => mage::slot_from_key(k).ok_or("slot: morning, midday, evening or night")?,
    };
    Ok(How { venue, slot, send_away: req.get("send_away").and_then(Value::as_bool).unwrap_or(false), proxy: req.get("proxy").and_then(Value::as_bool).unwrap_or(false), hide: match req.get("hide").and_then(Value::as_str) { None => 0, Some(k) => magic::HIDES.iter().position(|h| h.0 == k).ok_or("hide: none, land or slow")? as u8 } })
}

fn effects_json(w: &World, e: &magic::Effects) -> Value {
    json!({ "text": magic::effect_text(w, e), "lives": e.lives, "deaths": e.deaths, "averted": e.averted, "harm": e.harm, "perceived": (["no_one", "the_one", "the_house", "the_place"][e.perceived.min(3) as usize]) })
}

const SENSES: [&str; 4] = ["should_hold", "unsure", "nothing_to_act_on", "short_of_mana"];

fn sense_text(s: u8) -> &'static str {
    match s {
        0 => "これまでどおりなら、効くはずだ。",
        1 => "効くかどうかは、試してみなければ分からない。",
        2 => "ここには、それの向かう先がない。",
        _ => "身の内と土地の気を合わせても、足りないかもしれない。",
    }
}

/// The cost as the traveller feels it: against their own vessel (per ten thousand).
fn mana_words(w: &World, x: i32) -> &'static str {
    let r = x as i64 * 10_000 / w.player.mana_max.max(1) as i64;
    match r {
        _ if x <= 0 => "まったく要らない",
        0..=29 => "わずかで足りる",
        30..=159 => "いくらか要る",
        160..=599 => "かなり要る",
        600..=1599 => "ごっそり要る",
        _ => "とてつもなく要る",
    }
}

fn cmd_compose(w: &World, req: &Value) -> Result<Value, String> {
    let c = working_arg(w, req)?;
    let a = args_arg(w, req)?;
    let how = how_arg(req)?;
    let x = magic::expect(w, &c, &a);
    let seen_by = x.effects.as_ref().map(|e| mage::witnesses(w, &c, if e.anchor.is_some() { e.anchor } else { a.target }, &how, e.perceived, 0)).unwrap_or_default();
    let adults = seen_by.iter().filter(|&&q| w.p(q).age_on(w.day) >= 16).count();
    Ok(json!({
        "working": working_json(&c),
        "expectation": {
            "sense": SENSES[x.sense.min(3) as usize],
            "text": sense_text(x.sense),
            "cost": x.cost,
            "cost_words": mana_words(w, x.cost),
            "from_self": x.from_self,
            "from_land": x.from_land,
        },
        "effect": x.effects.as_ref().map(|e| effects_json(w, e)),
        "would_be_seen_by": { "count": seen_by.len(), "adults": adults, "people": prefs(w, &seen_by) },
        "note": "the mage's own expectation, from their theory; it can be wrong",
    }))
}

fn cmd_cast(w: &mut World, req: &Value) -> Result<Value, String> {
    let c = working_arg(w, req)?;
    let a = args_arg(w, req)?;
    let how = how_arg(req)?;
    let r = magic::cast(w, c, a, how)?;
    let ob = w.player.notebook.last().cloned().ok_or("no observation")?;
    let ev = &w.log.events[r.event.ix()];
    Ok(json!({
        "working": working_json(&c),
        "outcome": r.outcome.key(),
        "seen": magic::outcome_text(w, &ob),
        "event": r.event.0,
        "chronicle": n::render_event(w, ev),
        "chronicle_public": split_aside(&n::render_event(w, ev)).0,
        "chronicle_omniscient": n::deed_aside(w, ev).or_else(|| split_aside(&n::render_event(w, ev)).1),
        "witnesses": prefs(w, &ev.witnesses),
        "drawn": r.drawn,
        "land_drawn": r.land_drawn,
        "notebook": magic::observation_text(w, &ob),
        "mana": { "self": w.player.mana, "self_words": magic::self_words(w), "land": w.s(w.player.loc).mana, "land_words": magic::land_words(w, w.player.loc) },
        "day": w.day,
    }))
}

fn cmd_magic(w: &World, req: &Value) -> Result<Value, String> {
    let omni = req.get("omniscient").and_then(Value::as_bool).unwrap_or(false);
    let here = w.player.loc;
    let list = |t: &[(&'static str, &'static str)]| t.iter().map(|x| json!({ "key": x.0, "name": x.1 })).collect::<Vec<_>>();
    let made: Vec<Value> = w.substances.iter().enumerate().filter(|(_, s)| s.made.is_some()).map(|(i, s)| json!({ "id": i, "name": s.name, "words": magic::substance_words(s), "price": s.price, "event": s.made.0 })).collect();
    let mut out = json!({
        "mana": { "self": w.player.mana, "max": w.player.mana_max, "self_words": magic::self_words(w), "land": w.s(here).mana, "land_base": w.s(here).mana_base, "land_words": magic::land_words(w, here) },
        "ops": list(&magic::OPS),
        "quantities": list(&magic::QUANTITIES),
        "scopes": list(&magic::SCOPES),
        "durations": magic::DURATIONS.iter().map(|x| json!({ "key": x.0, "name": x.1, "days": x.2 })).collect::<Vec<_>>(),
        "powers": list(&magic::POWERS),
        "venues": list(&magic::VENUES),
        "insights": w.player.insights.iter().rev().take(10).map(|i| json!({ "day": i.day, "text": magic::insight_text(w, i) })).collect::<Vec<_>>(),
        "substances_made": made,
        "dispensations": w.player.dispensations.iter().filter(|d| d.state == 1).count(),
        "folk_here": magic::folk_here(w).iter().map(|&(i, k)| json!({ "key": magic::FOLK[i].key, "name": magic::FOLK[i].name, "keeper": pref(w, k) })).collect::<Vec<_>>(),
    });
    if omni {
        let g = &w.player.grasp;
        let topics: Vec<Value> = (0..magic::QN as u8).chain(magic::T_OP..magic::T_OP + 6).chain([magic::T_SCALE, magic::T_PRECISION]).map(|t| json!({ "topic": magic::topic_key(t), "level": magic::grasp_of(g, t) })).collect();
        out["omniscient"] = json!({ "grasp": topics, "anomaly": magic::anomaly(w).map(|s| s.0), "theory_season": w.player.theory.season, "actual_season": w.laws.global.season });
    }
    Ok(out)
}

fn cmd_grimoire(w: &World) -> Result<Value, String> {
    let rows: Vec<Value> = w.player.grimoire.iter().map(|s| json!({ "name": s.name, "working": working_json(&s.comp), "origin": magic::origin_text(w, s), "event": if s.event.is_some() { json!(s.event.0) } else { Value::Null } })).collect();
    Ok(json!({ "grimoire": rows }))
}

fn cmd_notebook(w: &World, req: &Value) -> Result<Value, String> {
    let omni = req.get("omniscient").and_then(Value::as_bool).unwrap_or(false);
    let limit = opt_int(req, "limit")?.unwrap_or(30).clamp(1, 400) as usize;
    let nb = &w.player.notebook;
    let rows: Vec<Value> = nb.iter().rev().take(limit).map(|o| {
        let mut r = json!({ "day": o.day, "date": n::date_text(o.day), "kind": (["working", "study", "experiment", "folk"][o.kind.min(3) as usize]), "text": magic::observation_text(w, o) });
        if o.kind == 0 {
            r["working"] = working_json(&o.comp);
            r["outcome"] = json!(magic::Outcome::from_code(o.outcome as i32).key());
            r["expected"] = json!(SENSES[o.expected.min(3) as usize]);
        }
        if omni {
            r["truth"] = json!(magic::CAUSE_KEYS.get(o.truth as usize).copied().unwrap_or("held"));
        }
        r
    }).collect();
    Ok(json!({ "total": nb.len(), "entries": rows }))
}

fn cmd_study(w: &mut World, req: &Value) -> Result<Value, String> {
    let t = req.get("topic").or_else(|| req.get("question")).and_then(Value::as_str).ok_or("study needs \"topic\" (a quantity, an operation, \"scale\" or \"precision\")")?;
    let topic = magic::topic_by_key(t).ok_or_else(|| format!("unknown topic \"{t}\""))?;
    let days = opt_int(req, "days")?.unwrap_or(7) as i32;
    let from = w.day;
    let here = w.player.loc;
    let r = magic::study(w, topic, days)?;
    let obs: Vec<String> = r.observations.iter().filter_map(|&i| w.player.notebook.get(i)).map(|o| magic::observation_text(w, o)).collect();
    let (news, omitted) = cap_news(scene::news_between(w, here, from, w.day));
    Ok(json!({ "topic": t, "days": r.days, "day": w.day, "date": n::date_text(w.day), "observations": obs, "news": news, "omitted": omitted }))
}

fn cmd_analyse(w: &mut World, req: &Value) -> Result<Value, String> {
    match req.get("working").and_then(Value::as_str) {
        None => Ok(json!({ "here": magic::folk_here(w).iter().map(|&(i, k)| json!({ "key": magic::FOLK[i].key, "name": magic::FOLK[i].name, "form": magic::FOLK[i].form, "keeper": pref(w, k) })).collect::<Vec<_>>() })),
        Some(k) => {
            let (i, keeper, ev) = magic::analyse(w, k)?;
            let f = &magic::FOLK[i];
            let saved = w.player.grimoire.iter().find(|s| s.name == f.name).cloned().ok_or("not saved")?;
            Ok(json!({ "name": f.name, "keeper": pref(w, keeper), "form": f.form, "core": f.core, "working": working_json(&magic::folk_comp(f)), "origin": magic::origin_text(w, &saved), "event": ev.0, "day": w.day }))
        }
    }
}

fn cmd_save_working(w: &mut World, req: &Value) -> Result<Value, String> {
    let name = req.get("name").and_then(Value::as_str).ok_or("needs \"name\"")?.to_string();
    let c = working_arg(w, req)?;
    magic::save(w, &name, c)?;
    Ok(json!({ "name": name, "working": working_json(&c) }))
}

fn cmd_persona(w: &mut World, req: &Value) -> Result<Value, String> {
    if let Some(name) = req.get("name").and_then(Value::as_str) {
        let trade = match req.get("trade").and_then(Value::as_str) {
            None => mage::persona(w).trade,
            Some(t) => mage::TRADES.iter().position(|x| x.0 == t).ok_or_else(|| format!("unknown trade (one of {})", mage::TRADES.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))? as u8,
        };
        mage::set_persona(w, name, trade)?;
    }
    let p = mage::persona(w);
    Ok(json!({ "name": p.name, "trade": mage::TRADES[p.trade as usize].0, "trade_name": mage::trade_name(p.trade), "label": mage::persona_label(w, w.player.persona), "trades": mage::TRADES.iter().map(|x| json!({ "key": x.0, "name": x.1 })).collect::<Vec<_>>() }))
}

fn said_json(w: &World, s: &talk::Said) -> Value {
    json!({
        "scene": s.scene,
        "beat": s.beat,
        "speaker": pref(w, PersonId(s.speaker)),
        "lines": s.lines,
        "choices": s.choices.iter().map(|c| json!({ "key": c.0, "text": c.1 })).collect::<Vec<_>>(),
        "offer": s.offer.as_ref().map(working_json),
        "offer_target": s.offer.as_ref().map(|_| json!({
            "person": s.offer_target.is_some().then(|| s.offer_target.0),
            "person_name": s.offer_target.is_some().then(|| n::full_name(w, s.offer_target)),
            "settlement": w.player.loc.0,
            "for": s.offer_for,
            "event": s.offer_event.is_some().then(|| s.offer_event.0),
        })),
        "watch": s.watch,
        "ended": s.ended,
    })
}

fn cmd_talk(w: &mut World, req: &Value) -> Result<Value, String> {
    let p = person_arg(w, need_int(req, "person")?)?;
    let s = talk::talk(w, p)?;
    Ok(said_json(w, &s))
}

fn cmd_say(w: &mut World, req: &Value) -> Result<Value, String> {
    let k = req.get("choice").and_then(Value::as_str).ok_or("say needs \"choice\"")?;
    let s = talk::say(w, k)?;
    Ok(said_json(w, &s))
}


// ----- the world with magic in it -------------------------------------------------------------------

/// A practitioner as the place knows them (omniscient adds the gift itself).
fn mage_row(w: &World, p: PersonId, omni: bool) -> Value {
    let g = crate::gift::gift(w, p);
    let mut r = json!({
        "id": p.0,
        "name": n::full_name(w, p),
        "age": w.age(p),
        "role": g.map_or("", |g| crate::gift::role_name(g.role)),
        "folk": crate::folk::FOLKS[w.p(p).folk.min(1) as usize],
        "workings": g.map(|g| g.known.iter().map(|&k| crate::gift::working_name(w, k)).collect::<Vec<_>>()).unwrap_or_default(),
    });
    if omni {
        if let Some(g) = g {
            r["omniscient"] = json!({ "talent": g.talent, "sight": g.sight, "vessel": g.vessel, "mana": g.mana, "understanding": g.understanding, "master": if g.master.is_some() { json!(g.master.0) } else { Value::Null } });
        }
    }
    r
}

fn cmd_mages(w: &World, req: &Value) -> Result<Value, String> {
    let omni = req.get("omniscient").and_then(Value::as_bool).unwrap_or(false);
    let s = match opt_int(req, "settlement")? {
        Some(x) => settle_arg(w, x)?,
        None => w.player.loc,
    };
    let mut out = json!({
        "settlement": s.0,
        "name": n::sname(w, s),
        "practitioners": crate::gift::practitioners(w, s).iter().map(|&p| mage_row(w, p, omni)).collect::<Vec<_>>(),
        "land_words": magic::land_words(w, s),
    });
    if omni {
        out["omniscient"] = json!({
            "land": { "mana": w.s(s).mana, "base": w.s(s).mana_base, "fill": crate::mana::fill(w, s), "spring": w.s(s).spring, "class": w.s(s).land },
            "power": crate::powers::power_at(w, s).map(|k| { let p = &w.powers[k as usize]; json!({ "name": p.name, "domain": crate::powers::DOMAINS[p.domain as usize].0, "temper": crate::powers::TEMPERS[p.temper as usize].0, "store": p.store, "strength": crate::powers::strength(w, k), "held_until": p.held_until, "favour": p.favour, "elder": p.elder, "liege": if p.liege == crate::model::NONE_POWER { Value::Null } else { json!(p.liege) }, "liege_name": w.powers.get(p.liege as usize).map(|l| l.name.clone()), "wants": crate::powers::WANTS[p.wants as usize % 4].0, "wants_words": crate::powers::WANTS[p.wants as usize % 4].1 }) }),
            "workings": w.workings.iter().enumerate().map(|(i, k)| json!({ "id": i, "name": k.name, "knowers": crate::gift::knowers(w, i as u16).len(), "lost": k.lost })).collect::<Vec<_>>(),
        });
    }
    Ok(out)
}

fn cmd_pray(w: &mut World, req: &Value) -> Result<Value, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".into());
    }
    let key = req.get("ask").and_then(Value::as_str).ok_or("ask: rain, harvest, warmth, healing or ground")?;
    let ask = crate::powers::ask_by_key(key).ok_or("ask: rain, harvest, warmth, healing or ground")?;
    let target = match opt_int(req, "target")? {
        Some(t) => PersonId(t as u32),
        None => PersonId::NONE,
    };
    let here = w.player.loc;
    let days = opt_int(req, "days")?.unwrap_or(1).clamp(1, 60) as i32;
    let r = crate::powers::vigil(w, crate::mage::PLAYER, here, ask, target, EventId::NONE, days);
    let ev = &w.log.events[r.event.ix()];
    let mut out = json!({ "event": r.event.0, "text": n::render_event(w, ev), "day": w.day });
    if let Some(i) = r.offer {
        out["offer"] = json!({ "index": i, "words": crate::powers::terms_text(w, i) });
    }
    Ok(out)
}

fn cmd_accept(w: &mut World, req: &Value) -> Result<Value, String> {
    let i = need_int(req, "index")? as usize;
    crate::powers::accept(w, i)?;
    Ok(json!({ "index": i, "held": w.player.dispensations.iter().filter(|d| d.state == 1).count() }))
}

/// The last attempt on the traveller's life by this court's side, as the
/// traveller knows it: who came, when, the event, and whether there is a trail
/// left to follow (and how far it has been followed).
fn attempt_json(w: &World, i: usize) -> Value {
    let pu = &w.player.pursuits[i];
    let Some(ev) = w.log.get(pu.attempt) else { return Value::Null };
    let came = if ev.actor.is_some() && ev.actor != crate::mage::PLAYER { ev.actor } else { ev.third };
    let trail = ev.causes.first().and_then(|&c| w.log.get(c)).and_then(|h| h.causes.first().and_then(|&c| w.log.get(c))).is_some();
    json!({
        "event": ev.id.0,
        "day": ev.day,
        "date": n::date_text(ev.day),
        "place": sid(ev.place),
        "place_name": n::sname(w, ev.place),
        "who": if came.is_some() { json!(came.0) } else { Value::Null },
        "who_text": if came.is_some() { json!(n::person_ref(w, came, n::RefStyle::Trade, ev.day)) } else { Value::Null },
        "trail": trail && pu.traced < 2,
        "traced": pu.traced,
        "text": n::render_event_with(w, ev, true),
    })
}

fn court_view(w: &World) -> Vec<Value> {
    (0..w.player.pursuits.len()).map(|i| {
        let pu = &w.player.pursuits[i];
        json!({
            "realm": pu.realm.0,
            "name": w.realms[pu.realm.ix()].name,
            "status": crate::court::STATUS[(pu.status as usize).min(crate::court::STATUS.len() - 1)],
            "awaiting": crate::court::AWAIT[(pu.awaiting as usize).min(crate::court::AWAIT.len() - 1)],
            "lines": crate::court::view_lines(w, i),
            "answers": crate::court::answers_open(w, i),
            "answer_texts": crate::court::answers_open(w, i).iter().map(|k| json!({ "key": k, "text": crate::court::answer_text(w, i, k) })).collect::<Vec<_>>(),
            "attempt": attempt_json(w, i),
        })
    }).collect()
}

/// The courts that know of you: what you know of where you stand, and the answers you can give now.
/// With `realm` and `answer`, gives that answer.
fn cmd_court(w: &mut World, req: &Value) -> Result<Value, String> {
    let said = match req.get("answer").and_then(Value::as_str) {
        Some(key) => {
            let r = need_int(req, "realm")?;
            if r < 0 || r as usize >= w.realms.len() {
                return Err("realm: no such realm".into());
            }
            crate::court::answer(w, RealmId(r as u8), key)?
        }
        None => Vec::new(),
    };
    Ok(json!({ "date": n::date_text(w.day), "said": said, "courts": court_view(w) }))
}

/// Follows the trail of an attempt on your life one step from where you stand.
fn cmd_trace(w: &mut World) -> Result<Value, String> {
    let t = crate::court::trace(w)?;
    Ok(json!({ "date": n::date_text(w.day), "lines": t.lines, "named": t.named.is_some().then(|| n::full_name(w, t.named)), "step": t.step, "done": t.done, "stopped": t.stopped, "go_to": t.go_to.map(|s| s.0), "go_to_name": t.go_to.map(|s| n::sname(w, s)) }))
}

fn cmd_dwell(w: &mut World, req: &Value) -> Result<Value, String> {
    let key = req.get("role").and_then(Value::as_str).ok_or("role: practice, study, teach or neighbour")?;
    let role = crate::dwell::role_by_key(key).filter(|&r| r > 0).ok_or("role: practice, study, teach or neighbour")?;
    let days = opt_int(req, "days")?.unwrap_or(360) as i32;
    let here = w.player.loc;
    let r = crate::dwell::dwell(w, role, days)?;
    let lines: Vec<Value> = r.events.iter().map(|&e| { let ev = &w.log.events[e.ix()]; json!({ "event": e.0, "date": n::date_text(ev.day), "text": n::render_event(w, ev) }) }).collect();
    let (news, omitted) = cap_news(scene::news_between(w, here, r.from, r.to));
    Ok(json!({ "role": key, "from": r.from, "to": r.to, "date": n::date_text(w.day), "yours": lines, "news": news, "omitted": omitted }))
}
