//! What the Chief tab shows, worked out from session state the window already
//! holds: the role a worker's title names, the tools a session called, a call
//! repeated back to back, the sessions an orchestrator started and the
//! follow-ups queued with `--after`. No storage of its own; `chief_view` draws it.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Hsla, SharedString};

use crate::agent::{Entry, ToolCall, ToolStatus};
use crate::model::Status;
use crate::{t, theme};

/// Identical calls in a row before a tool counts as a possible loop.
pub const LOOP_RUN: usize = 3;

/// The specialist a `/chief` worker plays, from the start of its title
/// (`TUERCA: 503 al crear páginas`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Tuerca,
    Pincel,
    Vigia,
    Sabueso,
    Crono,
    Escriba,
    Voz,
    Cuentas,
}

impl Role {
    pub const ALL: [Role; 8] = [
        Role::Tuerca,
        Role::Pincel,
        Role::Vigia,
        Role::Sabueso,
        Role::Crono,
        Role::Escriba,
        Role::Voz,
        Role::Cuentas,
    ];

    /// The name as the chief writes it in a title.
    pub fn name(self) -> &'static str {
        // l10n: the roles' names are proper names, the same in every language.
        match self {
            Role::Tuerca => "TUERCA",
            Role::Pincel => "PINCEL",
            Role::Vigia => "VIGÍA",
            Role::Sabueso => "SABUESO",
            Role::Crono => "CRONO",
            Role::Escriba => "ESCRIBA",
            Role::Voz => "VOZ",
            Role::Cuentas => "CUENTAS",
        }
    }

    /// What the role does, in a few words.
    pub fn duty(self) -> SharedString {
        match self {
            Role::Tuerca => t!("chief-role-tuerca"),
            Role::Pincel => t!("chief-role-pincel"),
            Role::Vigia => t!("chief-role-vigia"),
            Role::Sabueso => t!("chief-role-sabueso"),
            Role::Crono => t!("chief-role-crono"),
            Role::Escriba => t!("chief-role-escriba"),
            Role::Voz => t!("chief-role-voz"),
            Role::Cuentas => t!("chief-role-cuentas"),
        }
    }

    /// The avatar's color. Amber means "needs you" everywhere, so no role
    /// wears it; with more roles than hues, Cuentas stays neutral and tells
    /// itself apart by its accessory.
    pub fn color(self) -> Hsla {
        let [blue, _amber, green, violet, coral, cyan, rose, sand] = theme::CATEGORY;
        let hex = match self {
            Role::Tuerca => coral,
            Role::Pincel => rose,
            Role::Vigia => sand,
            Role::Sabueso => green,
            Role::Crono => cyan,
            Role::Escriba => violet,
            Role::Voz => blue,
            Role::Cuentas => return theme::text_muted(),
        };
        gpui::rgb(hex).into()
    }

    fn parse(word: &str) -> Option<Role> {
        let word = word.trim().to_uppercase().replace('Í', "I");
        Role::ALL
            .into_iter()
            .find(|r| r.name().replace('Í', "I") == word)
    }
}

/// The role a title starts with and the task after it; no role for a plain
/// session's title.
pub fn split_title(title: &str) -> (Option<Role>, &str) {
    if let Some((head, task)) = title.split_once(':')
        && let Some(role) = Role::parse(head)
    {
        return (Some(role), task.trim());
    }
    (None, title.trim())
}

/// Where a worker is, in the words the view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    NeedsYou,
    Working,
    Queued,
    Failed,
    Done,
}

impl Phase {
    pub fn of(status: Status) -> Phase {
        match status {
            Status::NeedsInput => Phase::NeedsYou,
            Status::Working => Phase::Working,
            Status::Error => Phase::Failed,
            Status::Idle => Phase::Done,
        }
    }

    pub fn word(self) -> SharedString {
        match self {
            Phase::NeedsYou => t!("chief-phase-needs-you"),
            Phase::Working => t!("chief-phase-working"),
            Phase::Queued => t!("chief-phase-queued"),
            Phase::Failed => t!("chief-phase-failed"),
            Phase::Done => t!("chief-phase-done"),
        }
    }
}

/// One tool a session called, with how often.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolUse {
    pub name: String,
    pub count: usize,
    /// A call of it is running now.
    pub running: bool,
    /// The session's last calls are this tool, the same call, `LOOP_RUN` or
    /// more times in a row.
    pub looping: bool,
}

/// The name a tool call goes by: Claude Code's own (Bash, Read…), else the
/// ACP kind the agent gave it.
pub fn tool_name(call: &ToolCall) -> String {
    if let Some(name) = call.tool_name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    let mut kind = call.kind.chars();
    match kind.next() {
        Some(first) => first.to_uppercase().chain(kind).collect(),
        None => "Tool".to_string(), // l10n: a fallback tool name, like Bash or Read.
    }
}

fn calls(entries: &[Arc<Entry>]) -> impl DoubleEndedIterator<Item = &ToolCall> {
    entries.iter().filter_map(|e| match &**e {
        Entry::Tool(call) if !call.is_subagent() => Some(call),
        _ => None,
    })
}

/// The tools a session called, the most used first (ties in the order they
/// were first used), with the one running now and a possible loop marked.
pub fn tool_uses(entries: &[Arc<Entry>]) -> Vec<ToolUse> {
    let mut uses: Vec<ToolUse> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for call in calls(entries) {
        let name = tool_name(call);
        let at = *index.entry(name.clone()).or_insert_with(|| {
            uses.push(ToolUse {
                name,
                count: 0,
                running: false,
                looping: false,
            });
            uses.len() - 1
        });
        uses[at].count += 1;
        if matches!(call.status, ToolStatus::InProgress | ToolStatus::Pending) {
            uses[at].running = true;
        }
    }
    if let Some(name) = looping_tool(entries)
        && let Some(&at) = index.get(&name)
    {
        uses[at].looping = true;
    }
    // Stable: equal counts keep the order of first use.
    uses.sort_by_key(|u| std::cmp::Reverse(u.count));
    uses
}

/// The tool whose same call ends the session `LOOP_RUN` or more times in a
/// row. Only the trailing run counts: a run the agent broke out of is over.
pub fn looping_tool(entries: &[Arc<Entry>]) -> Option<String> {
    let mut tail = calls(entries).rev();
    let last = tail.next()?;
    let same = |c: &&ToolCall| tool_name(c) == tool_name(last) && c.title == last.title;
    let run = 1 + tail.take_while(same).count();
    (run >= LOOP_RUN).then(|| tool_name(last))
}

/// Turns the session has taken: one per prompt sent.
pub fn turns(entries: &[Arc<Entry>]) -> usize {
    entries
        .iter()
        .filter(|e| matches!(&***e, Entry::User { .. }))
        .count()
}

/// The first line of the agent's latest message.
pub fn last_said(entries: &[Arc<Entry>]) -> Option<String> {
    entries.iter().rev().find_map(|e| match &**e {
        Entry::Agent { text } => text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map(str::to_string),
        _ => None,
    })
}

/// The latest tool call: what the session did last.
pub fn last_call(entries: &[Arc<Entry>]) -> Option<&ToolCall> {
    calls(entries).next_back()
}

/// The command a call ran, or its title when it ran none.
pub fn call_command(call: &ToolCall) -> String {
    call.raw_input
        .as_ref()
        .and_then(|v| v.get("command"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| call.title.clone())
}

/// A shell call that starts an agent session from the command line.
fn starts_sessions(call: &ToolCall) -> bool {
    let command = call_command(call);
    ["arakun agent start", "arakun agent new"] // l10n: commands matched in a shell call, never shown.
        .iter()
        .any(|c| command.contains(c))
}

fn call_output(call: &ToolCall) -> String {
    let mut out = call.terminal_output.clone();
    if let Some(raw) = &call.raw_output {
        out.push('\n');
        out.push_str(raw);
    }
    for c in &call.content {
        if let crate::agent::ToolContent::Text { text } = c {
            out.push('\n');
            out.push_str(text);
        }
    }
    out
}

/// A session an orchestrator started, and the title it asked for. Agents
/// rename their sessions, so the role often lives only in that request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    pub id: String,
    pub title: Option<String>,
}

/// The sessions, of `known`, that this session started with `arakun agent
/// start` or `new`: their ids are the first word of what those commands
/// print, matched in order with the `--title`s the commands passed. `None`
/// when it started none, so it is not an orchestrator.
pub fn dispatched(entries: &[Arc<Entry>], known: &[&str]) -> Option<Vec<Dispatch>> {
    let mut started: Vec<Dispatch> = Vec::new();
    let mut any = false;
    for call in calls(entries).filter(|c| starts_sessions(c)) {
        any = true;
        let mut titles = flag_values(&call_command(call), "--title").into_iter();
        let out = call_output(call);
        for word in out.split_whitespace() {
            if let Some(id) = known.iter().find(|k| **k == word)
                && !started.iter().any(|d| d.id == *id)
            {
                started.push(Dispatch {
                    id: id.to_string(),
                    title: titles.next(),
                });
            }
        }
    }
    any.then_some(started)
}

/// Every value of `flag` in a shell command, in order: `--title 'A: b'`,
/// `--title="A: b"` or `--title word`.
fn flag_values(command: &str, flag: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = command;
    while let Some(at) = rest.find(flag) {
        rest = &rest[at + flag.len()..];
        let value = rest.strip_prefix('=').unwrap_or(rest).trim_start();
        if value.len() == rest.len() && !rest.starts_with([' ', '\t']) {
            // `--titled`: another flag that starts the same way.
            continue;
        }
        let (text, used) = match value.chars().next() {
            Some(q @ ('\'' | '"')) => match value[1..].find(q) {
                Some(end) => (&value[1..=end], end + 2),
                None => (&value[1..], value.len()),
            },
            _ => {
                let end = value.find(char::is_whitespace).unwrap_or(value.len());
                (&value[..end], end)
            }
        };
        values.push(text.to_string());
        rest = &value[used..];
    }
    values
}

/// What the view reads of a session's entries: worked out on each draw for a
/// running agent, and once per change from the transcript of one that isn't.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digest {
    pub tools: Vec<ToolUse>,
    pub said: Option<String>,
    /// The command (or title) of the latest tool call.
    pub last: Option<String>,
    pub turns: usize,
    /// Set for an orchestrator: the sessions, of those known, it started.
    pub dispatched: Option<Vec<Dispatch>>,
}

pub fn digest(entries: &[Arc<Entry>], known: &[&str]) -> Digest {
    Digest {
        tools: tool_uses(entries),
        said: last_said(entries),
        last: last_call(entries).map(call_command),
        turns: turns(entries),
        dispatched: dispatched(entries, known),
    }
}

/// A follow-up queued with `--after`, waiting on the session it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub after: SharedString,
    pub title: String,
    pub model: String,
    /// Held by the 5-hour guard rather than by `after`.
    pub waiting_quota: bool,
}

/// A worker in the sessions column, before its live details are read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: SharedString,
    pub role: Option<Role>,
    pub phase: Phase,
    pub updated: u64,
}

/// One line of the sessions column: a session, or a follow-up queued after
/// the session above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Session(usize),
    /// A queued follow-up and whether the session it waits on is a line
    /// above (false: it waits on a session the column doesn't show).
    Queued(usize, bool),
}

/// The order of the sessions column: grouped by role in `Role::ALL`'s order,
/// plain sessions last; inside a group, the one that needs you first, then
/// by state and the newest first. Each follow-up comes right under the
/// session it waits on; those waiting on a session not shown, at the end.
pub fn arrange(slots: &[Slot], queued: &[Queued]) -> Vec<Line> {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&slots[a], &slots[b]);
        let group = |s: &Slot| s.role.map_or(Role::ALL.len(), |r| r as usize);
        group(a)
            .cmp(&group(b))
            .then(a.phase.cmp(&b.phase))
            .then(b.updated.cmp(&a.updated))
    });
    let mut lines = Vec::new();
    let mut placed = vec![false; queued.len()];
    for i in order {
        lines.push(Line::Session(i));
        for (q, chain) in queued.iter().enumerate() {
            if !placed[q] && chain.after == slots[i].id {
                placed[q] = true;
                lines.push(Line::Queued(q, true));
            }
        }
    }
    lines.extend(
        placed
            .iter()
            .enumerate()
            .filter(|(_, p)| !**p)
            .map(|(q, _)| Line::Queued(q, false)),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(name: &str, title: &str, status: ToolStatus) -> Arc<Entry> {
        let mut c: ToolCall = serde_json::from_value(json!({
            "id": title,
            "title": title,
            "kind": "execute",
            "status": "completed",
        }))
        .unwrap();
        c.tool_name = Some(name.to_string());
        c.status = status;
        Arc::new(Entry::Tool(c))
    }

    fn done(name: &str, title: &str) -> Arc<Entry> {
        call(name, title, ToolStatus::Completed)
    }

    fn slot(id: &str, role: Option<Role>, phase: Phase, updated: u64) -> Slot {
        Slot {
            id: id.to_string().into(),
            role,
            phase,
            updated,
        }
    }

    fn queued(after: &str) -> Queued {
        Queued {
            after: after.to_string().into(),
            title: format!("after {after}"),
            model: "opus".into(),
            waiting_quota: false,
        }
    }

    #[test]
    fn a_title_names_its_role() {
        assert_eq!(
            split_title("TUERCA: 503 al crear páginas"),
            (Some(Role::Tuerca), "503 al crear páginas")
        );
        assert_eq!(
            split_title("vigia: PR 2571"),
            (Some(Role::Vigia), "PR 2571")
        );
        assert_eq!(split_title("VIGÍA:review"), (Some(Role::Vigia), "review"));
        assert_eq!(
            split_title("Fix the login: again"),
            (None, "Fix the login: again")
        );
        assert_eq!(split_title("TUERCA fixes it"), (None, "TUERCA fixes it"));
    }

    #[test]
    fn no_role_wears_the_accent() {
        let amber: Hsla = gpui::rgb(theme::AMBER).into();
        for role in Role::ALL {
            assert_ne!(role.color(), amber, "{}", role.name());
        }
    }

    #[test]
    fn tools_are_counted_most_used_first() {
        let entries = vec![
            done("Read", "a.rs"),
            done("Bash", "cargo test"),
            done("Read", "b.rs"),
            call("Edit", "a.rs", ToolStatus::InProgress),
        ];
        let uses = tool_uses(&entries);
        let names: Vec<_> = uses.iter().map(|u| (u.name.as_str(), u.count)).collect();
        assert_eq!(names, [("Read", 2), ("Bash", 1), ("Edit", 1)]);
        assert!(uses[2].running);
        assert!(!uses[0].running);
        assert!(uses.iter().all(|u| !u.looping));
    }

    #[test]
    fn the_same_call_three_times_in_a_row_is_a_loop() {
        let mut entries = vec![
            done("Read", "a.rs"),
            done("Bash", "cargo test"),
            done("Bash", "cargo test"),
        ];
        assert_eq!(looping_tool(&entries), None);
        entries.push(done("Bash", "cargo test"));
        assert_eq!(looping_tool(&entries).as_deref(), Some("Bash"));
        let uses = tool_uses(&entries);
        assert!(uses.iter().find(|u| u.name == "Bash").unwrap().looping);
        assert!(!uses.iter().find(|u| u.name == "Read").unwrap().looping);
    }

    #[test]
    fn different_calls_of_one_tool_are_no_loop() {
        let entries = vec![
            done("Read", "a.rs"),
            done("Read", "b.rs"),
            done("Read", "c.rs"),
        ];
        assert_eq!(looping_tool(&entries), None);
    }

    #[test]
    fn a_loop_the_agent_left_is_over() {
        let entries = vec![
            done("Bash", "cargo test"),
            done("Bash", "cargo test"),
            done("Bash", "cargo test"),
            done("Edit", "a.rs"),
        ];
        assert_eq!(looping_tool(&entries), None);
    }

    #[test]
    fn an_orchestrator_is_known_by_the_sessions_it_started() {
        let mut start = match &*done("Bash", "arakun agent start") {
            Entry::Tool(c) => c.clone(),
            _ => unreachable!(),
        };
        start.raw_input = Some(json!({
            "command": "arakun agent start --model haiku --title 'TUERCA: fix main' 'go'"
        }));
        start.raw_output = Some("1733  claude/haiku  /tmp/wt\n".into());
        let entries = vec![done("Read", "a.rs"), Arc::new(Entry::Tool(start))];
        assert_eq!(
            dispatched(&entries, &["1733", "1744"]),
            Some(vec![Dispatch {
                id: "1733".into(),
                title: Some("TUERCA: fix main".into()),
            }])
        );
        assert_eq!(dispatched(&[done("Read", "a.rs")], &["1733"]), None);
    }

    #[test]
    fn titles_are_read_from_the_command() {
        assert_eq!(
            flag_values(
                r#"arakun agent start --title "VIGÍA: PR 12" x && arakun agent start --title=plain y"#,
                "--title"
            ),
            ["VIGÍA: PR 12", "plain"]
        );
        assert!(flag_values("arakun agent start --titled x", "--title").is_empty());
        assert!(flag_values("arakun agent start go", "--title").is_empty());
    }

    #[test]
    fn sessions_group_by_role_with_plain_ones_last() {
        let slots = vec![
            slot("plain", None, Phase::Working, 9),
            slot("crono", Some(Role::Crono), Phase::Done, 1),
            slot("tuerca-old", Some(Role::Tuerca), Phase::Done, 1),
            slot("tuerca-asks", Some(Role::Tuerca), Phase::NeedsYou, 0),
            slot("tuerca-new", Some(Role::Tuerca), Phase::Done, 5),
        ];
        let order: Vec<_> = arrange(&slots, &[])
            .into_iter()
            .map(|l| match l {
                Line::Session(i) => slots[i].id.as_ref(),
                Line::Queued(..) => unreachable!(),
            })
            .collect();
        assert_eq!(
            order,
            ["tuerca-asks", "tuerca-new", "tuerca-old", "crono", "plain"]
        );
    }

    #[test]
    fn a_follow_up_sits_under_the_session_it_waits_on() {
        let slots = vec![
            slot("a", Some(Role::Tuerca), Phase::Working, 1),
            slot("b", Some(Role::Escriba), Phase::Done, 1),
        ];
        let chains = vec![queued("gone"), queued("a"), queued("a")];
        assert_eq!(
            arrange(&slots, &chains),
            [
                Line::Session(0),
                Line::Queued(1, true),
                Line::Queued(2, true),
                Line::Session(1),
                Line::Queued(0, false),
            ]
        );
    }

    #[test]
    fn turns_and_last_words_come_from_the_entries() {
        let entries = vec![
            Arc::new(
                serde_json::from_value::<Entry>(json!({"type": "user", "text": "go", "at": 1}))
                    .unwrap(),
            ),
            Arc::new(Entry::Agent {
                text: "\n  Ya lo reproduje.\nVoy en los tests.".into(),
            }),
            done("Read", "a.rs"),
        ];
        assert_eq!(turns(&entries), 1);
        assert_eq!(last_said(&entries).as_deref(), Some("Ya lo reproduje."));
        assert_eq!(last_call(&entries).map(|c| c.title.as_str()), Some("a.rs"));
    }
}
