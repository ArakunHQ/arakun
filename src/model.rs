//! Projects are git repositories; each environment is one of their worktrees and
//! owns its own sessions and terminals. The window has one row of tabs
//! (`TabStrip`) for all of them: a tab says which environment it works in, and
//! showing it shows that environment.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Entity, SharedString, Subscription, UniformListScrollHandle};

use crate::agent::{AgentKind, SessionMeta, Thread, ThreadView};
use crate::browser::BrowserView;
use crate::explorer::Explorer;
use crate::git;
use crate::terminal::{Terminal, TerminalView};

/// The agent picked last, anywhere, as its place in `AgentKind::ALL`: new environments start with it.
static LAST_AGENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// The agent a new environment starts with: the last one picked (Droid until one is).
pub fn default_agent() -> AgentKind {
    let i = LAST_AGENT.load(std::sync::atomic::Ordering::Relaxed);
    AgentKind::ALL
        .get(i as usize)
        .copied()
        .unwrap_or(AgentKind::Droid)
}

pub fn set_default_agent(agent: AgentKind) {
    let i = AgentKind::ALL.iter().position(|a| *a == agent).unwrap_or(1);
    LAST_AGENT.store(i as u8, std::sync::atomic::Ordering::Relaxed);
}

pub use arakun_core::model::{Status, unix_now, workspaces_root, worktree_path};

#[derive(Clone)]
pub enum TabKind {
    NewSession,
    Session {
        agent: AgentKind,
        id: SharedString,
    },
    Browser {
        url: SharedString,
    },
    File {
        path: PathBuf,
    },
    Diff {
        path: String,
        untracked: bool,
    },
    /// The project's scratch notes.
    Notes,
    /// The phone page: on/off, link and QR code (`phone_view`).
    Phone,
    /// The machines running `arakun server` and their sessions (`servers_view`).
    Servers,
    /// The CoderSpace tasks assigned to the signed-in person.
    #[cfg(feature = "coderlabs")]
    Tasks,
    /// The GitHub Actions runs of the project: CI and deploys.
    Runs,
    /// Every branch of the project against the default one, with its PR (`branches_view`).
    Branches,
    /// The inbox of the user's GitHub notifications (`github_view`).
    GitHub,
    /// What agents remember about the project and the user (`arakun mem`).
    Memory,
    /// The signed-in Cloudflare account: Workers, domains, activity.
    #[cfg(feature = "cloudflare")]
    Cloudflare,
    /// arakun.dev's live visitors and waitlist (`site_view`).
    #[cfg(feature = "coderlabs")]
    Site,
    /// The PostHog project of the open project (`posthog_view`).
    #[cfg(feature = "posthog")]
    PostHog,
    /// The Linear issues assigned to the user (`linear_view`).
    Linear,
    /// The canvases of a Doop instance (`doop_view`).
    Doop,
    /// What agent sessions used: cost, tokens and credits over time.
    Usage,
    /// The design system's tokens and components (`gallery_view`).
    #[cfg(feature = "gallery")]
    Gallery,
    /// The pages of the environment's `artifacts/` folder (`artifacts_view`).
    Artifacts,
    /// The orchestrator's worker sessions and their tools (`chief_view`).
    #[cfg(feature = "chief")]
    Chief,
    /// A design canvas's HTML frames rendered natively (`canvas_view`).
    #[cfg(feature = "canvas")]
    Canvas,
    /// MCP servers, plugins, skills and permissions of the agents (`extensions_view`).
    Marketplace,
    /// Arakun Teams, for accounts the Teams server lets in (`arakun_teams::view`).
    Teams,
    /// What the team hub holds, to read with time (`team_view`).
    #[cfg(feature = "team")]
    Team,
}

/// A saved task of a project: a shell command run in a terminal, or a prompt
/// an agent works on in a new session; by hand or on a schedule.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Automation {
    pub name: String,
    /// The shell command, or the prompt when `agent` is set.
    pub body: String,
    /// Key of the agent that gets `body` as its prompt; None runs a command.
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub schedule: crate::schedule::Schedule,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// The environment it runs in; None (or a removed one) is the main checkout.
    #[serde(default)]
    pub env: Option<PathBuf>,
    /// Scheduled times up to here (unix seconds) were handled, run or missed.
    #[serde(default)]
    pub checked: u64,
    #[serde(default)]
    pub last_run: Option<u64>,
    /// The session the last agent run started.
    #[serde(default)]
    pub last_session: Option<String>,
}

fn yes() -> bool {
    true
}

/// A run missed by less than this (arakun was closed, the laptop asleep) still
/// happens once arakun notices; older ones are skipped.
pub const GRACE_SECS: u64 = 3600;

impl Automation {
    pub fn agent(&self) -> Option<AgentKind> {
        self.agent.as_deref().map(AgentKind::from_id)
    }

    /// The next scheduled run, if it is scheduled and enabled.
    pub fn next_run(&self, now: u64) -> Option<u64> {
        if !self.enabled {
            return None;
        }
        self.schedule
            .next_after(self.checked.max(now.saturating_sub(GRACE_SECS)))
    }
}

/// Read-only text shown by file and diff tabs, loaded off the main thread.
pub enum Document {
    Loading,
    Lines(Arc<Doc>),
    /// An image file, drawn instead of read as text.
    Image(std::path::PathBuf),
    /// A spreadsheet, drawn as a grid.
    Sheet(Arc<crate::sheet::Workbook>),
    Failed(SharedString),
    /// A diff too large to load unless asked: building it on every change of
    /// a growing file would stall the app.
    TooLarge(SharedString),
}

/// A load that panicked shows as one that failed.
impl crate::guard::Fallback for Document {
    fn fallback(panicked: crate::guard::Panicked) -> Self {
        Document::Failed(panicked.to_string().into())
    }
}

/// A loaded document: its lines and, for known languages, per-line color spans.
pub struct Doc {
    pub lines: Vec<SharedString>,
    pub spans: Vec<crate::highlight::LineSpans>,
}

impl Doc {
    pub fn plain(lines: Vec<SharedString>) -> Self {
        let spans = vec![Vec::new(); lines.len()];
        Self { lines, spans }
    }
}

pub struct Tab {
    /// Stable identity for the back/forward history, which outlives index shifts.
    pub id: u64,
    /// The environment a session, file, diff or browser tab works in, by its
    /// path. Showing the tab shows that environment. A view (GitHub, Usage…)
    /// has none and follows the environment on screen.
    pub env: Option<PathBuf>,
    pub title: SharedString,
    pub kind: TabKind,
    /// The page of a browser tab, created the first time the tab is shown.
    pub browser: Option<BrowserTab>,
    pub doc: Option<Document>,
    /// Scroll of a file or diff tab, so it can be moved to a line.
    pub scroll: UniformListScrollHandle,
    /// The line (0-based) a file tab was opened at, marked until the next jump.
    pub target_line: Option<usize>,
    /// A view opened from the rail and not used yet: the next one takes its place.
    pub preview: bool,
    /// A markdown file tab shown rendered (MD Viewer): its parsed blocks, redone
    /// when the file reloads. `None` shows the raw lines.
    pub markdown: Option<std::rc::Rc<Vec<crate::agent::markdown::Block>>>,
    /// The sheet shown by a spreadsheet tab.
    pub sheet: usize,
    /// A diff tab loads its diff even past the size limit ("Show anyway").
    pub large: bool,
    /// Counts the loads of a file or diff tab: only the latest one shows,
    /// whichever finishes last.
    pub loads: u64,
    /// Pinned to the title bar, which then shows it whatever else it hides
    /// (`tab_layout::BarShows::Pinned`).
    pub pinned: bool,
}

impl Tab {
    fn next_id() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    pub fn new(title: impl Into<SharedString>, kind: TabKind) -> Self {
        Self {
            id: Self::next_id(),
            env: None,
            title: title.into(),
            kind,
            browser: None,
            doc: None,
            scroll: UniformListScrollHandle::new(),
            target_line: None,
            preview: false,
            markdown: None,
            sheet: 0,
            large: false,
            loads: 0,
            pinned: false,
        }
    }

    /// A tab that works in the environment at `env`.
    pub fn of(env: &Path, title: impl Into<SharedString>, kind: TabKind) -> Self {
        Self {
            env: Some(env.to_path_buf()),
            ..Self::new(title, kind)
        }
    }

    /// The blank tab an environment starts a session from.
    pub fn new_session(env: &Path) -> Self {
        // l10n: the default title as the tab stores it; code matches on it
        Self::of(env, "New session", TabKind::NewSession)
    }

    pub fn is_in(&self, env: &Path) -> bool {
        self.env.as_deref() == Some(env)
    }

    /// The session a session tab shows.
    pub fn session_id(&self) -> Option<&SharedString> {
        match &self.kind {
            TabKind::Session { id, .. } => Some(id),
            _ => None,
        }
    }
}

/// One agent conversation in an environment. Its transcript lives in
/// `sessions/<id>.json`; the agent process only runs while `live` is set.
pub struct BrowserTab {
    pub view: Entity<BrowserView>,
    pub _events: Subscription,
}

pub struct Session {
    pub id: SharedString,
    pub title: SharedString,
    pub agent: AgentKind,
    pub status: Status,
    /// Unix seconds of the last activity.
    pub updated: u64,
    pub added: u32,
    pub removed: u32,
    /// Lets a later run resume the agent's own session.
    pub meta: Option<SessionMeta>,
    /// The CoderSpace task it was started from.
    #[cfg(feature = "coderlabs")]
    pub task: Option<String>,
    /// The GitHub Actions run it was started to fix.
    pub ci_run: Option<u64>,
    /// The pull request it opened, while arakun watches it for review
    /// comments and failed checks to send back (`shell/pr_watch.rs`).
    pub watch: Option<crate::github::pr::Watch>,
    /// The issue it works on, and whether it was started from it or picked
    /// by hand (`crate::issue_link`). Kept apart from the title, which the
    /// agent may replace.
    pub issue: Option<crate::issue_link::IssueLink>,
    /// Started by `arakun agent new`: the model it asked for.
    pub cli_model: Option<String>,
    /// Its agent's permission requests are allowed without asking.
    pub auto_allow: bool,
    /// What it is for, picked before its first prompt.
    pub focus: crate::agent::Focus,
    /// The sessions it took over from other agents ("Continue with"), oldest
    /// first; their history is already in this one's transcript.
    pub continues: Vec<Earlier>,
    /// Archived, by hand or once its pull request merged (`crate::settle`):
    /// the sessions list leaves it out until it is used again or restored.
    pub settled: bool,
    /// Unix seconds it was last archived; 0 when it was archived before
    /// Arakun kept the time, or never.
    pub settled_at: u64,
    /// It finished a turn while the user looked elsewhere. Until they open
    /// it, it waits on them like a question would.
    pub unread: bool,
    pub live: Option<LiveSession>,
}

/// A session another agent went on with: its transcript file and its agent's
/// own session, which must not come back as a session of its own.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Earlier {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_session: Option<String>,
}

pub struct LiveSession {
    pub thread: Entity<Thread>,
    pub view: Entity<ThreadView>,
    pub _events: Subscription,
    pub _view_events: Subscription,
}

impl Session {
    pub fn new(id: SharedString, title: SharedString, agent: AgentKind) -> Self {
        Self {
            id,
            title,
            agent,
            status: Status::Idle,
            updated: unix_now(),
            added: 0,
            removed: 0,
            meta: None,
            #[cfg(feature = "coderlabs")]
            task: None,
            ci_run: None,
            watch: None,
            issue: None,
            cli_model: None,
            auto_allow: false,
            focus: crate::agent::Focus::Code,
            continues: Vec::new(),
            settled: false,
            settled_at: 0,
            unread: false,
            live: None,
        }
    }

    /// The saved issue's short name for its row (`ENG-412`, `#12`).
    pub fn issue_key(&self) -> Option<SharedString> {
        self.issue.as_ref()?.issue().map(|i| i.key())
    }

    /// Its state as the sidebar and the Inbox show it: a finished turn not
    /// yet read needs the user.
    pub fn shown_status(&self) -> Status {
        if self.unread && self.status == Status::Idle {
            Status::NeedsInput
        } else {
            self.status
        }
    }
}

/// The mark a session from Linear keeps: its issue's identifier, cut to one
/// short line. It comes from Linear, so a row can't be made to hold more.
pub fn linear_mark(identifier: &str) -> Option<SharedString> {
    let line = identifier.trim().lines().next()?.trim();
    (!line.is_empty()).then(|| line.chars().take(32).collect::<String>().into())
}

/// "now", "5m", "3h", "2d" for the session list.
pub fn age(updated: u64) -> SharedString {
    let secs = unix_now().saturating_sub(updated);
    match secs {
        0..60 => "now".into(),
        60..3600 => format!("{}m", secs / 60).into(),
        3600..86400 => format!("{}h", secs / 3600).into(),
        _ => format!("{}d", secs / 86400).into(),
    }
}

/// A live shell in the dock. Dropping it hangs up the shell.
pub struct TermTab {
    pub terminal: Entity<Terminal>,
    pub view: Entity<TerminalView>,
    /// Its number in the dock, `arakun run` and `arakun logs`. Not reused while
    /// arakun runs, so closing a terminal never makes another answer to it.
    pub number: usize,
    /// What `arakun run` or an automation started in it.
    pub command: Option<SharedString>,
    /// Output arrived while this tab was not on screen.
    pub unseen: bool,
    pub _events: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SplitDir {
    Right,
    Down,
}

/// The most panes the main area splits into, side by side in one row or column.
pub const MAX_PANES: usize = 3;

/// Panes beside the active tab, in one row or one column. The focused pane
/// always shows `active_tab`, so everything that acts on "the tab on screen"
/// keeps working; the other panes only remember which tab they hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    /// Ids of the tabs in the panes that are not focused, in screen order
    /// (left to right, or top to bottom): one or two.
    pub others: Vec<u64>,
    /// Where the focused pane sits among all the panes: 0 for the first.
    pub focus: usize,
    pub dir: SplitDir,
    /// Share of the width (or height) each pane takes, in screen order. They
    /// add up to 1, and none is below `MIN_SHARE`.
    pub shares: Vec<f32>,
}

impl Split {
    pub const MIN_SHARE: f32 = 0.2;

    /// Two panes: the focused one and the one showing `other`, the focused one
    /// first when `focus_first`. `first_share` is the first pane's share.
    pub fn pair(other: u64, dir: SplitDir, focus_first: bool, first_share: f32) -> Self {
        let first = first_share.clamp(Self::MIN_SHARE, 1. - Self::MIN_SHARE);
        Self {
            others: vec![other],
            focus: if focus_first { 0 } else { 1 },
            dir,
            shares: vec![first, 1. - first],
        }
    }

    /// A split read back from disk: the tabs of the other panes in screen
    /// order, `None` for one that did not come back (its pane closes), the
    /// focused pane's place and every pane's share. `None` when no other pane
    /// is left.
    pub fn restore(
        dir: SplitDir,
        others: &[Option<u64>],
        focus: usize,
        shares: &[f32],
    ) -> Option<Self> {
        let others = &others[..others.len().min(MAX_PANES - 1)];
        let n = others.len() + 1;
        let mut slots: Vec<Option<Option<u64>>> = others.iter().copied().map(Some).collect();
        slots.insert(focus.min(n - 1), None);
        let shares = if shares.len() == n && shares.iter().all(|s| s.is_finite() && *s > 0.) {
            shares.to_vec()
        } else {
            vec![1. / n as f32; n]
        };
        let (slots, shares): (Vec<Option<u64>>, Vec<f32>) = slots
            .into_iter()
            .zip(shares)
            .filter_map(|(slot, share)| match slot {
                None => Some((None, share)),
                Some(Some(id)) => Some((Some(id), share)),
                Some(None) => None,
            })
            .unzip();
        let mut split = Self {
            others: Vec::new(),
            focus: 0,
            dir,
            shares,
        };
        split.set_slots(slots);
        split.fit_shares();
        (!split.others.is_empty()).then_some(split)
    }

    /// The panes, the focused one counted.
    pub fn pane_count(&self) -> usize {
        self.others.len() + 1
    }

    pub fn focus_first(&self) -> bool {
        self.focus == 0
    }

    /// The tab of each pane in screen order, `None` for the focused one.
    pub fn slots(&self) -> Vec<Option<u64>> {
        let mut slots: Vec<Option<u64>> = self.others.iter().copied().map(Some).collect();
        slots.insert(self.focus.min(slots.len()), None);
        slots
    }

    fn set_slots(&mut self, slots: Vec<Option<u64>>) {
        self.focus = slots.iter().position(Option::is_none).unwrap_or(0);
        self.others = slots.into_iter().flatten().collect();
    }

    /// Screen position of the pane showing `id`, when it is not the focused one.
    pub fn pane_of(&self, id: u64) -> Option<usize> {
        self.slots().iter().position(|s| *s == Some(id))
    }

    /// Screen positions of the panes that are not focused, nearest the
    /// focused one first; of two as near, the one after it.
    pub fn near(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.pane_count())
            .filter(|p| *p != self.focus)
            .collect();
        order.sort_by_key(|p| (p.abs_diff(self.focus), *p < self.focus));
        order
    }

    /// The pane next to the focused one: the one after it, or the one before
    /// when it is the last.
    pub fn beside(&self) -> usize {
        self.near().first().copied().unwrap_or(0)
    }

    /// The focused pane trades places with the next one (the last with the
    /// first); each keeps its tab and its size.
    pub fn swap(&mut self) {
        let next = (self.focus + 1) % self.pane_count();
        self.swap_panes(self.focus, next);
    }

    /// The panes at `a` and `b` trade places, each with its tab and its size.
    pub fn swap_panes(&mut self, a: usize, b: usize) {
        let mut slots = self.slots();
        if a.max(b) >= slots.len() || self.shares.len() != slots.len() {
            return;
        }
        slots.swap(a, b);
        self.shares.swap(a, b);
        self.set_slots(slots);
    }

    /// The pane at `pane` gets the focus: its tab became the active one, and
    /// `prev`, the tab the focused pane showed, stays in that pane.
    pub fn focus_pane(&mut self, pane: usize, prev: u64) {
        let mut slots = self.slots();
        if pane >= slots.len() || pane == self.focus {
            return;
        }
        slots[self.focus] = Some(prev);
        slots[pane] = None;
        self.set_slots(slots);
    }

    /// A new pane right after the focused one gets the focus, and `prev`, the
    /// tab the focused pane showed, stays in that pane. All panes get the same
    /// size. False when the split has no room left.
    pub fn add_after_focus(&mut self, prev: u64) -> bool {
        if self.pane_count() >= MAX_PANES {
            return false;
        }
        let mut slots = self.slots();
        slots[self.focus] = Some(prev);
        slots.insert(self.focus + 1, None);
        self.set_slots(slots);
        self.equalize();
        true
    }

    /// The pane at `pane` shows the tab `id` instead; the focus stays.
    pub fn set_pane(&mut self, pane: usize, id: u64) {
        let mut slots = self.slots();
        if pane < slots.len() && pane != self.focus {
            slots[pane] = Some(id);
            self.set_slots(slots);
        }
    }

    /// The focused pane closes and the one at `pane` gets the focus; its tab
    /// is the active one now. The panes left share the room. False when only
    /// one pane is left, so the split is over.
    pub fn close_focused(&mut self, pane: usize) -> bool {
        let mut slots = self.slots();
        if pane >= slots.len() || pane == self.focus {
            return !self.others.is_empty();
        }
        slots[pane] = None;
        slots.remove(self.focus);
        if self.focus < self.shares.len() {
            self.shares.remove(self.focus);
        }
        self.set_slots(slots);
        self.fit_shares();
        !self.others.is_empty()
    }

    /// Closes the panes whose tab `keep` turns down; the panes left share
    /// their room. False when only the focused pane is left.
    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) -> bool {
        let slots = self.slots();
        if slots.iter().flatten().all(|id| keep(*id)) {
            return !self.others.is_empty();
        }
        let shares = std::mem::take(&mut self.shares);
        let (slots, shares): (Vec<Option<u64>>, Vec<f32>) = slots
            .into_iter()
            .zip(shares.into_iter().chain(std::iter::repeat(0.)))
            .filter(|(slot, _)| slot.is_none_or(&keep))
            .unzip();
        self.shares = shares;
        self.set_slots(slots);
        self.fit_shares();
        !self.others.is_empty()
    }

    /// Every pane gets the same size.
    pub fn equalize(&mut self) {
        let n = self.pane_count();
        self.shares = vec![1. / n as f32; n];
    }

    /// Brings the shares back to one per pane, adding up to 1, none too small.
    fn fit_shares(&mut self) {
        let total: f32 = self.shares.iter().sum();
        if self.shares.len() != self.pane_count() || total <= 0. {
            return self.equalize();
        }
        for s in &mut self.shares {
            *s /= total;
        }
        if self.shares.iter().any(|s| *s < Self::MIN_SHARE - 1e-4) {
            self.equalize();
        }
    }

    /// The divider after the pane at `handle` was dragged to `at`, a share
    /// of the whole from its start: only the two panes beside it change size.
    pub fn drag(&mut self, handle: usize, at: f32) {
        if handle + 1 >= self.shares.len() {
            return;
        }
        let before: f32 = self.shares[..handle].iter().sum();
        let pair = self.shares[handle] + self.shares[handle + 1];
        let max = pair - Self::MIN_SHARE;
        if max < Self::MIN_SHARE {
            return;
        }
        let first = (at - before).clamp(Self::MIN_SHARE, max);
        self.shares[handle] = first;
        self.shares[handle + 1] = pair - first;
    }
}

pub struct Environment {
    pub path: PathBuf,
    pub name: SharedString,
    pub branch: SharedString,
    pub is_checkout: bool,
    /// The random name the "New environment" dialog gave the branch. The first
    /// prompt sent here renames it to one that says what the work is, as long as
    /// the branch still has this name: a name picked by hand is the user's.
    pub placeholder: Option<String>,
    /// Shown by its branch, not its folder: arakun named or renamed the branch, so
    /// the folder no longer says what the environment is.
    pub follow_branch: bool,
    pub sessions: Vec<Session>,
    pub terminals: Vec<TermTab>,
    pub active_terminal: usize,
    /// Terminals opened here since arakun started; the next one's number.
    pub terminals_opened: usize,
    pub changes: Vec<git::Change>,
    pub agent: AgentKind,
    /// Native Droid settings picked on the New session tab, for the next session.
    pub draft_settings: Vec<(crate::agent::Setting, String)>,
    /// The focus picked on the New session tab; None takes the project's
    /// (`Project::next_focus`).
    pub focus: Option<crate::agent::Focus>,
    /// Claude Code settings for the next session: picked on the New session tab,
    /// or last changed in one of this environment's sessions.
    pub claude_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for OpenCode.
    pub opencode_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for Codex.
    pub codex_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for Devin.
    pub devin_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for Cursor.
    pub cursor_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for Antigravity.
    pub antigravity_settings: Vec<(crate::agent::Setting, String)>,
    /// The same for Workers AI.
    pub workers_ai_settings: Vec<(crate::agent::Setting, String)>,
    pub explorer: Explorer,
    pub sync: git::Sync,
    pub pr: Option<git::PullRequest>,
    /// Branch and time of the last `gh pr view`, so the network is asked rarely.
    pub pr_checked: Option<(SharedString, std::time::Instant)>,
    /// A push, pull or PR running from the Changes panel.
    pub git_busy: Option<GitOp>,
    pub git_error: Option<SharedString>,
    /// Why a server's changes could not be read the last time it was asked:
    /// the panel then shows what it had, or nothing, and says so.
    pub status_error: Option<SharedString>,
    /// Unix seconds it was last on screen, for the cleanup of old environments.
    pub used: u64,
    /// A folder on a paired server, not here. Its sessions run there; nothing
    /// of it is saved, the server's inbox brings it back each time.
    pub remote: Option<Remote>,
}

/// Where a remote environment is: the server (`crate::servers`) and the
/// folder's path on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub server: String,
    /// What the server calls itself, shown beside the environment.
    pub machine: SharedString,
    pub place: String,
}

impl Remote {
    /// The path a remote environment goes by here. No folder has it: the
    /// scheme keeps it from ever naming one, and it is unique per folder.
    pub fn env_path(server: &str, place: &str) -> PathBuf {
        PathBuf::from(format!("{}{server}{place}", Self::SCHEME))
    }

    /// The path of a project only servers have, under the key it is found by.
    pub fn project_path(key: &str) -> PathBuf {
        PathBuf::from(format!("{}project/{key}", Self::SCHEME))
    }

    /// Whether `path` is one of the two above.
    pub fn is_path(path: &Path) -> bool {
        path.to_string_lossy().starts_with(Self::SCHEME)
    }

    const SCHEME: &str = "arakun-server://";
}

/// A tab that was closed: where it was, what it showed and in which environment.
pub struct ClosedTab {
    pub index: usize,
    pub kind: TabKind,
    pub env: Option<PathBuf>,
}

/// The window's one row of tabs, for every project and environment. A tab that
/// works in an environment says which (`Tab::env`), and the tabs of one
/// environment stay next to each other until the user moves them.
#[derive(Default)]
pub struct TabStrip {
    pub tabs: Vec<Tab>,
    pub active_tab: usize,
    /// Tab ids visited, newest last (the active tab on top), for Back.
    pub tab_back: Vec<u64>,
    /// Tabs gone Back from, for Forward.
    pub tab_fwd: Vec<u64>,
    /// Tabs closed, newest last: Reopen closed tab takes them back in turn.
    pub closed_tabs: Vec<ClosedTab>,
    /// The split on screen. Its tabs may work in different environments.
    pub split: Option<Split>,
    /// The environment the split on screen belongs to: the one of its focused
    /// pane, which is the environment on screen. Moving the focus to another
    /// pane moves the split to that pane's environment instead of putting it
    /// aside, so one split can show the tabs of several environments.
    pub split_env: Option<PathBuf>,
    /// The splits of the environments that are not on screen, each with the tab
    /// its focused pane showed. One comes back with its environment, or with
    /// the tab of any of its panes.
    pub parked: std::collections::HashMap<PathBuf, (Split, u64)>,
    /// The tab each environment showed last, which going to the environment shows again.
    pub front: std::collections::HashMap<PathBuf, u64>,
}

impl TabStrip {
    pub fn active(&self) -> Option<&Tab> {
        self.tabs.get(self.active_tab)
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// The first tab of the environment at `env` that `is` picks.
    pub fn find_in(&self, env: &Path, is: impl Fn(&Tab) -> bool) -> Option<usize> {
        self.tabs.iter().position(|t| t.is_in(env) && is(t))
    }

    /// The tab of session `id`. Session ids are unique across environments.
    pub fn session_tab(&self, id: &str) -> Option<usize> {
        self.tabs
            .iter()
            .position(|t| matches!(&t.kind, TabKind::Session { id: tid, .. } if tid.as_ref() == id))
    }

    /// Whether the tab at `index` is the active one and `env`, the environment
    /// on screen, has no other tab. Closing it leaves `env` nothing to show.
    pub fn is_last_on_screen(&self, index: usize, env: &Path) -> bool {
        index == self.active_tab
            && !self
                .tabs
                .iter()
                .enumerate()
                .any(|(i, t)| i != index && t.is_in(env))
    }

    /// Whether tab `id` is a pane of a split, the one on screen or one put
    /// aside: closing it would change that split.
    pub fn in_split(&self, id: u64) -> bool {
        let on_screen = self
            .split
            .as_ref()
            .is_some_and(|s| s.others.contains(&id) || self.active().is_some_and(|t| t.id == id));
        on_screen
            || self
                .parked
                .values()
                .any(|(s, focus)| *focus == id || s.others.contains(&id))
    }

    /// The tab to show for the environment at `env`: the one it showed last,
    /// else its first.
    pub fn front_of(&self, env: &Path) -> Option<usize> {
        self.front
            .get(env)
            .and_then(|id| self.position(*id))
            .filter(|i| self.tabs[*i].is_in(env))
            .or_else(|| self.find_in(env, |_| true))
    }

    /// Adds a tab after the last one of its environment (a view: after the last
    /// view), or at the end when it is the first. Returns its index.
    pub fn add(&mut self, tab: Tab) -> usize {
        let at = self
            .tabs
            .iter()
            .rposition(|t| t.env == tab.env)
            .map_or(self.tabs.len(), |i| i + 1);
        if !self.tabs.is_empty() && at <= self.active_tab {
            self.active_tab += 1;
        }
        self.tabs.insert(at, tab);
        at
    }

    /// Takes the tab at `index` out. Another active tab stays active. In place of
    /// a closed active tab comes its right neighbour, or the left one when only
    /// that one is of the same environment or nothing is to the right.
    pub fn remove(&mut self, index: usize) -> Option<Tab> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        if self.active_tab > index {
            self.active_tab -= 1;
        } else if self.active_tab == index && index > 0 {
            let same = |i: usize| self.tabs.get(i).is_some_and(|t| t.env == tab.env);
            if index >= self.tabs.len() || (!same(index) && same(index - 1)) {
                self.active_tab = index - 1;
            }
        }
        Some(tab)
    }

    /// Takes out every tab `gone` picks, keeping the active tab when it stays.
    pub fn remove_where(&mut self, gone: impl Fn(&Tab) -> bool) -> Vec<Tab> {
        let active_id = self.active().map(|t| t.id);
        let (removed, kept) = std::mem::take(&mut self.tabs)
            .into_iter()
            .partition(|t| gone(t));
        self.tabs = kept;
        self.active_tab = active_id
            .and_then(|id| self.position(id))
            .unwrap_or(self.active_tab)
            .min(self.tabs.len().saturating_sub(1));
        self.front
            .retain(|_, id| self.tabs.iter().any(|t| t.id == *id));
        removed
    }

    /// Back/forward assume the last history entry is the visible tab; tabs restored
    /// or opened without going through the shell start the history here.
    pub fn seed_tab_history(&mut self) {
        let Some(id) = self.active().map(|t| t.id) else {
            return;
        };
        if self.tab_back.last() != Some(&id) {
            self.tab_back.push(id);
        }
    }

    /// Indices of the tabs in the panes that are not focused, in screen order,
    /// while the split is on screen. They may work in another environment
    /// than the focused pane's: `bring_split` puts the split aside when a tab
    /// in none of its panes comes on screen.
    pub fn split_others(&self) -> Vec<usize> {
        let Some(split) = &self.split else {
            return Vec::new();
        };
        split
            .others
            .iter()
            .filter_map(|id| self.position(*id))
            .filter(|i| *i != self.active_tab)
            .collect()
    }

    /// The same, the pane nearest the focused one first.
    pub fn split_others_near(&self) -> Vec<usize> {
        let Some(split) = &self.split else {
            return Vec::new();
        };
        let slots = split.slots();
        split
            .near()
            .into_iter()
            .filter_map(|p| self.position(slots[p]?))
            .filter(|i| *i != self.active_tab)
            .collect()
    }

    /// Index of the tab in the pane nearest the focused one, when the split
    /// is still meaningful.
    pub fn split_other(&self) -> Option<usize> {
        self.split_others_near().first().copied()
    }

    /// The tabs on screen by index, in screen order, each with its share of
    /// the room: the panes of the split, or the active tab alone.
    pub fn panes(&self) -> Vec<(usize, f32)> {
        let alone = vec![(self.active_tab, 1.)];
        let (Some(split), Some(active)) = (&self.split, self.active().map(|t| t.id)) else {
            return alone;
        };
        let panes: Vec<(usize, f32)> = split
            .slots()
            .into_iter()
            .zip(split.shares.iter().copied())
            .filter_map(|(slot, share)| match slot {
                None => Some((self.active_tab, share)),
                Some(id) if id != active => Some((self.position(id)?, share)),
                Some(_) => None,
            })
            .collect();
        let total: f32 = panes.iter().map(|(_, s)| s).sum();
        if panes.len() < 2 || total <= 0. {
            return alone;
        }
        panes.into_iter().map(|(i, s)| (i, s / total)).collect()
    }

    /// Makes `split` the one of the environment `env`, which came on screen
    /// after the tab `prev` was active: the split of the environment that left
    /// is put aside, and the one `env` had comes back. Arriving on the tab of
    /// one of its other panes swaps the panes' roles, as selecting that tab does.
    pub fn bring_split(&mut self, env: &Path, prev: Option<u64>) {
        let active = self.active().map(|t| t.id);
        let shows = |split: &Split| active.is_some_and(|a| split.others.contains(&a));
        match self.split_env.take() {
            Some(old) if old == env => {
                self.split_env = Some(old);
                return;
            }
            // The focus went to another pane, whose tab works in `env`: the
            // split stays on screen and is now this environment's.
            Some(_) if self.split.as_ref().is_some_and(shows) => {
                self.split_env = Some(env.to_path_buf());
                return;
            }
            Some(old) => {
                if let Some(split) = self.split.take() {
                    let fits = |id: &u64| {
                        !split.others.contains(id)
                            && self.position(*id).is_some_and(|i| {
                                self.tabs[i].env.as_deref().is_none_or(|e| e == old)
                            })
                    };
                    let focus = prev
                        .filter(&fits)
                        .or_else(|| self.front.get(&old).copied().filter(&fits));
                    if let Some(focus) = focus {
                        self.parked.insert(old, (split, focus));
                    }
                }
            }
            // The first environment on screen: a split made so far is its own.
            None if self.split.is_some() => {
                self.split_env = Some(env.to_path_buf());
                return;
            }
            // No split on screen (the environment that had one is gone): the
            // one this environment put aside comes back below.
            None => {}
        }
        self.split_env = Some(env.to_path_buf());
        // A split across environments is put aside under the one of its
        // focused pane. The one `env` put aside goes first when it holds the
        // tab that came on screen; then one whose other panes hold it (a tab
        // can be in two); else the one `env` put aside, whatever it holds.
        let arrived = active.filter(|_| {
            self.active()
                .is_some_and(|t| t.env.as_deref().is_none_or(|e| e == env))
        });
        let holds =
            |(split, focus): &(Split, u64), a: u64| split.others.contains(&a) || a == *focus;
        let own = self.parked.get(env);
        let key = if own.zip(arrived).is_some_and(|(p, a)| holds(p, a)) {
            Some(env.to_path_buf())
        } else {
            self.parked
                .iter()
                .find(|(_, (split, _))| arrived.is_some_and(|a| split.others.contains(&a)))
                .map(|(k, _)| k.clone())
                .or_else(|| own.map(|_| env.to_path_buf()))
        };
        let Some((mut split, focus)) = key.and_then(|k| self.parked.remove(&k)) else {
            return;
        };
        if let Some(pane) = active.and_then(|a| split.pane_of(a)) {
            if self.position(focus).is_none() {
                return;
            }
            split.focus_pane(pane, focus);
        }
        if split.retain(|id| self.position(id).is_some()) {
            self.split = Some(split);
        }
    }

    /// Shows the tab `id` in the pane at `pane` (screen order; without a
    /// split, 0 for the first half and 1 for the second), splitting with
    /// `companion` when only one pane shows. A tab on screen trades places with
    /// the one in the pane it is dropped on; another tab takes over that pane
    /// and the focus. Any tab can go in any pane, whatever its environment.
    /// False when nothing moved.
    pub fn place_tab(
        &mut self,
        id: u64,
        pane: usize,
        companion: impl FnOnce(&mut Self) -> usize,
    ) -> bool {
        let Some(index) = self.position(id) else {
            return false;
        };
        let Some(active_id) = self.active().map(|t| t.id) else {
            return false;
        };
        if !self.split_others().is_empty()
            && let Some(split) = self.split.as_mut()
        {
            if pane >= split.pane_count() {
                return false;
            }
            let from = if id == active_id {
                Some(split.focus)
            } else {
                split.pane_of(id)
            };
            match from {
                Some(from) if from == pane => return false,
                Some(from) => split.swap_panes(from, pane),
                None => {
                    split.focus_pane(pane, active_id);
                    self.active_tab = index;
                }
            }
            self.claim_split();
            return true;
        }
        let first_share = self.split.as_ref().map_or(0.5, |s| s.shares[0]);
        let other = if index == self.active_tab {
            companion(self)
        } else {
            self.active_tab
        };
        let other_id = self.tabs[other].id;
        // The companion may have been added before the dropped tab.
        self.active_tab = self.position(id).unwrap_or(index);
        self.split = Some(Split::pair(
            other_id,
            SplitDir::Right,
            pane == 0,
            first_share,
        ));
        self.claim_split();
        true
    }

    /// Shows the tab `id` focused in the split on screen, which turns `dir`:
    /// in a new pane right after the focused one while there is room, else in
    /// place of the pane beside it. A tab already on screen only gets the
    /// focus. False when no split is on screen.
    pub fn open_pane(&mut self, id: u64, dir: SplitDir) -> bool {
        if self.split_others().is_empty() {
            return false;
        }
        let (Some(index), Some(active_id)) = (self.position(id), self.active().map(|t| t.id))
        else {
            return false;
        };
        let Some(split) = self.split.as_mut() else {
            return false;
        };
        split.dir = dir;
        if id != active_id {
            match split.pane_of(id) {
                Some(pane) => split.focus_pane(pane, active_id),
                None if split.pane_count() < MAX_PANES => {
                    split.add_after_focus(active_id);
                }
                None => {
                    let beside = split.beside();
                    split.focus_pane(beside, active_id);
                }
            }
            self.active_tab = index;
        }
        self.claim_split();
        true
    }

    /// Puts the tab `id` beside the active tab without moving the focus: in
    /// a new split, or in place of the pane next to the focused one. False
    /// when it is the active tab or no tab.
    pub fn show_beside(&mut self, id: u64) -> bool {
        if self.position(id).is_none() || self.active().is_none_or(|t| t.id == id) {
            return false;
        }
        if !self.split_others().is_empty()
            && let Some(split) = self.split.as_mut()
        {
            if split.pane_of(id).is_none() {
                let beside = split.beside();
                split.set_pane(beside, id);
            }
            return true;
        }
        let (dir, focus_first, first_share) = self
            .split
            .as_ref()
            .map_or((SplitDir::Right, true, 0.5), |s| {
                (s.dir, s.focus_first(), s.shares[0])
            });
        self.split = Some(Split::pair(id, dir, focus_first, first_share));
        true
    }

    /// The split on screen was just made around the active tab: it belongs to
    /// that tab's environment, which comes on screen with it. A view keeps
    /// the current owner.
    pub fn claim_split(&mut self) {
        if let Some(env) = self.active().and_then(|t| t.env.clone()) {
            self.split_env = Some(env);
        }
    }

    /// Keeps the split consistent after `active_tab` changed from the tab `prev`:
    /// activating the tab of another pane swaps the two panes' roles, a pane
    /// whose tab went closes, and so does the focused pane when its tab went
    /// and another pane's tab took its place. One pane left ends the split.
    pub fn settle_split(&mut self, prev: Option<u64>) {
        let Some(mut split) = self.split.take() else {
            return;
        };
        let active = self.active().map(|t| t.id);
        let exists = |id: u64| self.tabs.iter().any(|t| t.id == id);
        let mut open = split.retain(exists);
        if open && let Some(pane) = active.and_then(|a| split.pane_of(a)) {
            match prev.filter(|p| Some(*p) != active && exists(*p) && split.pane_of(*p).is_none()) {
                Some(p) => split.focus_pane(pane, p),
                None => open = split.close_focused(pane),
            }
        }
        if open {
            self.split = Some(split);
        }
    }

    /// The focused pane's tab closed and `here`, its environment, has no tab
    /// left: that pane closes and the nearest other pane's tab shows in its
    /// place, also when it works in another environment. With two panes the
    /// split is over. Its index, or `None` when there is no such tab.
    pub fn unsplit_to_other(&mut self, here: &Path) -> Option<usize> {
        if self.find_in(here, |_| true).is_some() {
            return None;
        }
        let split = self.split.as_mut()?;
        let slots = split.slots();
        let (pane, i) = split
            .near()
            .into_iter()
            .find_map(|p| Some((p, self.tabs.iter().position(|t| Some(t.id) == slots[p])?)))?;
        if split.close_focused(pane) {
            if let Some(env) = self.tabs[i].env.clone() {
                self.split_env = Some(env);
            }
        } else {
            self.split = None;
        }
        Some(i)
    }

    /// Remembers a closed tab for Reopen closed tab; the oldest go past a limit.
    pub fn remember_closed(&mut self, index: usize, kind: TabKind, env: Option<PathBuf>) {
        const KEEP: usize = 25;
        self.closed_tabs.push(ClosedTab { index, kind, env });
        let excess = self.closed_tabs.len().saturating_sub(KEEP);
        self.closed_tabs.drain(..excess);
    }

    /// Takes out the tabs at the indices `close` picks, keeping `anchor` and the
    /// active tab when it stays. Returns the closed tabs with their old indices.
    /// The panes whose tab went close, and the split with them when one is left.
    pub fn remove_tabs(
        &mut self,
        anchor: usize,
        close: impl Fn(usize) -> bool,
    ) -> Vec<(usize, Tab)> {
        let active_id = self.tabs.get(self.active_tab).map(|t| t.id);
        let anchor_id = self.tabs.get(anchor).map(|t| t.id);
        let mut closed = Vec::new();
        for (i, tab) in std::mem::take(&mut self.tabs).into_iter().enumerate() {
            if i != anchor && close(i) {
                closed.push((i, tab));
            } else {
                self.tabs.push(tab);
            }
        }
        let at = |id: Option<u64>| self.tabs.iter().position(|t| Some(t.id) == id);
        self.active_tab = at(active_id).or(at(anchor_id)).unwrap_or(0);
        let tabs = &self.tabs;
        if let Some(split) = self.split.as_mut()
            && !split.retain(|id| tabs.iter().any(|t| t.id == id))
        {
            self.split = None;
        }
        closed
    }

    /// Moves the tab at `from` to `to` (clamped), keeping the same tab active.
    /// False when nothing moved.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        let len = self.tabs.len();
        let to = to.min(len.saturating_sub(1));
        if from >= len || from == to {
            return false;
        }
        let active_id = self.tabs[self.active_tab.min(len - 1)].id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active_tab = self
            .tabs
            .iter()
            .position(|t| t.id == active_id)
            .unwrap_or(0);
        true
    }

    /// The tabs the title bar holds, by index, as `bar` asks. With pinned
    /// tabs, a session's tab shows when pinned, or while it is the one on
    /// screen; other tabs (pages, files, views) show as always. For one
    /// project, the tabs `in_project` picks and the views. The active tab
    /// always shows.
    pub fn shown(
        &self,
        bar: crate::tab_layout::BarShows,
        in_project: impl Fn(&Tab) -> bool,
    ) -> Vec<usize> {
        use crate::tab_layout::BarShows;
        (0..self.tabs.len())
            .filter(|&i| {
                let t = &self.tabs[i];
                i == self.active_tab
                    || match bar {
                        BarShows::AllOpen => true,
                        BarShows::Project => t.env.is_none() || in_project(t),
                        BarShows::Pinned => t.pinned || t.session_id().is_none(),
                    }
            })
            .collect()
    }

    /// Session tabs that are neither pinned nor on screen (`keep` are the
    /// other panes'): with pinned tabs they show nowhere, so they close.
    pub fn strays(&self, keep: &[u64]) -> Vec<u64> {
        let active = self.active().map(|t| t.id);
        self.tabs
            .iter()
            .filter(|t| t.session_id().is_some() && !t.pinned)
            .map(|t| t.id)
            .filter(|id| Some(*id) != active && !keep.contains(id))
            .collect()
    }

    /// With nothing pinned, the session on screen pins itself, so a bar of
    /// pinned tabs never sits empty. True when it did.
    pub fn pin_lone(&mut self) -> bool {
        if self.tabs.iter().any(|t| t.pinned) {
            return false;
        }
        match self.tabs.get_mut(self.active_tab) {
            Some(t) if t.session_id().is_some() => {
                t.pinned = true;
                true
            }
            _ => false,
        }
    }

    /// Moves the tab `id` into the gap before the tab at `gap` (`tabs.len()`
    /// for after the last), where a dragged tab was dropped. False when it
    /// lands where it was.
    pub fn move_to_gap(&mut self, id: u64, gap: usize) -> bool {
        self.position(id)
            .and_then(|from| Some((from, drop_index(from, gap)?)))
            .is_some_and(|(from, to)| self.move_tab(from, to))
    }
}

/// Where a tab taken from `from` ends up when dropped in the gap before the
/// tab at `gap`: the tabs after it shift left once it is out. `None` for
/// the two gaps beside it, which leave it where it is.
pub fn drop_index(from: usize, gap: usize) -> Option<usize> {
    let to = if gap > from { gap - 1 } else { gap };
    (to != from).then_some(to)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GitOp {
    Push,
    Pull,
    PullRequest,
    /// Staging, unstaging or discarding a whole section of the Changes list.
    Stage,
}

impl Environment {
    pub fn new(path: PathBuf, branch: Option<String>, is_checkout: bool) -> Self {
        let mut env = Self {
            name: SharedString::default(),
            branch: SharedString::default(),
            explorer: Explorer::new(path.clone()),
            path,
            is_checkout,
            placeholder: None,
            follow_branch: false,
            sessions: Vec::new(),
            terminals: Vec::new(),
            active_terminal: 0,
            terminals_opened: 0,
            changes: Vec::new(),
            agent: default_agent(),
            draft_settings: Vec::new(),
            focus: None,
            claude_settings: Vec::new(),
            opencode_settings: Vec::new(),
            codex_settings: Vec::new(),
            devin_settings: Vec::new(),
            cursor_settings: Vec::new(),
            antigravity_settings: Vec::new(),
            workers_ai_settings: Vec::new(),
            sync: git::Sync::default(),
            pr: None,
            pr_checked: None,
            git_busy: None,
            git_error: None,
            status_error: None,
            used: unix_now(),
            remote: None,
        };
        env.set_branch(branch);
        env
    }

    /// The branch still has the dialog's random name, so the first prompt may rename it.
    pub fn awaits_name(&self) -> bool {
        self.placeholder.as_deref() == Some(self.branch.as_ref())
    }

    /// Shows the environment by its branch from now on, and relabels it.
    pub fn follow_branch(&mut self) {
        self.follow_branch = true;
        self.name = self.branch.clone();
    }

    pub fn set_branch(&mut self, branch: Option<String>) {
        // l10n: what Git calls no branch; code matches on it
        let branch: SharedString = branch.unwrap_or_else(|| "detached HEAD".into()).into();
        self.name = if self.is_checkout || self.follow_branch {
            branch.clone()
        } else {
            dir_name(&self.path).into()
        };
        self.branch = branch;
    }

    /// A folder outside any repository has no branch, detached or not: `branch`
    /// stays empty and the folder's name labels it.
    pub fn set_no_branch(&mut self) {
        self.branch = SharedString::default();
        self.name = dir_name(&self.path).into();
    }

    /// The branch checked out here: None on a detached HEAD and outside a
    /// repository.
    pub fn checked_out(&self) -> Option<&str> {
        // l10n: what Git calls no branch; code matches on it
        Some(self.branch.as_ref()).filter(|b| !b.is_empty() && *b != "detached HEAD")
    }

    pub fn session_index(&self, id: &str) -> Option<usize> {
        self.sessions.iter().position(|s| s.id.as_ref() == id)
    }

    /// Every session here is archived (`Session::settled`), so the sidebar
    /// leaves it out. A worktree with no session yet is not.
    pub fn archived(&self) -> bool {
        !self.sessions.is_empty() && self.sessions.iter().all(|s| s.settled)
    }

    /// The most urgent state of any session, for the sidebar dot.
    pub fn aggregate_status(&self) -> Status {
        let any = |st: Status| self.sessions.iter().any(|s| s.shown_status() == st);
        if any(Status::NeedsInput) {
            Status::NeedsInput
        } else if any(Status::Working) {
            Status::Working
        } else if any(Status::Error) {
            // With one thread per worktree, a failed thread is the row's state.
            Status::Error
        } else {
            Status::Idle
        }
    }

    /// When it was last opened or one of its sessions last moved.
    pub fn last_used(&self) -> u64 {
        self.sessions
            .iter()
            .map(|s| s.updated)
            .fold(self.used, u64::max)
    }

    pub fn diff_totals(&self) -> (u32, u32) {
        self.changes
            .iter()
            .fold((0, 0), |(a, r), c| (a + c.added, r + c.removed))
    }
}

pub struct Project {
    pub path: PathBuf,
    pub name: SharedString,
    pub kind: ProjectKind,
    pub logo: u32,
    /// The project's 8×8 pixel-art icon (`ui::project_icon`), drawn in `logo`.
    /// Shown when it has no image (`Project::icon_file`), or the image fails.
    pub icon: u64,
    /// An image picked as its icon, copied into `paths::PROJECT_ICONS`.
    pub icon_image: Option<PathBuf>,
    /// The pixel art was chosen over the favicon its folder has.
    pub icon_pixel: bool,
    /// A favicon in its folder (`find_favicon`), looked up when it loads.
    pub favicon: Option<PathBuf>,
    pub environments: Vec<Environment>,
    pub active_env: usize,
    /// Shell command run in a terminal when a new environment is created.
    pub setup: Option<String>,
    /// Shell command run after agent turns that edit files; failures go back to the agent.
    pub check: Option<String>,
    /// The user doesn't want arakun to suggest a check here.
    pub check_declined: bool,
    /// Its agents run in a sandbox (`agent::sandbox`).
    pub sandbox: bool,
    /// Variables its agents get even though they look like secrets.
    pub pass_env: Vec<String>,
    /// Secrets saved for its agents: names and keyring ids, no values.
    pub secrets: Vec<crate::agent::saved_secret::Saved>,
    /// The branch new environments start from; None for origin's default branch.
    pub base: Option<String>,
    /// Scratch notes, shown by the Notes tab.
    pub notes: Vec<String>,
    pub automations: Vec<Automation>,
    /// The order the user dragged its sessions into in the sidebar's tree
    /// (`tab_layout::Sort::Manual`), by id. A session not in it goes first.
    pub session_order: Vec<SharedString>,
    /// The order of its sessions in the sidebar's tree when it has one of its
    /// own (the tree menu's Applies to); `None` follows the order for every
    /// project.
    pub sort: Option<crate::tab_layout::Sort>,
    /// Its finished sessions show under the "N done" line in the sidebar's
    /// tree, instead of folded into it.
    pub done_open: bool,
    /// CoderSpace project (`rp<id>`) this project works on; set the first time
    /// one of its tasks starts a session here.
    #[cfg(feature = "coderlabs")]
    pub coderspace: Option<String>,
}

/// What a project's folder is to Arakun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    /// A git repository: environments are its worktrees.
    #[default]
    Repo,
    /// A plain folder for work that is not code. Git is never asked about it,
    /// even when it sits inside a repository, and all its sessions run in it.
    Space,
}

impl Project {
    /// The image its icon shows, if any: the one picked, else its favicon
    /// unless the pixel art was chosen over it.
    pub fn icon_file(&self) -> Option<&Path> {
        self.icon_image
            .as_deref()
            .or(self.favicon.as_deref().filter(|_| !self.icon_pixel))
    }

    /// Only on servers: nothing of it is on this machine.
    pub fn is_space(&self) -> bool {
        self.kind == ProjectKind::Space
    }

    /// Whether a new session in `env` waits for a worktree of its own: one
    /// session per worktree in a repository, never a worktree in a space.
    /// The focus of the next session started in `env`: the one picked there,
    /// else Talk in a space and Code in a repository.
    pub fn next_focus(&self, env: &Environment) -> crate::agent::Focus {
        use crate::agent::Focus;
        env.focus.unwrap_or(if self.is_space() {
            Focus::Talk
        } else {
            Focus::Code
        })
    }

    pub fn new_session_needs_worktree(&self, env: &Environment) -> bool {
        !self.is_space() && (env.is_checkout || !env.sessions.is_empty())
    }

    pub fn is_remote(&self) -> bool {
        Remote::is_path(&self.path)
    }

    pub fn env_index(&self, path: &Path) -> Option<usize> {
        self.environments.iter().position(|e| e.path == path)
    }

    /// Brings the environment list in line with `git worktree list`, keeping the
    /// state (tabs, terminals) of worktrees that still exist.
    pub fn sync_worktrees(&mut self, trees: Vec<git::Worktree>) {
        let active = self
            .environments
            .get(self.active_env)
            .map(|e| e.path.clone());
        let mut old = std::mem::take(&mut self.environments);
        for tree in trees {
            let env = match old.iter().position(|e| e.path == tree.path) {
                Some(i) => {
                    let mut env = old.remove(i);
                    env.is_checkout = tree.is_main;
                    env.set_branch(tree.branch);
                    env
                }
                None => Environment::new(tree.path, tree.branch, tree.is_main),
            };
            self.environments.push(env);
        }
        // A server's folders are no worktrees here: git does not list them.
        self.environments
            .extend(old.into_iter().filter(|e| e.remote.is_some()));
        self.active_env = active
            .and_then(|p| self.env_index(&p))
            .unwrap_or(0)
            .min(self.environments.len().saturating_sub(1));
    }
}

/// The folder of the built-in Chats space (`Shell::new_chat`).
pub fn chats_root() -> PathBuf {
    crate::paths::store(crate::paths::CHATS)
}

/// A project's name in the sidebar: its folder's, except for the built-in Chats space.
pub fn project_name(path: &Path) -> SharedString {
    if path == chats_root() {
        crate::t!("space-chats")
    } else {
        dir_name(path).into()
    }
}

pub fn dir_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// `/home/me/x` → `~/x`.
pub fn pretty_path(path: &Path) -> String {
    let home = home();
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

pub fn home() -> PathBuf {
    crate::platform::home()
}

/// Logo colors for new projects, picked from the path so a project
/// keeps its look if it is removed and added again.
pub const LOGO_COLORS: [u32; 8] = {
    let c = crate::theme::CATEGORY;
    [c[7], c[0], c[2], c[6], c[3], c[1], c[5], c[4]]
};

/// The colors projects were given before `LOGO_COLORS`, index for index, so a
/// saved project keeps its hue in the new palette.
const OLD_LOGO_COLORS: [u32; 8] = [
    0xe8c547, 0x38bdf8, 0x4ade80, 0xf472b6, 0xa78bfa, 0xfb923c, 0x2dd4bf, 0xf87171,
];

/// A saved logo color, moved to the current palette if it is an old one.
pub fn current_logo(logo: u32) -> u32 {
    OLD_LOGO_COLORS
        .iter()
        .position(|&c| c == logo)
        .map_or(logo, |i| LOGO_COLORS[i])
}

fn path_hash(path: &Path) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.as_os_str().as_encoded_bytes() {
        h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// A new project's logo color and icon, from its path.
pub fn logo_for(path: &Path) -> (u32, u64) {
    let h = path_hash(path);
    (LOGO_COLORS[(h % 8) as usize], icon_from_seed(h))
}

/// Folders a web project keeps its favicon in, most likely first.
const FAVICON_DIRS: &[&str] = &[
    "",
    "public",
    "static",
    "app",
    "src/app",
    "assets",
    "src/assets",
    "web",
    "web/public",
    "site",
    "docs",
    "www",
    "frontend/public",
    "client/public",
];

/// Names a favicon goes by, best first: a vector draws sharp at any size.
const FAVICON_NAMES: &[&str] = &[
    "favicon.svg",
    "icon.svg",
    "favicon.png",
    "icon.png",
    "apple-touch-icon.png",
    "favicon.ico",
];

/// The favicon in a project's folder, if a well-known path has one. It only
/// asks whether files exist, so it is cheap enough to run on load.
pub fn find_favicon(dir: &Path) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = FAVICON_DIRS
        .iter()
        .map(|d| dir.join(d))
        .filter(|d| d.is_dir())
        .collect();
    FAVICON_NAMES
        .iter()
        .find_map(|name| dirs.iter().map(|d| d.join(name)).find(|p| p.is_file()))
}

/// Images that can be picked as a project's icon.
pub const ICON_IMAGE_EXTENSIONS: &[&str] = &["png", "svg", "ico", "jpg", "jpeg", "gif", "webp"];

/// Copies a picked image into `dir` under a name from its bytes, so the icon
/// survives the original moving, and the same image is stored once.
pub fn store_icon_image(from: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    let ext = from
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| ICON_IMAGE_EXTENSIONS.contains(&e.as_str()))
        .ok_or(std::io::ErrorKind::InvalidInput)?;
    let bytes = std::fs::read(from)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&bytes, &mut h);
    let to = dir.join(format!("{:016x}.{ext}", std::hash::Hasher::finish(&h)));
    std::fs::create_dir_all(dir)?;
    std::fs::write(&to, bytes)?;
    Ok(to)
}

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

/// A mirrored 8×8 sprite, the same for the same seed. Pixels near the middle
/// are likelier lit, and drafts that are too sparse, too full or in pieces
/// are thrown away, so it reads as one shape and not as noise.
pub fn icon_from_seed(seed: u64) -> u64 {
    // How likely each column of the left half is lit, outer column first.
    const COLUMN: [u64; 4] = [30, 50, 62, 72];
    let mut state = seed;
    loop {
        let mut bits = 0u64;
        for y in 0..8 {
            let r = splitmix(&mut state);
            for (x, &column) in COLUMN.iter().enumerate() {
                let mut chance = column;
                if y == 0 || y == 7 {
                    chance -= 15;
                }
                if (r >> (x * 8)) & 0xff < chance * 256 / 100 {
                    bits |= 1 << (y * 8 + x);
                    bits |= 1 << (y * 8 + 7 - x);
                }
            }
        }
        if icon_reads_well(bits) {
            return bits;
        }
    }
}

fn icon_reads_well(bits: u64) -> bool {
    let lit = bits.count_ones();
    let rows = (0..8).filter(|y| (bits >> (y * 8)) & 0xff != 0).count();
    (20..=40).contains(&lit) && rows >= 6 && icon_in_one_piece(bits)
}

/// Every lit pixel reaches every other through lit neighbors, diagonals too.
fn icon_in_one_piece(bits: u64) -> bool {
    if bits == 0 {
        return true;
    }
    let mut seen = bits.isolate_lowest_one();
    let mut stack = vec![seen.trailing_zeros()];
    while let Some(i) = stack.pop() {
        let (x, y) = ((i % 8) as i32, (i / 8) as i32);
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            if !(0..8).contains(&nx) || !(0..8).contains(&ny) {
                continue;
            }
            let bit = 1u64 << (ny * 8 + nx);
            if bits & bit != 0 && seen & bit == 0 {
                seen |= bit;
                stack.push((ny * 8 + nx) as u32);
            }
        }
    }
    seen == bits
}

/// `icon`, or a new one if another project already has it.
pub fn unique_icon(icon: u64, taken: impl Fn(u64) -> bool) -> u64 {
    let mut seed = icon;
    let mut icon = icon;
    while taken(icon) {
        seed = seed.wrapping_add(1);
        icon = icon_from_seed(seed);
    }
    icon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_gives_each_new_session_a_worktree() {
        let p = crate::state::new_project(Path::new("/tmp/arakun-repo"));
        let mut worktree = Environment::new("/tmp/arakun-repo-2".into(), None, false);
        assert!(p.new_session_needs_worktree(&p.environments[0]));
        assert!(!p.new_session_needs_worktree(&worktree));
        worktree
            .sessions
            .push(Session::new("a".into(), "A".into(), AgentKind::Claude));
        assert!(p.new_session_needs_worktree(&worktree));
    }

    #[test]
    fn a_spaces_sessions_are_talks_unless_another_focus_is_picked() {
        use crate::agent::Focus;
        let repo = crate::state::new_project(Path::new("/tmp/arakun-repo"));
        let mut space = crate::state::new_space(Path::new("/tmp/arakun-space"));
        assert_eq!(repo.next_focus(&repo.environments[0]), Focus::Code);
        assert_eq!(space.next_focus(&space.environments[0]), Focus::Talk);
        space.environments[0].focus = Some(Focus::Research);
        assert_eq!(space.next_focus(&space.environments[0]), Focus::Research);
    }

    #[test]
    fn a_space_starts_every_session_in_its_folder() {
        let mut space = crate::state::new_space(Path::new("/tmp/arakun-space"));
        space.environments[0].sessions.push(Session::new(
            "a".into(),
            "A".into(),
            AgentKind::Claude,
        ));
        assert!(!space.new_session_needs_worktree(&space.environments[0]));
    }

    #[test]
    fn a_linear_mark_is_one_short_line() {
        assert_eq!(linear_mark("ENG-412").as_deref(), Some("ENG-412"));
        assert_eq!(linear_mark("  ENG-412\nsecond").as_deref(), Some("ENG-412"));
        assert_eq!(linear_mark(&"X".repeat(40)).unwrap().len(), 32);
        assert_eq!(linear_mark(&"é".repeat(40)).unwrap().chars().count(), 32);
        assert_eq!(linear_mark(""), None);
        assert_eq!(linear_mark(" \n"), None);
        assert_eq!(
            Session::new("s".into(), "t".into(), AgentKind::Claude).issue,
            None
        );
    }

    #[test]
    fn project_icons_are_mirrored_shapes_that_differ() {
        let mut seen = std::collections::HashSet::new();
        for n in 0..500 {
            let (_, icon) = logo_for(Path::new(&format!("/home/me/code/project-{n}")));
            assert!(icon_reads_well(icon));
            for y in 0..8 {
                let row = (icon >> (y * 8)) as u8;
                assert_eq!(row, row.reverse_bits(), "row {y} of {icon:#x} is mirrored");
            }
            seen.insert(icon);
        }
        assert!(seen.len() > 495, "only {} different icons", seen.len());
        assert_eq!(logo_for(Path::new("/a")), logo_for(Path::new("/a")));
    }

    /// An empty folder for one test, removed when it ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("arakun-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    #[test]
    fn the_favicon_is_found_best_name_first() {
        let dir = scratch("favicon");
        assert_eq!(find_favicon(dir.path()), None);
        std::fs::create_dir_all(dir.path().join("public")).unwrap();
        std::fs::write(dir.path().join("favicon.ico"), b"x").unwrap();
        assert_eq!(
            find_favicon(dir.path()),
            Some(dir.path().join("favicon.ico"))
        );
        std::fs::write(dir.path().join("public/favicon.svg"), b"x").unwrap();
        assert_eq!(
            find_favicon(dir.path()),
            Some(dir.path().join("public").join("favicon.svg"))
        );
    }

    #[test]
    fn a_picked_icon_image_is_copied_once() {
        let dir = scratch("icon-image");
        let from = dir.path().join("Logo.PNG");
        std::fs::write(&from, b"png").unwrap();
        let store = dir.path().join("icons");
        let a = store_icon_image(&from, &store).unwrap();
        let b = store_icon_image(&from, &store).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.extension().unwrap(), "png");
        assert_eq!(std::fs::read(&a).unwrap(), b"png");
        let text = dir.path().join("notes.txt");
        std::fs::write(&text, b"x").unwrap();
        assert!(store_icon_image(&text, &store).is_err());
    }

    #[test]
    fn a_taken_icon_is_drawn_again() {
        let first = icon_from_seed(1);
        let other = unique_icon(first, |i| i == first);
        assert_ne!(other, first);
        assert_eq!(unique_icon(first, |_| false), first);
    }

    #[test]
    fn old_logo_colors_move_to_the_palette() {
        assert_eq!(current_logo(0x38bdf8), crate::theme::CATEGORY[0]);
        assert_eq!(current_logo(0xf87171), crate::theme::CATEGORY[4]);
        assert_eq!(
            current_logo(crate::theme::CATEGORY[2]),
            crate::theme::CATEGORY[2]
        );
        let mut seen = LOGO_COLORS.to_vec();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 8, "every old color gets its own new one");
    }

    #[test]
    fn a_name_picked_by_hand_is_not_renamed() {
        let mut env = Environment::new(
            "/tmp/arakun-placeholder-test".into(),
            Some("env/brave-otter".into()),
            false,
        );
        env.placeholder = Some("env/brave-otter".into());
        assert!(env.awaits_name());
        // `git branch -m` in a terminal, to a name that also looks random, then a refresh.
        env.set_branch(Some("env/bright-fox".into()));
        assert!(!env.awaits_name());
    }

    #[test]
    fn a_folder_outside_a_repository_has_no_branch() {
        let mut env = Environment::new(Remote::env_path("s1", "/srv/notes"), None, false);
        // A repository's checkout with no branch is on a detached HEAD.
        assert_eq!(env.branch.as_ref(), "detached HEAD");
        assert_eq!(env.checked_out(), None);
        // A plain folder has none at all, and its name labels it.
        env.set_no_branch();
        assert_eq!(env.branch.as_ref(), "");
        assert_eq!(env.name.as_ref(), "notes");
        assert_eq!(env.checked_out(), None);
        env.set_branch(Some("main".into()));
        assert_eq!(env.checked_out(), Some("main"));
    }

    #[test]
    fn an_environment_is_archived_once_every_session_is() {
        let mut env = Environment::new("/tmp/arakun-archive-test".into(), None, false);
        // A worktree waiting for its first session stays in the list.
        assert!(!env.archived());
        env.sessions
            .push(Session::new("a".into(), "A".into(), AgentKind::Claude));
        env.sessions
            .push(Session::new("b".into(), "B".into(), AgentKind::Claude));
        env.sessions[0].settled = true;
        assert!(!env.archived());
        env.sessions[1].settled = true;
        assert!(env.archived());
    }

    const HERE: &str = "/tmp/arakun-test";

    fn env_with(kinds: Vec<TabKind>) -> TabStrip {
        TabStrip {
            tabs: kinds
                .into_iter()
                .map(|k| Tab::of(Path::new(HERE), "t", k))
                .collect(),
            ..Default::default()
        }
    }

    fn browser(url: &str) -> TabKind {
        TabKind::Browser {
            url: url.to_string().into(),
        }
    }

    #[test]
    fn activating_the_other_pane_swaps_roles() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        env.split = Some(Split::pair(ids[1], SplitDir::Right, true, 0.5));
        assert_eq!(env.split_other(), Some(1));

        env.active_tab = 1;
        env.settle_split(Some(ids[0]));
        let split = env.split.clone().unwrap();
        assert_eq!(split.others, [ids[0]]);
        assert!(
            !split.focus_first(),
            "the focused pane moved to the second slot"
        );
        assert_eq!(env.split_other(), Some(0));

        // Picking a third tab replaces the focused pane's content only.
        env.active_tab = 2;
        env.settle_split(Some(ids[1]));
        assert_eq!(env.split.clone().unwrap().others, [ids[0]]);
        assert_eq!(env.split_other(), Some(0));
    }

    #[test]
    fn swapping_moves_each_pane_with_its_size() {
        let mut split = Split::pair(7, SplitDir::Right, true, 0.3);
        split.swap();
        assert!(!split.focus_first(), "the focused tab is now on the right");
        assert_eq!(split.others, [7], "the panes keep their tabs");
        assert!(
            (split.shares[0] - 0.7).abs() < 1e-6,
            "the left pane now has the right one's width"
        );
        split.swap();
        assert!(split.focus_first());
        assert!((split.shares[0] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn dropping_tabs_on_panes() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        let no_companion = |_: &mut TabStrip| -> usize { unreachable!() };
        // Not split: b dropped on the right opens beside the active a.
        assert!(env.place_tab(ids[1], 1, no_companion));
        assert_eq!(panes(&env), (ids[0], ids[1]));
        // Dropping a shown tab on its own side does nothing; on the other side, they swap.
        assert!(!env.place_tab(ids[1], 1, no_companion));
        assert!(env.place_tab(ids[1], 0, no_companion));
        assert_eq!(panes(&env), (ids[1], ids[0]));
        // A third tab takes over the pane it lands on, either side.
        assert!(env.place_tab(ids[2], 1, no_companion));
        assert_eq!(panes(&env), (ids[1], ids[2]));
        assert!(env.place_tab(ids[0], 0, no_companion));
        assert_eq!(panes(&env), (ids[0], ids[2]));
        assert_eq!(
            env.tabs[env.active_tab].id, ids[0],
            "the dropped tab gets the focus"
        );
    }

    #[test]
    fn dropping_the_only_shown_tab_pairs_it_with_a_companion() {
        let mut env = env_with(vec![browser("a"), browser("b")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        assert!(env.place_tab(ids[0], 1, |_| 1));
        let split = env.split.clone().unwrap();
        assert_eq!(
            (
                env.tabs[env.active_tab].id,
                split.others[0],
                split.focus_first()
            ),
            (ids[0], ids[1], false)
        );
    }

    #[test]
    fn split_closes_when_its_other_tab_goes_away() {
        let mut env = env_with(vec![browser("a"), browser("b")]);
        let other = env.tabs[1].id;
        env.split = Some(Split::pair(other, SplitDir::Down, true, 0.3));
        env.tabs.remove(1);
        assert_eq!(env.split_other(), None);
        env.settle_split(None);
        assert!(env.split.is_none());
    }

    #[test]
    fn landing_on_the_other_tab_without_a_previous_one_unsplits() {
        let mut env = env_with(vec![browser("a"), browser("b")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        env.split = Some(Split::pair(ids[1], SplitDir::Right, true, 0.5));
        // The active tab was closed, and its neighbour is the other pane's tab.
        env.tabs.remove(0);
        env.active_tab = 0;
        env.settle_split(Some(ids[0]));
        assert!(env.split.is_none());
    }

    fn titles(env: &TabStrip) -> Vec<String> {
        env.tabs.iter().map(|t| name(&t.kind)).collect()
    }

    fn name(kind: &TabKind) -> String {
        match kind {
            TabKind::Browser { url } => url.to_string(),
            _ => String::new(),
        }
    }

    #[test]
    fn moving_a_tab_keeps_the_same_one_active() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c")]);
        env.active_tab = 1;
        assert!(env.move_tab(0, 2));
        assert_eq!(titles(&env), ["b", "c", "a"]);
        assert_eq!(env.active_tab, 0);
        // Past the end lands last; the same place does nothing.
        assert!(env.move_tab(0, 9));
        assert_eq!(titles(&env), ["c", "a", "b"]);
        assert!(!env.move_tab(2, 2));
        assert!(!env.move_tab(5, 0));
    }

    fn session(id: &str) -> Tab {
        Tab::of(
            Path::new("/p"),
            id.to_string(),
            TabKind::Session {
                agent: AgentKind::Droid,
                id: id.to_string().into(),
            },
        )
    }

    #[test]
    fn a_pinned_bar_shows_pins_the_open_tab_and_the_rest() {
        use crate::tab_layout::BarShows;
        let mut a = session("a");
        a.pinned = true;
        let other = Tab::of(Path::new("/elsewhere"), "page", browser("page"));
        let mut env = TabStrip {
            tabs: vec![a, session("b"), session("c"), other],
            ..Default::default()
        };
        env.active_tab = 2;
        assert_eq!(env.shown(BarShows::Pinned, |_| true), [0, 2, 3]);
        assert_eq!(env.shown(BarShows::AllOpen, |_| true), [0, 1, 2, 3]);
        let here = |t: &Tab| t.is_in(Path::new("/p"));
        assert_eq!(env.shown(BarShows::Project, here), [0, 1, 2]);
        // b shows nowhere: it closes. The other pane's tab stays.
        assert_eq!(env.strays(&[]), [env.tabs[1].id]);
        assert!(env.strays(&[env.tabs[1].id]).is_empty());
    }

    #[test]
    fn the_first_session_pins_itself() {
        let mut env = TabStrip {
            tabs: vec![
                Tab::of(Path::new("/p"), "page", browser("page")),
                session("a"),
            ],
            ..Default::default()
        };
        env.active_tab = 0;
        assert!(!env.pin_lone(), "a page is not a session");
        env.active_tab = 1;
        assert!(env.pin_lone());
        assert!(env.tabs[1].pinned);
        env.tabs.push(session("b"));
        env.active_tab = 2;
        assert!(!env.pin_lone(), "something is pinned already");
    }

    #[test]
    fn a_tab_dropped_in_a_gap_lands_there() {
        // Gaps beside the tab itself move nothing.
        assert_eq!(drop_index(2, 2), None);
        assert_eq!(drop_index(2, 3), None);
        // Left of it: the gap's own index. Right of it: one less, as it leaves its place.
        assert_eq!(drop_index(2, 0), Some(0));
        assert_eq!(drop_index(0, 3), Some(2));
        assert_eq!(drop_index(0, 1), None);

        let mut env = env_with(vec![browser("a"), browser("b"), browser("c")]);
        env.active_tab = 0;
        let a = env.tabs[0].id;
        // After the last tab.
        assert!(env.move_to_gap(a, 3));
        assert_eq!(titles(&env), ["b", "c", "a"]);
        assert_eq!(env.active_tab, 2);
        assert!(!env.move_to_gap(a, 2));
        assert!(env.move_to_gap(a, 1));
        assert_eq!(titles(&env), ["b", "a", "c"]);
        assert!(!env.move_to_gap(999, 0));
    }

    #[test]
    fn closing_tabs_to_the_right_keeps_the_anchor_active() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c"), browser("d")]);
        env.active_tab = 3;
        let other = env.tabs[2].id;
        env.split = Some(Split::pair(other, SplitDir::Right, true, 0.5));
        let closed = env.remove_tabs(1, |i| i > 1);
        let closed: Vec<(usize, String)> =
            closed.iter().map(|(i, t)| (*i, name(&t.kind))).collect();
        assert_eq!(closed, [(2, "c".into()), (3, "d".into())]);
        assert_eq!(titles(&env), ["a", "b"]);
        assert_eq!(env.active_tab, 1);
        assert!(env.split.is_none(), "the other pane's tab went");
    }

    #[test]
    fn closing_other_tabs_keeps_a_surviving_active_tab() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c")]);
        env.active_tab = 2;
        env.remove_tabs(0, |i| i == 1);
        assert_eq!(titles(&env), ["a", "c"]);
        assert_eq!(env.active_tab, 1);
    }

    fn strip_of(envs: &[&str]) -> TabStrip {
        TabStrip {
            tabs: envs
                .iter()
                .map(|e| Tab::of(Path::new(e), *e, browser(e)))
                .collect(),
            ..Default::default()
        }
    }

    fn envs(strip: &TabStrip) -> Vec<String> {
        strip
            .tabs
            .iter()
            .map(|t| match &t.env {
                Some(env) => env.display().to_string(),
                None => "view".into(),
            })
            .collect()
    }

    #[test]
    fn only_the_active_tab_can_be_last_on_screen() {
        let a = Path::new("a");
        let mut strip = strip_of(&["a", "b"]);
        strip.tabs.push(Tab::new("Notes", TabKind::Notes));
        // a's only tab, on screen.
        assert!(strip.is_last_on_screen(0, a));
        // b's only tab, but another tab is on screen.
        assert!(!strip.is_last_on_screen(1, Path::new("b")));
        // A view on screen while a has no tab of its own.
        strip.tabs.remove(0);
        strip.active_tab = 1;
        assert!(strip.is_last_on_screen(1, a));
        // A second tab of a: either one can go.
        let mut strip = strip_of(&["a", "a", "b"]);
        assert!(!strip.is_last_on_screen(0, a));
        strip.active_tab = 1;
        assert!(!strip.is_last_on_screen(1, a));
    }

    #[test]
    fn a_new_tab_lands_after_the_tabs_of_its_environment() {
        let mut strip = strip_of(&["a", "a", "b"]);
        strip.active_tab = 2;
        let active = strip.tabs[2].id;
        assert_eq!(strip.add(Tab::new_session(Path::new("a"))), 2);
        assert_eq!(envs(&strip), ["a", "a", "a", "b"]);
        assert_eq!(strip.active().map(|t| t.id), Some(active));
        // The first tab of an environment, and the first view, go last.
        assert_eq!(strip.add(Tab::new_session(Path::new("c"))), 4);
        assert_eq!(strip.add(Tab::new("Notes", TabKind::Notes)), 5);
        assert_eq!(strip.add(Tab::new_session(Path::new("b"))), 4);
        assert_eq!(envs(&strip), ["a", "a", "a", "b", "b", "c", "view"]);
        assert_eq!(strip.active().map(|t| t.id), Some(active));
    }

    #[test]
    fn closing_the_active_tab_stays_in_its_environment_when_it_can() {
        let mut strip = strip_of(&["a", "a", "b", "b"]);
        // The last tab of `a`: its left neighbour, not the first of `b`.
        strip.active_tab = 1;
        strip.remove(1);
        assert_eq!(strip.active_tab, 0);
        // The only tab of `a`: the right neighbour takes over.
        strip.remove(0);
        assert_eq!((strip.active_tab, envs(&strip)[0].as_str()), (0, "b"));
        // A tab before the active one: the same tab stays active.
        strip.active_tab = 1;
        let active = strip.tabs[1].id;
        strip.remove(0);
        assert_eq!(strip.active().map(|t| t.id), Some(active));
        assert!(strip.remove(5).is_none());
    }

    #[test]
    fn an_environment_comes_back_on_the_tab_it_showed_last() {
        let mut strip = strip_of(&["a", "a", "b"]);
        assert_eq!(strip.front_of(Path::new("a")), Some(0));
        strip.front.insert("a".into(), strip.tabs[1].id);
        assert_eq!(strip.front_of(Path::new("a")), Some(1));
        // That tab closed: the first one left of the environment.
        strip.remove(1);
        assert_eq!(strip.front_of(Path::new("a")), Some(0));
        assert_eq!(strip.front_of(Path::new("c")), None);
    }

    #[test]
    fn the_tabs_of_an_environment_that_is_gone_close() {
        let mut strip = strip_of(&["a", "b", "a", "b"]);
        strip.active_tab = 3;
        let active = strip.tabs[3].id;
        let gone = strip.remove_where(|t| t.is_in(Path::new("a")));
        assert_eq!(gone.len(), 2);
        assert_eq!(envs(&strip), ["b", "b"]);
        assert_eq!(strip.active().map(|t| t.id), Some(active));
    }

    /// The left and right tab ids of a split of two panes on screen.
    fn panes(strip: &TabStrip) -> (u64, u64) {
        match row(strip)[..] {
            [a, b] => (a, b),
            ref other => panic!("not two panes: {other:?}"),
        }
    }

    /// The tab ids of the split on screen, in screen order.
    fn row(strip: &TabStrip) -> Vec<u64> {
        let split = strip.split.as_ref().expect("split");
        let active = strip.tabs[strip.active_tab].id;
        split
            .slots()
            .into_iter()
            .map(|s| s.unwrap_or(active))
            .collect()
    }

    #[test]
    fn a_third_pane_joins_a_split_of_two_environments() {
        let mut strip = strip_of(&["a", "b", "b"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let (a, b) = (Path::new("a"), Path::new("b"));
        strip.active_tab = 0;
        strip.bring_split(a, None);
        // Ctrl+D on the tab of `a`: the tab of `b` opens beside it, focused.
        strip.split = Some(Split::pair(ids[0], SplitDir::Right, false, 0.5));
        strip.active_tab = 1;
        strip.claim_split();
        strip.bring_split(b, Some(ids[0]));
        strip.settle_split(Some(ids[0]));
        assert_eq!(row(&strip), [ids[0], ids[1]]);
        // Ctrl+D again, from the tab of `b`: a third pane.
        assert!(strip.open_pane(ids[2], SplitDir::Right));
        strip.bring_split(b, Some(ids[1]));
        strip.settle_split(Some(ids[1]));
        assert_eq!(row(&strip), [ids[0], ids[1], ids[2]]);
    }

    #[test]
    fn a_tab_of_another_environment_drops_beside_the_one_on_screen() {
        let mut strip = strip_of(&["a", "a", "b"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let (a, b) = (Path::new("a"), Path::new("b"));
        strip.bring_split(a, None);
        let no_companion = |_: &mut TabStrip| -> usize { unreachable!() };
        assert!(strip.place_tab(ids[2], 1, no_companion));
        assert_eq!(panes(&strip), (ids[0], ids[2]));
        assert_eq!(strip.split_other(), Some(0));
        // The dropped tab has the focus, and the split is its environment's.
        assert_eq!(strip.active_tab, 2);
        assert_eq!(strip.split_env.as_deref(), Some(b));
        strip.bring_split(b, Some(ids[0]));
        strip.settle_split(Some(ids[0]));
        assert_eq!(panes(&strip), (ids[0], ids[2]));

        // Focusing the other pane brings `a` on screen and keeps the split.
        strip.active_tab = 0;
        strip.bring_split(a, Some(ids[2]));
        strip.settle_split(Some(ids[2]));
        assert_eq!(panes(&strip), (ids[0], ids[2]));
        assert_eq!(strip.split.clone().unwrap().others, [ids[2]]);
        assert_eq!(strip.split_env.as_deref(), Some(a));
        assert!(strip.parked.is_empty());

        // Dropping the other one on its own side changes nothing; on the
        // other side the two swap.
        assert!(!strip.place_tab(ids[2], 1, no_companion));
        assert!(strip.place_tab(ids[2], 0, no_companion));
        assert_eq!(panes(&strip), (ids[2], ids[0]));
    }

    #[test]
    fn a_split_of_two_environments_goes_aside_and_comes_back() {
        let mut strip = strip_of(&["a", "b", "c"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let (a, b, c) = (Path::new("a"), Path::new("b"), Path::new("c"));
        strip.bring_split(a, None);
        strip.place_tab(ids[1], 1, |_| unreachable!());
        strip.active_tab = 0;
        strip.bring_split(a, Some(ids[1]));
        strip.settle_split(Some(ids[1]));
        assert_eq!(panes(&strip), (ids[0], ids[1]));
        // A tab in neither pane: the split waits with `a`, its focused pane's.
        strip.active_tab = 2;
        strip.bring_split(c, Some(ids[0]));
        assert!(strip.split.is_none());
        assert_eq!(strip.split_other(), None);
        // Back on the tab of either pane, it shows again.
        strip.active_tab = 1;
        strip.bring_split(b, Some(ids[2]));
        assert_eq!(panes(&strip), (ids[0], ids[1]));
        assert_eq!(strip.tabs[strip.active_tab].id, ids[1]);
    }

    #[test]
    fn a_tab_is_in_a_split_on_screen_or_put_aside() {
        let mut strip = strip_of(&["a", "a", "b", "c"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        assert!(!ids.iter().any(|id| strip.in_split(*id)));
        let split = |other| Split::pair(other, SplitDir::Right, true, 0.5);
        // a1|a2 on screen, with a1 focused.
        strip.split = Some(split(ids[1]));
        strip.split_env = Some("a".into());
        strip.active_tab = 0;
        assert!(strip.in_split(ids[0]) && strip.in_split(ids[1]));
        assert!(!strip.in_split(ids[2]));
        // Put aside with `a` while `c` is on screen: its panes still count.
        strip.split = None;
        strip.split_env = None;
        strip.parked.insert("a".into(), (split(ids[1]), ids[0]));
        strip.active_tab = 3;
        assert!(strip.in_split(ids[0]) && strip.in_split(ids[1]));
        assert!(!strip.in_split(ids[2]) && !strip.in_split(ids[3]));
    }

    #[test]
    fn a_tab_in_two_splits_put_aside_brings_back_its_own_environments() {
        let mut strip = strip_of(&["a", "b", "b", "c"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let split = |other| Split::pair(other, SplitDir::Right, true, 0.5);
        // a|b1 put aside with `a`, b1|b2 with `b`; `c` on screen.
        strip.parked.insert("a".into(), (split(ids[1]), ids[0]));
        strip.parked.insert("b".into(), (split(ids[2]), ids[1]));
        strip.active_tab = 3;
        strip.bring_split(Path::new("c"), None);
        // Back on b1: the split `b` put aside, which it is the focus of.
        strip.active_tab = 1;
        strip.bring_split(Path::new("b"), Some(ids[3]));
        assert_eq!(strip.split.clone().unwrap().others, [ids[2]]);
        assert!(strip.parked.contains_key(Path::new("a")));
    }

    #[test]
    fn a_split_of_two_environments_closes_with_either_tab() {
        let split_ab = || {
            let mut strip = strip_of(&["a", "b"]);
            let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
            strip.bring_split(Path::new("a"), None);
            strip.place_tab(ids[1], 1, |_| unreachable!());
            strip.active_tab = 0;
            strip.bring_split(Path::new("a"), Some(ids[1]));
            strip.settle_split(Some(ids[1]));
            assert_eq!(panes(&strip), (ids[0], ids[1]));
            (strip, ids)
        };
        // The other pane's tab goes.
        let (mut strip, _) = split_ab();
        strip.remove(1);
        strip.settle_split(None);
        assert!(strip.split.is_none());
        // The focused pane's tab goes, and its environment has no other: the
        // other pane's tab shows alone.
        let (mut strip, ids) = split_ab();
        strip.remove(0);
        assert_eq!(strip.unsplit_to_other(Path::new("a")), Some(0));
        assert!(strip.split.is_none());
        assert_eq!(strip.tabs[0].id, ids[1]);
    }

    #[test]
    fn an_environment_gets_its_split_back() {
        let mut strip = strip_of(&["a", "a", "b"]);
        strip.tabs.push(Tab::new("Notes", TabKind::Notes));
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let (a, b) = (Path::new("a"), Path::new("b"));
        strip.bring_split(a, None);
        strip.split = Some(Split::pair(ids[3], SplitDir::Right, true, 0.5));
        // On `b` the split of `a` is away, also when its other pane is a view.
        strip.active_tab = 2;
        strip.bring_split(b, Some(ids[0]));
        assert!(strip.split.is_none());
        assert_eq!(strip.split_other(), None);
        // Back on the tab that had the focus: as it was.
        strip.active_tab = 0;
        strip.bring_split(a, Some(ids[2]));
        assert_eq!(strip.split_other(), Some(3));
        assert!(strip.split.clone().unwrap().focus_first());
        // Back on the other pane's tab: the panes trade roles.
        strip.active_tab = 2;
        strip.bring_split(b, Some(ids[0]));
        strip.active_tab = 3;
        strip.bring_split(a, Some(ids[2]));
        let split = strip.split.clone().unwrap();
        assert_eq!((split.others[0], split.focus_first()), (ids[0], false));
    }

    /// a | b | c with the focus on `focus`, the shares equal.
    fn three_panes(focus: usize) -> (TabStrip, Vec<u64>) {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c"), browser("d")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        env.split = Some(Split::pair(ids[2], SplitDir::Right, true, 0.5));
        assert!(env.open_pane(ids[1], SplitDir::Right));
        assert_eq!(row(&env), ids[..3]);
        if focus != 1 {
            let prev = env.tabs[env.active_tab].id;
            env.active_tab = focus;
            env.settle_split(Some(prev));
        }
        assert_eq!(row(&env), ids[..3]);
        assert_eq!(env.split.as_ref().unwrap().focus, focus);
        (env, ids)
    }

    fn shares(env: &TabStrip) -> Vec<f32> {
        env.split.as_ref().unwrap().shares.clone()
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn splitting_again_adds_a_third_pane_after_the_focused_one() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c"), browser("d")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        // a | b, the focus on a.
        env.split = Some(Split::pair(ids[1], SplitDir::Right, true, 0.7));
        assert!(env.open_pane(ids[2], SplitDir::Right));
        assert_eq!(row(&env), [ids[0], ids[2], ids[1]]);
        assert_eq!(
            env.tabs[env.active_tab].id, ids[2],
            "the new pane has the focus"
        );
        assert!(
            close(&shares(&env), &[1. / 3.; 3]),
            "all panes get the same size"
        );
        assert_eq!(env.split_others(), [0, 1]);
        assert_eq!(
            env.split_other(),
            Some(1),
            "the nearest is the one after it"
        );
        // Full: a fourth tab takes the place of the pane beside the focused one.
        assert!(env.open_pane(ids[3], SplitDir::Down));
        assert_eq!(row(&env), [ids[0], ids[2], ids[3]]);
        assert_eq!(env.tabs[env.active_tab].id, ids[3]);
        assert_eq!(env.split.as_ref().unwrap().dir, SplitDir::Down);
        // A tab already on screen only gets the focus.
        assert!(env.open_pane(ids[0], SplitDir::Down));
        assert_eq!(row(&env), [ids[0], ids[2], ids[3]]);
        assert_eq!(env.tabs[env.active_tab].id, ids[0]);
        // Without a split there is nothing to add to.
        env.split = None;
        assert!(!env.open_pane(ids[1], SplitDir::Right));
    }

    #[test]
    fn selecting_the_tab_of_any_pane_focuses_it_in_place() {
        let (mut env, ids) = three_panes(1);
        // c, the last pane: b stays in the middle.
        env.active_tab = 2;
        env.settle_split(Some(ids[1]));
        assert_eq!(row(&env), ids[..3]);
        assert_eq!(env.split.as_ref().unwrap().focus, 2);
        // a, the first pane, across the middle one.
        env.active_tab = 0;
        env.settle_split(Some(ids[2]));
        assert_eq!(row(&env), ids[..3]);
        assert_eq!(env.split.as_ref().unwrap().focus, 0);
        assert_eq!(env.split_others(), [1, 2]);
        // A tab in no pane takes the focused pane's place only.
        env.active_tab = 3;
        env.settle_split(Some(ids[0]));
        assert_eq!(row(&env), [ids[3], ids[1], ids[2]]);
    }

    #[test]
    fn closing_a_pane_tab_keeps_the_other_two() {
        // The middle pane, not focused.
        let (mut env, ids) = three_panes(0);
        env.split.as_mut().unwrap().shares = vec![0.5, 0.3, 0.2];
        env.remove(1);
        env.settle_split(Some(ids[0]));
        assert_eq!(row(&env), [ids[0], ids[2]]);
        assert!(close(&shares(&env), &[0.5 / 0.7, 0.2 / 0.7]));
        // The same through closing several tabs at once.
        let (mut env, ids) = three_panes(0);
        env.remove_tabs(0, |i| i == 2);
        assert_eq!(row(&env), [ids[0], ids[1]]);

        // The focused pane's tab: its neighbour in the strip is the last
        // pane's tab, which gets the focus in its own place.
        let (mut env, ids) = three_panes(1);
        env.remove(1);
        assert_eq!(env.tabs[env.active_tab].id, ids[2]);
        env.settle_split(Some(ids[1]));
        assert_eq!(row(&env), [ids[0], ids[2]]);
        assert_eq!(env.split.as_ref().unwrap().focus, 1);
        // Down to one pane: the split is over.
        env.remove(0);
        env.settle_split(Some(ids[2]));
        assert!(env.split.is_none());
    }

    #[test]
    fn the_last_tab_of_the_focused_pane_hands_over_to_the_nearest_pane() {
        let mut strip = strip_of(&["a", "b", "c"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        strip.active_tab = 1;
        strip.split = Some(Split::pair(ids[0], SplitDir::Right, false, 0.5));
        assert!(strip.open_pane(ids[2], SplitDir::Right));
        let prev = strip.tabs[strip.active_tab].id;
        strip.active_tab = 1;
        strip.settle_split(Some(prev));
        assert_eq!(row(&strip), ids);
        // b closes, and `b` has no tab left: c, after it, takes over.
        strip.remove(1);
        assert_eq!(strip.unsplit_to_other(Path::new("b")), Some(1));
        strip.active_tab = 1;
        assert_eq!(row(&strip), [ids[0], ids[2]]);
        assert_eq!(strip.split_env.as_deref(), Some(Path::new("c")));
    }

    #[test]
    fn swapping_three_panes_moves_the_focused_one_along() {
        let (mut env, ids) = three_panes(0);
        env.split.as_mut().unwrap().shares = vec![0.5, 0.3, 0.2];
        let active = env.tabs[env.active_tab].id;
        env.split.as_mut().unwrap().swap();
        assert_eq!(row(&env), [ids[1], ids[0], ids[2]]);
        assert!(
            close(&shares(&env), &[0.3, 0.5, 0.2]),
            "each keeps its size"
        );
        env.split.as_mut().unwrap().swap();
        assert_eq!(row(&env), [ids[1], ids[2], ids[0]]);
        // From the last pane it goes around to the first.
        env.split.as_mut().unwrap().swap();
        assert_eq!(row(&env), [ids[0], ids[2], ids[1]]);
        assert_eq!(
            env.tabs[env.active_tab].id, active,
            "the focus stays on its tab"
        );
    }

    #[test]
    fn a_divider_only_moves_the_two_panes_beside_it() {
        let mut split = Split::pair(1, SplitDir::Right, true, 0.5);
        split.add_after_focus(2);
        split.shares = vec![0.4, 0.3, 0.3];
        split.drag(1, 0.6);
        assert!(close(&split.shares, &[0.4, 0.2, 0.4]));
        // Each pane keeps at least its minimum.
        split.drag(1, 0.99);
        assert!(close(&split.shares, &[0.4, 0.4, 0.2]));
        split.drag(0, 0.0);
        assert!(close(&split.shares, &[0.2, 0.6, 0.2]));
        split.drag(5, 0.5);
        assert!(close(&split.shares, &[0.2, 0.6, 0.2]));
        // Two panes drag as before.
        let mut pair = Split::pair(1, SplitDir::Right, true, 0.5);
        pair.drag(0, 0.95);
        assert!(close(&pair.shares, &[0.8, 0.2]));
    }

    #[test]
    fn dropping_tabs_on_three_panes() {
        let (mut env, ids) = three_panes(0);
        let no_companion = |_: &mut TabStrip| -> usize { unreachable!() };
        // A shown tab trades places with the one it lands on.
        assert!(env.place_tab(ids[2], 0, no_companion));
        assert_eq!(row(&env), [ids[2], ids[1], ids[0]]);
        assert!(!env.place_tab(ids[2], 0, no_companion));
        // Another tab takes over the pane it lands on, with the focus.
        assert!(env.place_tab(ids[3], 1, no_companion));
        assert_eq!(row(&env), [ids[2], ids[3], ids[0]]);
        assert_eq!(env.tabs[env.active_tab].id, ids[3]);
        assert!(!env.place_tab(ids[3], 3, no_companion), "no such pane");
    }

    #[test]
    fn a_tab_shown_beside_replaces_the_pane_next_to_the_focused_one() {
        let mut env = env_with(vec![browser("a"), browser("b"), browser("c"), browser("d")]);
        let ids: Vec<u64> = env.tabs.iter().map(|t| t.id).collect();
        assert!(env.show_beside(ids[1]));
        assert_eq!(row(&env), [ids[0], ids[1]]);
        assert!(!env.show_beside(ids[0]), "the active tab");
        let (mut env, ids) = three_panes(2);
        assert!(env.show_beside(ids[3]));
        assert_eq!(row(&env), [ids[0], ids[3], ids[2]]);
        assert_eq!(env.tabs[env.active_tab].id, ids[2], "the focus stays");
        // Never a fourth pane, and a tab on screen stays where it is.
        assert!(env.show_beside(ids[0]));
        assert_eq!(row(&env), [ids[0], ids[3], ids[2]]);
    }

    #[test]
    fn a_split_of_three_panes_over_two_environments_comes_back() {
        let mut strip = strip_of(&["a", "a", "b", "c"]);
        let ids: Vec<u64> = strip.tabs.iter().map(|t| t.id).collect();
        let (a, b, c) = (Path::new("a"), Path::new("b"), Path::new("c"));
        strip.bring_split(a, None);
        strip.split = Some(Split::pair(ids[1], SplitDir::Right, true, 0.5));
        assert!(strip.open_pane(ids[2], SplitDir::Right));
        assert_eq!(row(&strip), [ids[0], ids[2], ids[1]]);
        assert_eq!(strip.split_env.as_deref(), Some(b));
        // Back to the first pane: the split stays on screen, now `a`'s.
        strip.active_tab = 0;
        strip.bring_split(a, Some(ids[2]));
        strip.settle_split(Some(ids[2]));
        assert_eq!(strip.split_env.as_deref(), Some(a));
        // A tab in no pane: the split waits with `a`.
        strip.active_tab = 3;
        strip.bring_split(c, Some(ids[0]));
        assert!(strip.split.is_none());
        // Back on the middle pane's tab, of `b`: all three panes, focused there.
        strip.active_tab = 2;
        strip.bring_split(b, Some(ids[3]));
        assert_eq!(row(&strip), [ids[0], ids[2], ids[1]]);
        assert_eq!(strip.split.as_ref().unwrap().focus, 1);
        assert!(strip.parked.is_empty());
    }

    #[test]
    fn closed_tabs_are_capped() {
        let mut env = env_with(vec![browser("a")]);
        for i in 0..40 {
            env.remember_closed(i, TabKind::Notes, None);
        }
        assert_eq!(env.closed_tabs.len(), 25);
        assert_eq!(env.closed_tabs[0].index, 15, "the oldest went");
    }
}
