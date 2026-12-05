//! What the rail shows and how: segments of pieces each person arranges for
//! themselves (in the sidebar builder, `crate::sidebar_builder`), plus the
//! rail's own style. `Shell::render_rail` draws it. Kept in `sidebar.json` next
//! to the state, so a layout can be copied between machines.

use std::path::PathBuf;

use gpui::SharedString;
use serde::{Deserialize, Serialize};

use crate::l10n::Text;
use crate::t;

/// A view the rail can link to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Inbox,
    #[cfg(feature = "coderlabs")]
    Tasks,
    Runs,
    Branches,
    /// snake_case would write `git_hub`.
    #[serde(rename = "github")]
    GitHub,
    Notes,
    Memory,
    Usage,
    /// Stored as "extensions", its name before the Marketplace.
    #[serde(rename = "extensions")]
    Marketplace,
    #[cfg(feature = "cloudflare")]
    Cloudflare,
    #[cfg(feature = "posthog")]
    PostHog,
    Linear,
    Doop,
    #[cfg(feature = "coderlabs")]
    Site,
    /// Pages an agent made to look at, keep and share. The Isometric tab
    /// became this one, so a layout saved with it opens Artifacts.
    #[serde(alias = "isometric")]
    Artifacts,
    #[cfg(feature = "canvas")]
    Canvas,
    /// The orchestrator's worker sessions (`chief_view`).
    #[cfg(feature = "chief")]
    Chief,
    Phone,
    Servers,
    Automations,
    /// Arakun Teams (`arakun_teams`); only for accounts the server lets in.
    Teams,
    /// What the team hub holds (`team_view`).
    #[cfg(feature = "team")]
    Team,
}

impl View {
    /// In the order the rail used to list them.
    pub const ALL: &[View] = &[
        View::Inbox,
        #[cfg(feature = "coderlabs")]
        View::Tasks,
        View::Runs,
        View::Branches,
        View::GitHub,
        View::Notes,
        View::Memory,
        View::Usage,
        View::Marketplace,
        #[cfg(feature = "cloudflare")]
        View::Cloudflare,
        #[cfg(feature = "posthog")]
        View::PostHog,
        View::Linear,
        View::Doop,
        #[cfg(feature = "coderlabs")]
        View::Site,
        View::Artifacts,
        #[cfg(feature = "canvas")]
        View::Canvas,
        #[cfg(feature = "chief")]
        View::Chief,
        View::Phone,
        View::Servers,
        View::Automations,
        View::Teams,
        #[cfg(feature = "team")]
        View::Team,
    ];

    /// Views that stay out of the rail until turned on in Settings › Tabs.
    /// The rest are the core every sidebar can hold.
    pub const OPTIONAL: &[View] = &[
        View::GitHub,
        View::Notes,
        View::Memory,
        View::Usage,
        #[cfg(feature = "cloudflare")]
        View::Cloudflare,
        #[cfg(feature = "posthog")]
        View::PostHog,
        View::Linear,
        View::Doop,
        View::Artifacts,
        #[cfg(feature = "chief")]
        View::Chief,
        View::Phone,
        View::Servers,
        View::Automations,
    ];

    pub fn is_optional(self) -> bool {
        View::OPTIONAL.contains(&self)
    }

    /// The tab's English name, which never changes with the language: pins
    /// and palette rows keep it to find the tab again.
    // Until shell/palette.rs keys its rows and pins with it; then drop this.
    pub fn id(self) -> &'static str {
        match self {
            View::Inbox => "Inbox",
            #[cfg(feature = "coderlabs")]
            View::Tasks => "Tasks",
            View::Runs => "Runs",
            View::Branches => "Branches",
            View::GitHub => "GitHub",
            View::Notes => "Notes",
            View::Memory => "Memory",
            View::Usage => "Usage",
            View::Marketplace => "Marketplace",
            #[cfg(feature = "cloudflare")]
            View::Cloudflare => "Cloudflare",
            #[cfg(feature = "posthog")]
            View::PostHog => "PostHog",
            View::Linear => "Linear",
            View::Doop => "Doop",
            #[cfg(feature = "coderlabs")]
            View::Site => "arakun.dev",
            View::Artifacts => "Artifacts",
            #[cfg(feature = "canvas")]
            View::Canvas => "Canvas",
            #[cfg(feature = "chief")]
            View::Chief => "Chief",
            View::Phone => "Phone",
            View::Servers => "Computers",
            View::Automations => "Automations",
            View::Teams => "Team",
            #[cfg(feature = "team")]
            View::Team => "Team",
        }
    }

    /// The tab's name. Names of other products stay as they are.
    pub fn label(self) -> SharedString {
        match self {
            View::Inbox => t!("sidebar-view-inbox"),
            #[cfg(feature = "coderlabs")]
            View::Tasks => "Tasks".into(),
            View::Runs => t!("sidebar-view-runs"),
            View::Branches => t!("sidebar-view-branches"),
            View::GitHub => "GitHub".into(),
            View::Notes => t!("sidebar-view-notes"),
            View::Memory => t!("sidebar-view-memory"),
            View::Usage => t!("sidebar-view-usage"),
            View::Marketplace => t!("sidebar-view-marketplace"),
            #[cfg(feature = "cloudflare")]
            View::Cloudflare => "Cloudflare".into(),
            #[cfg(feature = "posthog")]
            View::PostHog => "PostHog".into(),
            View::Linear => "Linear".into(),
            View::Doop => "Doop".into(),
            #[cfg(feature = "coderlabs")]
            View::Site => "arakun.dev".into(),
            View::Artifacts => t!("sidebar-view-artifacts"),
            #[cfg(feature = "canvas")]
            View::Canvas => t!("sidebar-view-canvas"),
            #[cfg(feature = "chief")]
            View::Chief => t!("sidebar-view-chief"),
            View::Phone => t!("sidebar-view-phone"),
            View::Servers => t!("sidebar-view-computers"),
            View::Automations => t!("sidebar-view-automations"),
            View::Teams => t!("sidebar-view-team"),
            #[cfg(feature = "team")]
            View::Team => "Team".into(),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            View::Inbox => "inbox",
            #[cfg(feature = "coderlabs")]
            View::Tasks => "checkmark-circle02",
            View::Runs => "activity01",
            View::Branches => "git-branch",
            View::GitHub => "github",
            View::Notes => "file01",
            View::Memory => "ai-idea",
            View::Usage => "dashboard-square01",
            View::Marketplace => "store01",
            #[cfg(feature = "cloudflare")]
            View::Cloudflare => "internet",
            #[cfg(feature = "posthog")]
            View::PostHog => "chart-breakout-square",
            View::Linear => "check-list",
            View::Doop => "paint-board",
            #[cfg(feature = "coderlabs")]
            View::Site => "globe",
            View::Artifacts => "artboard",
            #[cfg(feature = "canvas")]
            View::Canvas => "artboard",
            #[cfg(feature = "chief")]
            View::Chief => "bot",
            View::Phone => "signal-full02",
            View::Servers => "computer",
            View::Automations => "flash",
            View::Teams => "ungroup-items",
            #[cfg(feature = "team")]
            View::Team => "ungroup-items",
        }
    }

    /// One line on what the view is, for the Marketplace.
    pub fn blurb(self) -> SharedString {
        match self {
            View::Inbox => t!("sidebar-view-inbox-blurb"),
            #[cfg(feature = "coderlabs")]
            View::Tasks => "Your task list".into(), // l10n: the private coderlabs feature stays English
            View::Runs => t!("sidebar-view-runs-blurb"),
            View::Branches => t!("sidebar-view-branches-blurb"),
            View::GitHub => t!("sidebar-view-github-blurb"),
            View::Notes => t!("sidebar-view-notes-blurb"),
            View::Memory => t!("sidebar-view-memory-blurb"),
            View::Usage => t!("sidebar-view-usage-blurb"),
            View::Marketplace => t!("sidebar-view-marketplace-blurb"),
            #[cfg(feature = "cloudflare")]
            View::Cloudflare => t!("sidebar-view-cloudflare-blurb"),
            #[cfg(feature = "posthog")]
            View::PostHog => t!("sidebar-view-posthog-blurb"),
            View::Linear => t!("sidebar-view-linear-blurb"),
            View::Doop => t!("sidebar-view-doop-blurb"),
            #[cfg(feature = "coderlabs")]
            View::Site => "Your arakun.dev account".into(), // l10n: the private coderlabs feature stays English
            View::Artifacts => t!("sidebar-view-artifacts-blurb"),
            #[cfg(feature = "canvas")]
            View::Canvas => t!("sidebar-view-canvas-blurb"),
            #[cfg(feature = "chief")]
            View::Chief => t!("sidebar-view-chief-blurb"),
            View::Phone => t!("sidebar-view-phone-blurb"),
            View::Servers => t!("sidebar-view-computers-blurb"),
            View::Automations => t!("sidebar-view-automations-blurb"),
            View::Teams => t!("sidebar-view-team-blurb"),
            #[cfg(feature = "team")]
            View::Team => "What the team finds, kept to read".into(), // l10n: the private team feature stays English
        }
    }
}

/// A pin as layouts kept it before pins moved to `pins.json`
/// (`palette::pins`): read only to move them there.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum OldPin {
    Url { title: String, url: String },
    File { title: String, path: PathBuf },
    Command { title: String, command: String },
}

/// The pins a layout saved before they moved to `pins.json` holds, in order,
/// those of the way back (`trial_of`) included. A name given in the builder
/// wins over the pin's own title.
pub fn old_pins(bytes: &[u8]) -> Vec<crate::palette::pins::Pin> {
    let mut out = Vec::new();
    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) {
        collect_old_pins(&v, &mut out);
    }
    out
}

fn collect_old_pins(v: &serde_json::Value, out: &mut Vec<crate::palette::pins::Pin>) {
    use crate::palette::pins::Pin;
    let items = v
        .get("sections")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("items")?.as_array())
        .flatten();
    for item in items {
        if item.get("type").and_then(|t| t.as_str()) != Some("pin") {
            continue;
        }
        let Some(old) = item.get("pin").and_then(|p| OldPin::deserialize(p).ok()) else {
            continue;
        };
        let name = item
            .get("label")
            .and_then(|l| l.as_str())
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string);
        out.push(match old {
            OldPin::Url { title, url } => Pin::url(name.unwrap_or(title), url),
            OldPin::File { title, path } => Pin::file(name.unwrap_or(title), &path),
            OldPin::Command { title, command } => Pin::shell(name.unwrap_or(title), command),
        });
    }
    if let Some(back) = v.get("trial_of") {
        collect_old_pins(back, out);
    }
}

/// How the rail sits in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Variant {
    /// A card beside the content.
    Card,
    /// No card: the rail is part of the window's background.
    #[default]
    Flush,
    /// A card lifted off the window, with a shadow.
    Floating,
}

/// What Ctrl+B (and the rail's own button) does to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Collapse {
    /// It hides completely.
    #[default]
    Hide,
    /// It narrows to a strip of icons.
    Icons,
    /// It always shows.
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Normal,
    Roomy,
}

impl Density {
    /// Height of a row.
    pub fn row_h(self) -> f32 {
        match self {
            Density::Compact => 28.,
            Density::Normal => 32.,
            Density::Roomy => 36.,
        }
    }
}

/// The rail as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub variant: Variant,
    pub collapse: Collapse,
    pub side: Side,
    pub density: Density,
    /// Counts on rows (Inbox, Runs…).
    pub badges: bool,
    /// Keyboard shortcuts on rows that have one.
    pub shortcuts: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            variant: Variant::Flush,
            collapse: Collapse::Hide,
            side: Side::Left,
            density: Density::Normal,
            badges: true,
            shortcuts: true,
        }
    }
}

/// What a piece is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Piece {
    /// The search box (Ctrl+K).
    Search,
    /// Shows or hides the panel beside a strip of tiles, as Ctrl+B does.
    Sessions,
    /// Starts a session, as Ctrl+T does.
    NewSession,
    /// Two tabs, Work and Chats: the projects piece lists the projects, or
    /// the sessions of the Chats space with a + for a new one.
    WorkChats,
    View {
        view: View,
    },
    /// Projects, with the environments of the open one.
    Projects {
        #[serde(default = "yes")]
        envs: bool,
        #[serde(default = "yes")]
        changes: bool,
        /// Only the open project, the others a click away in a dropdown.
        #[serde(default)]
        only_open: bool,
    },
    /// What is live in every project: sessions that wait on the user or
    /// failed, then those that run.
    Active,
    /// Who is signed in, with the account menu.
    User,
    /// Plan usage of the signed-in agents.
    Usage {
        /// One line (5h, a bar, the percentage) instead of the card.
        #[serde(default)]
        line: bool,
    },
    /// Every view turned on that has no row of its own, by name in a menu.
    MoreViews,
    /// Feedback forms and a link to the docs, in a menu.
    Help,
    /// The local servers that run, in a menu, with their count.
    Running,
    Settings,
    /// The raccoon, whose mood follows the agents.
    Mascot,
}

fn yes() -> bool {
    true
}

impl Piece {
    pub fn view(view: View) -> Self {
        Piece::View { view }
    }

    pub fn projects() -> Self {
        Piece::Projects {
            envs: true,
            changes: true,
            only_open: false,
        }
    }

    pub fn active() -> Self {
        Piece::Active
    }

    /// Plan usage as the card.
    pub fn usage() -> Self {
        Piece::Usage { line: false }
    }

    /// Plan usage as one line, for beside Settings.
    pub fn usage_line() -> Self {
        Piece::Usage { line: true }
    }

    /// Takes you nowhere: not counted as one of a folded segment's pieces.
    pub fn is_decoration(&self) -> bool {
        matches!(self, Piece::Mascot)
    }

    /// Sits at the foot of a strip of tiles, away from the views.
    pub fn at_foot(&self) -> bool {
        matches!(
            self,
            Piece::Usage { .. } | Piece::Help | Piece::Settings | Piece::User
        )
    }

    /// The same piece, whatever its options.
    pub fn same(&self, other: &Piece) -> bool {
        match (self, other) {
            (Piece::Projects { .. }, Piece::Projects { .. })
            | (Piece::Usage { .. }, Piece::Usage { .. }) => true,
            (a, b) => a == b,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Piece::Search => t!("sidebar-piece-search"),
            Piece::Sessions => t!("sidebar-piece-sessions"),
            Piece::NewSession => t!("sidebar-piece-new-session"),
            Piece::WorkChats => t!("sidebar-piece-work-chats"),
            Piece::View { view } => view.label(),
            Piece::Projects { .. } => t!("sidebar-piece-projects"),
            Piece::Active => t!("sidebar-piece-active"),
            Piece::User => t!("sidebar-piece-user"),
            Piece::Usage { line: false } => t!("sidebar-piece-usage-card"),
            Piece::Usage { line: true } => t!("sidebar-piece-usage-line"),
            Piece::MoreViews => t!("sidebar-piece-more-views"),
            Piece::Help => t!("sidebar-piece-help"),
            Piece::Running => t!("sidebar-piece-running"),
            Piece::Settings => t!("sidebar-piece-settings"),
            Piece::Mascot => t!("sidebar-piece-mascot"),
        }
        .to_string()
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Piece::Search => "search01",
            Piece::Sessions => "message-multiple01",
            Piece::NewSession => "add01",
            Piece::WorkChats => "chatting01",
            Piece::View { view } => view.icon(),
            Piece::Projects { .. } => "folder01",
            Piece::Active => "clock01",
            Piece::User => "user",
            Piece::Usage { .. } => "dashboard-square01",
            Piece::MoreViews => "more-horizontal",
            Piece::Help => "help-circle",
            Piece::Running => "server-stack01",
            Piece::Settings => "settings01",
            Piece::Mascot => "smile-plus",
        }
    }
}

/// A piece where the user put it. Layouts saved before had a name, an
/// emoji, a counter style and "only when busy" per item; they load without.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    #[serde(flatten)]
    pub piece: Piece,
}

impl Item {
    pub fn new(piece: Piece) -> Self {
        Item { piece }
    }

    pub fn name(&self) -> String {
        self.piece.label()
    }
}

/// How a segment is drawn. Layouts saved before had Fixed and Scroll
/// here; whether a segment scrolls now follows from what it holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// A list of rows in the panel.
    #[default]
    #[serde(alias = "fixed", alias = "scroll")]
    List,
    /// A thin column of tiles at the window's edge, beside the other
    /// segments. Ctrl+B hides the others and leaves it.
    Strip,
}

/// A segment. Layouts saved before had more options here (a row of icons,
/// hide in icons, a line above, a title button); they load without them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub show_title: bool,
    #[serde(default)]
    pub collapsible: bool,
    #[serde(default)]
    pub collapsed: bool,
    /// Folded, its title says how many pieces it holds, with a dot when one
    /// of them wants the user.
    #[serde(default = "yes")]
    pub peek: bool,
    #[serde(default)]
    pub items: Vec<Item>,
}

impl Section {
    pub fn new(title: &str, pieces: Vec<Piece>) -> Self {
        Section {
            title: title.into(),
            mode: Mode::List,
            show_title: false,
            collapsible: false,
            collapsed: false,
            peek: true,
            items: pieces.into_iter().map(Item::new).collect(),
        }
    }

    /// A strip of tiles at the window's edge.
    pub fn strip(title: &str, pieces: Vec<Piece>) -> Self {
        Section {
            mode: Mode::Strip,
            ..Section::new(title, pieces)
        }
    }

    /// Whether it scrolls with its scrolling neighbours, rather than staying
    /// on screen: the lists that grow (projects, what is active) and groups
    /// that fold do.
    pub fn scrolls(&self) -> bool {
        self.mode == Mode::List
            && (self.collapsible
                || self
                    .items
                    .iter()
                    .any(|i| matches!(i.piece, Piece::Projects { .. } | Piece::Active)))
    }

    /// Its title has a New button: the titled segment of projects.
    pub fn has_new_button(&self) -> bool {
        self.show_title
            && self
                .items
                .iter()
                .any(|i| matches!(i.piece, Piece::Projects { .. }))
    }

    /// Where Inbox sits right before or after Search: the two then share a
    /// row, Inbox as a small button at the end of the search box. Returns
    /// the index of Search, then of Inbox.
    pub fn inbox_by_search(&self) -> Option<(usize, usize)> {
        let search = self.items.iter().position(|i| i.piece == Piece::Search)?;
        let is_inbox = |i: usize| {
            self.items
                .get(i)
                .is_some_and(|it| it.piece == Piece::view(View::Inbox))
        };
        [search + 1, search.wrapping_sub(1)]
            .into_iter()
            .find(|&i| is_inbox(i))
            .map(|inbox| (search, inbox))
    }

    fn titled(mut self) -> Self {
        self.show_title = true;
        self
    }

    fn folding(mut self, collapsed: bool) -> Self {
        self.show_title = true;
        self.collapsible = true;
        self.collapsed = collapsed;
        self
    }
}

/// A segment's title as drawn. Saved titles stay English, so a layout still
/// matches its preset after the language changes; the presets' titles are
/// translated here, and one the person typed shows as typed.
// Until the rail and Arrange draw titles with it; then drop this.
pub fn shown_title(saved: &str) -> SharedString {
    preset_title(saved).map_or_else(|| SharedString::from(saved.to_string()), Text::get)
}

/// The text of a title a preset saves, by its English.
fn preset_title(saved: &str) -> Option<Text> {
    Some(match saved {
        "Top" => Text::Key("sidebar-segment-top"),
        "Account" => Text::Key("sidebar-segment-account"),
        "Active" => Text::Key("sidebar-segment-active"),
        "Projects" => Text::Key("sidebar-segment-projects"),
        "Views" => Text::Key("sidebar-segment-views"),
        "Strip" => Text::Key("sidebar-segment-strip"),
        "Sessions" => Text::Key("sidebar-segment-sessions"),
        "New" => Text::Key("sidebar-segment-new"),
        _ => return None,
    })
}

/// An item's place: its segment, and its index in it.
pub type Path = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Sessions that need the user on top, then every project with its
    /// sessions, three views by name and the rest in More views. The default.
    NeedsYou,
    /// The open project and its environments; three views by name, the
    /// rest in More views.
    Switcher,
    /// Views as tiles in a thin strip, the sessions in a panel beside it.
    ViewStrip,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::NeedsYou, Preset::Switcher, Preset::ViewStrip];

    pub fn label(self) -> SharedString {
        match self {
            Preset::NeedsYou => t!("sidebar-preset-needs-you"),
            Preset::Switcher => t!("sidebar-preset-switcher"),
            Preset::ViewStrip => t!("sidebar-preset-view-strip"),
        }
    }

    pub fn blurb(self) -> SharedString {
        match self {
            Preset::NeedsYou => t!("sidebar-preset-needs-you-blurb"),
            Preset::Switcher => t!("sidebar-preset-switcher-blurb"),
            Preset::ViewStrip => t!("sidebar-preset-view-strip-blurb"),
        }
    }

    /// The preset applied over `current`: the preset's layout, with the
    /// look the user chose kept.
    pub fn apply(self, current: &Style) -> Sidebar {
        let mut s = self.layout();
        s.style = *current;
        s
    }

    pub fn layout(self) -> Sidebar {
        let views = |vs: &[View]| vs.iter().map(|v| Piece::view(*v)).collect::<Vec<_>>();
        let projects = Section::new("Projects", vec![Piece::projects()]).titled();
        // Every preset holds the User row: it is where Teams signs in with GitHub.
        let account = |pieces| Section::new("Account", pieces);
        let active = || Section::new("Active", vec![Piece::active()]);
        let sections = match self {
            // Needs you is the Active piece in the session tree: what waits
            // or failed goes up there and leaves its project meanwhile.
            Preset::NeedsYou => vec![
                Section::new(
                    "Top",
                    vec![
                        Piece::WorkChats,
                        Piece::Search,
                        Piece::view(View::Inbox),
                        Piece::view(View::Teams),
                    ],
                ),
                active(),
                projects,
                Section::new(
                    "Views",
                    [
                        views(&[
                            #[cfg(feature = "coderlabs")]
                            View::Tasks,
                            View::Runs,
                            View::Branches,
                            View::GitHub,
                        ]),
                        vec![Piece::MoreViews],
                    ]
                    .concat(),
                ),
                account(vec![
                    Piece::User,
                    Piece::usage_line(),
                    Piece::Help,
                    Piece::Settings,
                ]),
            ],
            Preset::Switcher => vec![
                Section::new(
                    "Top",
                    vec![
                        Piece::WorkChats,
                        Piece::Search,
                        Piece::view(View::Inbox),
                        Piece::view(View::Teams),
                    ],
                ),
                active(),
                Section::new(
                    "Projects",
                    vec![Piece::Projects {
                        envs: true,
                        changes: true,
                        only_open: true,
                    }],
                ),
                // The most used views by name; the rest wait in More views.
                Section::new(
                    "Views",
                    [
                        views(&[
                            #[cfg(feature = "coderlabs")]
                            View::Tasks,
                            View::Runs,
                            View::Branches,
                            View::GitHub,
                        ]),
                        vec![Piece::MoreViews],
                    ]
                    .concat(),
                ),
                account(vec![
                    Piece::User,
                    Piece::usage_line(),
                    Piece::Help,
                    Piece::Settings,
                ]),
            ],
            // Every view a click away in the strip; the panel beside it holds
            // only the sessions, so Ctrl+B can hide it and keep the views.
            Preset::ViewStrip => vec![
                Section::strip(
                    "Strip",
                    [
                        vec![Piece::Sessions, Piece::view(View::Inbox)],
                        views(&[
                            View::Teams,
                            #[cfg(feature = "coderlabs")]
                            View::Tasks,
                            View::Runs,
                            View::Branches,
                            View::GitHub,
                            View::Notes,
                        ]),
                        vec![
                            Piece::MoreViews,
                            Piece::usage_line(),
                            Piece::Settings,
                            Piece::User,
                        ],
                    ]
                    .concat(),
                ),
                active(),
                Section::new("Sessions", vec![Piece::WorkChats, Piece::projects()]),
                Section::new("New", vec![Piece::NewSession]),
            ],
        };
        Sidebar {
            style: Style::default(),
            sections,
            known: View::ALL.to_vec(),
            offered_active: true,
            offered_help: true,
            offered_user: true,
            offered_chats: true,
            switcher_offered: true,
            left_switcher: true,
            trial_of: None,
        }
    }
}

/// The presets Arakun had before it kept three, as they were saved. A
/// layout still laid out as one moves to Needs you first: nobody arranged
/// it. Its style stays, so one saved as Icons stays narrowed to icons.
fn retired_presets() -> Vec<Vec<Section>> {
    let views = |vs: &[View]| vs.iter().map(|v| Piece::view(*v)).collect::<Vec<_>>();
    let more = [
        View::Notes,
        View::Memory,
        View::Usage,
        View::Marketplace,
        #[cfg(feature = "cloudflare")]
        View::Cloudflare,
        #[cfg(feature = "posthog")]
        View::PostHog,
        View::Linear,
        View::Doop,
        #[cfg(feature = "coderlabs")]
        View::Site,
        View::Artifacts,
        View::Phone,
        View::Servers,
        View::Automations,
        #[cfg(feature = "team")]
        View::Team,
    ];
    let projects = || Section::new("Projects", vec![Piece::projects()]).titled();
    let account = |pieces| Section::new("Account", pieces);
    let active = || Section::new("Active", vec![Piece::active()]);
    vec![
        // Focused
        vec![
            Section::new(
                "Top",
                vec![
                    Piece::Search,
                    Piece::view(View::Inbox),
                    Piece::view(View::Teams),
                ],
            ),
            active(),
            projects(),
            Section::new(
                "Tools",
                views(
                    &[
                        &[
                            #[cfg(feature = "coderlabs")]
                            View::Tasks,
                            View::Runs,
                            View::Branches,
                            View::GitHub,
                        ][..],
                        &more,
                    ]
                    .concat(),
                ),
            )
            .folding(true),
            account(vec![
                Piece::usage(),
                Piece::User,
                Piece::Help,
                Piece::Settings,
            ]),
        ],
        // Developer
        vec![
            Section::new(
                "Top",
                vec![
                    Piece::Search,
                    Piece::view(View::Inbox),
                    Piece::view(View::Teams),
                    #[cfg(feature = "coderlabs")]
                    Piece::view(View::Tasks),
                ],
            ),
            active(),
            projects(),
            Section::new("Git", views(&[View::Runs, View::Branches, View::GitHub])).titled(),
            Section::new("More", views(&more)).folding(true),
            account(vec![
                Piece::usage(),
                Piece::User,
                Piece::Help,
                Piece::Settings,
            ]),
        ],
        // Notion
        vec![
            Section::new(
                "Top",
                vec![
                    Piece::User,
                    Piece::Search,
                    Piece::view(View::Inbox),
                    Piece::view(View::Teams),
                ],
            ),
            Section::new(
                "Pinned",
                views(&[
                    View::Notes,
                    #[cfg(feature = "coderlabs")]
                    View::Tasks,
                ]),
            )
            .folding(false),
            active(),
            projects(),
            Section::new(
                "More",
                views(&[&[View::Runs, View::Branches, View::GitHub][..], &more[1..]].concat()),
            )
            .folding(true),
            Section::new("Bottom", vec![Piece::Help, Piece::Settings]),
        ],
        // Compact
        {
            vec![
                Section::new(
                    "Top",
                    vec![
                        Piece::Search,
                        Piece::view(View::Inbox),
                        Piece::view(View::Teams),
                    ],
                ),
                active(),
                projects(),
                // Folded to icons these go to More views too, so the
                // strip is the projects.
                Section::new(
                    "Views",
                    [
                        views(&[
                            #[cfg(feature = "coderlabs")]
                            View::Tasks,
                            View::Runs,
                            View::Branches,
                            View::GitHub,
                            View::Notes,
                        ]),
                        vec![Piece::MoreViews],
                    ]
                    .concat(),
                ),
                account(vec![Piece::User, Piece::Help, Piece::Settings]),
            ]
        },
        // Inbox sits by Search, where it shares the search box's row.
        // Everything
        vec![
            Section::new(
                "Top",
                vec![
                    Piece::Search,
                    Piece::view(View::Inbox),
                    Piece::view(View::Teams),
                ],
            ),
            Section::new(
                "Views",
                views(
                    &View::ALL
                        .iter()
                        .copied()
                        .filter(|v| !matches!(v, View::Inbox | View::Teams))
                        .collect::<Vec<_>>(),
                ),
            ),
            active(),
            projects(),
            account(vec![
                Piece::usage(),
                Piece::User,
                Piece::Help,
                Piece::Settings,
            ]),
        ],
    ]
}

/// The Switcher as it was before its views had names: a row of icons at the
/// bottom. A layout saved just so moves to the Switcher of now.
fn icon_grid_switcher() -> Vec<Section> {
    let views = |vs: &[View]| vs.iter().map(|v| Piece::view(*v)).collect::<Vec<_>>();
    let more = [
        View::Notes,
        View::Memory,
        View::Usage,
        View::Marketplace,
        #[cfg(feature = "cloudflare")]
        View::Cloudflare,
        #[cfg(feature = "posthog")]
        View::PostHog,
        View::Linear,
        View::Doop,
        #[cfg(feature = "coderlabs")]
        View::Site,
        View::Artifacts,
        View::Phone,
        View::Servers,
        View::Automations,
        #[cfg(feature = "team")]
        View::Team,
    ];
    let account = |pieces| Section::new("Account", pieces);
    let active = || Section::new("Active", vec![Piece::active()]);
    vec![
        Section::new(
            "Top",
            vec![
                Piece::Search,
                Piece::view(View::Inbox),
                Piece::view(View::Teams),
            ],
        ),
        active(),
        Section::new(
            "Projects",
            vec![Piece::Projects {
                envs: true,
                changes: true,
                only_open: true,
            }],
        ),
        account(vec![Piece::usage(), Piece::User]),
        Section::new(
            "Views",
            [
                views(&[
                    #[cfg(feature = "coderlabs")]
                    View::Tasks,
                    View::Runs,
                    View::Branches,
                    View::GitHub,
                ]),
                views(
                    &more
                        .iter()
                        .copied()
                        .filter(|v| *v != View::Marketplace)
                        .collect::<Vec<_>>(),
                ),
                vec![Piece::view(View::Marketplace), Piece::Help, Piece::Settings],
            ]
            .concat(),
        ),
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sidebar {
    #[serde(default)]
    pub style: Style,
    pub sections: Vec<Section>,
    /// Every view this layout has been offered. A view Arakun adds later is
    /// not in it, so the builder can mark it new instead of forcing it in.
    #[serde(default)]
    pub known: Vec<View>,
    /// The Active list was put in once. A layout saved before it existed gets
    /// it on load; one where the user took it out keeps it out.
    #[serde(default)]
    pub offered_active: bool,
    /// Help was put in once, the same way as the Active list.
    #[serde(default)]
    pub offered_help: bool,
    /// The User row was put in once, the same way: layouts saved before every
    /// preset held it had no way to sign in.
    #[serde(default)]
    pub offered_user: bool,
    /// The Work and Chats tabs were put in once, the same way.
    #[serde(default)]
    pub offered_chats: bool,
    /// The Switcher was offered to this layout and answered. A layout saved
    /// before the Switcher was the default lacks it, so the rail offers it once.
    #[serde(default)]
    pub switcher_offered: bool,
    /// Has met Needs you first as the default. A layout saved as the Switcher
    /// before that moves to it once; one who picks the Switcher later keeps it.
    #[serde(default)]
    pub left_switcher: bool,
    /// The layout from before "Try it" on the Switcher offer, until the user
    /// keeps the Switcher or goes back. Saved with the Switcher so a restart
    /// in between still offers the way back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_of: Option<Box<Sidebar>>,
}

impl Default for Sidebar {
    /// Before anyone arranged it. A layout someone arranged is saved and
    /// keeps its look.
    fn default() -> Self {
        Preset::NeedsYou.layout()
    }
}

impl Sidebar {
    /// The preset the sidebar is laid out as, if it is one.
    pub fn preset(&self) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| {
            let mut sections = p.layout().sections;
            for (expected, current) in sections.iter_mut().zip(&self.sections) {
                // Folding a section in the rail doesn't rearrange it.
                expected.collapsed = current.collapsed;
            }
            sections == self.sections
        })
    }

    pub fn load() -> Self {
        Self::load_from(&file())
    }

    /// The pins `sidebar.json` still holds from before they moved to
    /// `pins.json`. Loading drops them, so the next save ends this.
    pub fn saved_pins() -> Vec<crate::palette::pins::Pin> {
        std::fs::read(file()).map_or_else(|_| Vec::new(), |b| old_pins(&b))
    }

    fn load_from(path: &std::path::Path) -> Self {
        crate::stored::load_with(path, |b| {
            Self::parse(b).ok_or_else(|| "not a sidebar layout".to_string()) // l10n: logged
        })
        .unwrap_or_default()
    }

    pub fn save(&self) {
        self.save_to(&file());
    }

    fn save_to(&self, path: &std::path::Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            crate::stored::write_soon(path, bytes, "could not save the sidebar"); // l10n: logged
        }
    }

    /// Reads a layout, skipping pieces this version does not know (from a
    /// newer Arakun, or edited by hand) instead of dropping it all.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        Self::parse_value(serde_json::from_slice(bytes).ok()?)
    }

    fn parse_value(mut v: serde_json::Value) -> Option<Self> {
        // The layout from before the trial is read the same forgiving way; one
        // that still fails only loses "Go back", not the layout in use.
        let trial_of = v
            .as_object_mut()?
            .remove("trial_of")
            .and_then(Self::parse_value)
            .map(Box::new);
        let sections = v.get_mut("sections")?.as_array_mut()?;
        for s in sections.iter_mut() {
            // A mode from a newer Arakun falls back to the default.
            let unknown_mode = s
                .get("mode")
                .is_some_and(|m| serde_json::from_value::<Mode>(m.clone()).is_err());
            if unknown_mode && let Some(o) = s.as_object_mut() {
                o.remove("mode");
            }
            if let Some(items) = s.get_mut("items").and_then(|i| i.as_array_mut()) {
                items.retain(|i| serde_json::from_value::<Item>(i.clone()).is_ok());
            }
        }
        if let Some(known) = v.get_mut("known").and_then(|k| k.as_array_mut()) {
            known.retain(|k| serde_json::from_value::<View>(k.clone()).is_ok());
        }
        let mut s: Sidebar = serde_json::from_value(v).ok()?;
        s.trial_of = trial_of;
        s.tidy();
        s.leave_icon_grid();
        s.leave_retired_preset();
        // Before the Switcher check: a saved Switcher is one only with them in.
        s.offer_chats();
        s.leave_switcher();
        s.offer_active();
        s.offer_help();
        s.offer_user();
        Some(s)
    }

    /// Whether the rail offers the Switcher: to a layout arranged before it
    /// was the default, not answered yet, and not one already.
    pub fn offers_switcher(&self) -> bool {
        !self.switcher_offered
            && !self.sections.iter().flat_map(|s| &s.items).any(|i| {
                matches!(
                    i.piece,
                    Piece::Projects {
                        only_open: true,
                        ..
                    }
                )
            })
    }

    /// The Switcher on trial, keeping this layout's style. The layout itself
    /// rides along in `trial_of` for "Go back".
    pub fn as_switcher(&self) -> Sidebar {
        let mut s = Preset::Switcher.layout();
        s.style = self.style;
        let mut old = self.clone();
        old.switcher_offered = true;
        old.trial_of = None;
        s.trial_of = Some(Box::new(old));
        s
    }

    #[cfg(test)]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn get(&self, (s, i): Path) -> Option<&Item> {
        self.sections.get(s)?.items.get(i)
    }

    pub fn get_mut(&mut self, (s, i): Path) -> Option<&mut Item> {
        self.sections.get_mut(s)?.items.get_mut(i)
    }

    pub fn find(&self, piece: &Piece) -> Option<Path> {
        self.sections.iter().enumerate().find_map(|(s, sec)| {
            sec.items
                .iter()
                .position(|i| i.piece.same(piece))
                .map(|i| (s, i))
        })
    }

    pub fn has(&self, piece: &Piece) -> bool {
        self.find(piece).is_some()
    }

    /// Whether a segment is a strip of tiles beside the others.
    pub fn has_strip(&self) -> bool {
        self.sections.iter().any(|s| s.mode == Mode::Strip)
    }

    /// Views without a row of their own: what More views lists.
    pub fn hidden_views(&self) -> Vec<View> {
        View::ALL
            .iter()
            .copied()
            .filter(|v| !self.has(&Piece::view(*v)))
            .collect()
    }

    /// Whether `piece` leaves the rail folded to icons for More views, which
    /// lists it then: every view but the Inbox, when More views is placed.
    pub fn folds_away(&self, piece: &Piece) -> bool {
        matches!(piece, Piece::View { view } if *view != View::Inbox) && self.has(&Piece::MoreViews)
    }

    /// What More views lists in the rail folded to icons: the views that
    /// fold away, in the rail's order, then those without a row.
    pub fn folded_views(&self) -> Vec<View> {
        let mut views: Vec<View> = self
            .sections
            .iter()
            .flat_map(|s| &s.items)
            .filter(|i| self.folds_away(&i.piece))
            .filter_map(|i| match i.piece {
                Piece::View { view } => Some(view),
                _ => None,
            })
            .collect();
        views.extend(self.hidden_views());
        views
    }

    /// A view this layout has never offered.
    pub fn is_new(&self, view: View) -> bool {
        !self.known.contains(&view)
    }

    /// Marks every view as offered but `hidden`: a view the rail can't show
    /// yet stays new, so it is placed once it can (Teams, before the server
    /// lets the account in).
    pub fn mark_known(&mut self, hidden: &[View]) -> bool {
        let before = self.known.len();
        for &v in View::ALL {
            if !self.known.contains(&v) && !hidden.contains(&v) {
                self.known.push(v);
            }
        }
        self.known.len() != before
    }

    pub fn remove(&mut self, (s, i): Path) -> Option<Item> {
        let items = &mut self.sections.get_mut(s)?.items;
        (i < items.len()).then(|| items.remove(i))
    }

    /// Puts an item at `to` (index may be the segment's length, for last).
    /// A piece already in the rail moves instead of showing twice.
    pub fn insert(&mut self, item: Item, to: Path) -> bool {
        if to.0 >= self.sections.len() {
            return false;
        }
        let to = match self.find(&item.piece) {
            Some(from) => {
                self.remove(from);
                shift(to, from)
            }
            None => to,
        };
        let items = &mut self.sections[to.0].items;
        items.insert(to.1.min(items.len()), item);
        true
    }

    pub fn move_item(&mut self, from: Path, to: Path) -> bool {
        if to.0 >= self.sections.len() {
            return false;
        }
        let Some(item) = self.remove(from) else {
            return false;
        };
        let to = shift(to, from);
        let items = &mut self.sections[to.0].items;
        items.insert(to.1.min(items.len()), item);
        true
    }

    /// Where a new piece goes when nobody said where: the segment with the
    /// most views, else the first scrolling one, else the first. `None` with
    /// no segment at all. Inbox beside Search is part of the search box, not
    /// a list of views to add to.
    pub fn home(&self) -> Option<usize> {
        let views = |s: &Section| {
            let by_search = s.inbox_by_search().map(|(_, inbox)| inbox);
            s.items
                .iter()
                .enumerate()
                .filter(|(i, it)| matches!(it.piece, Piece::View { .. }) && Some(*i) != by_search)
                .count()
        };
        // On a tie the first segment wins: max_by_key would take the last.
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, s)| views(s) > 0)
            .min_by_key(|(i, s)| (std::cmp::Reverse(views(s)), *i))
            .map(|(i, _)| i)
            .or_else(|| self.sections.iter().position(Section::scrolls))
            .or((!self.sections.is_empty()).then_some(0))
    }

    /// Puts a view the rail does not hold at the end of its `home`. False
    /// when it is there, or there is no segment to hold it.
    pub fn place(&mut self, view: View) -> bool {
        let piece = Piece::view(view);
        if self.has(&piece) {
            return false;
        }
        let Some(s) = self.home() else {
            return false;
        };
        let end = self.sections[s].items.len();
        self.insert(Item::new(piece), (s, end))
    }

    /// Puts a view the rail does not hold right under Search, after Inbox
    /// when Inbox sits beside it: where the design keeps Team. Without
    /// Search, it goes where `place` puts views. False when it is there.
    pub fn place_after_search(&mut self, view: View) -> bool {
        if self.has(&Piece::view(view)) {
            return false;
        }
        let Some((s, i)) = self.find(&Piece::Search) else {
            return self.place(view);
        };
        let inbox = self.sections[s].inbox_by_search().map(|(_, inbox)| inbox);
        let at = inbox.map_or(i, |inbox| inbox.max(i)) + 1;
        self.insert(Item::new(Piece::view(view)), (s, at))
    }

    /// One of each unique piece.
    /// Puts the Active list in its own segment right above the projects (or
    /// first, with no projects), once per layout.
    fn offer_active(&mut self) {
        if std::mem::replace(&mut self.offered_active, true) || self.has(&Piece::active()) {
            return;
        }
        let at = self
            .find(&Piece::projects())
            .map(|(s, _)| s)
            .unwrap_or(0)
            .min(self.sections.len());
        self.sections
            .insert(at, Section::new("Active", vec![Piece::active()]));
    }

    /// The Switcher saved before its views had names gets them: it was the
    /// default, not something arranged by hand.
    fn leave_icon_grid(&mut self) {
        let old = icon_grid_switcher();
        let same = old.len() == self.sections.len()
            && old.iter().zip(&self.sections).all(|(a, b)| {
                let mut a = a.clone();
                a.collapsed = b.collapsed;
                a == *b
            });
        if same {
            self.sections = Preset::Switcher.layout().sections;
        }
    }

    /// A layout saved as a preset Arakun no longer has moves to Needs you
    /// first, keeping the style and what was folded.
    fn leave_retired_preset(&mut self) {
        let same = |old: &Vec<Section>| {
            old.len() == self.sections.len()
                && old.iter().zip(&self.sections).all(|(a, b)| {
                    let mut a = a.clone();
                    a.collapsed = b.collapsed;
                    a == *b
                })
        };
        if retired_presets().iter().any(same) {
            self.sections = Preset::NeedsYou.layout().sections;
        }
    }

    /// The Switcher as saved before Needs you first was the default moves to
    /// it, keeping the style and what was folded: nobody arranged it. A
    /// Switcher on trial was picked from the offer, so it stays.
    fn leave_switcher(&mut self) {
        if std::mem::replace(&mut self.left_switcher, true) || self.trial_of.is_some() {
            return;
        }
        if self.preset() == Some(Preset::Switcher) {
            self.sections = Preset::NeedsYou.layout().sections;
            // It had the Switcher, so the rail has nothing to offer it.
            self.switcher_offered = true;
        }
    }

    /// Puts Help just before Settings, once per layout. A layout without
    /// Settings was arranged by hand: Help waits in Customize there.
    fn offer_help(&mut self) {
        if std::mem::replace(&mut self.offered_help, true) || self.has(&Piece::Help) {
            return;
        }
        if let Some(at) = self.find(&Piece::Settings) {
            self.insert(Item::new(Piece::Help), at);
        }
    }

    /// Next to Help, as the presets have it, or Settings; with neither, at
    /// the end of the last segment when it is fixed, as the presets' bottom
    /// one is. Under a scrolling list it would sit out of sight.
    fn offer_user(&mut self) {
        if std::mem::replace(&mut self.offered_user, true) || self.has(&Piece::User) {
            return;
        }
        let at = self
            .find(&Piece::Help)
            .or_else(|| self.find(&Piece::Settings))
            .or_else(|| {
                let last = self.sections.len().checked_sub(1)?;
                let section = &self.sections[last];
                (section.mode == Mode::List && !section.scrolls())
                    .then_some((last, section.items.len()))
            });
        if let Some(at) = at {
            self.insert(Item::new(Piece::User), at);
        }
    }

    /// Puts the Work and Chats tabs first in the segment with Search, else
    /// first in the one with the projects, once per layout.
    fn offer_chats(&mut self) {
        if std::mem::replace(&mut self.offered_chats, true) || self.has(&Piece::WorkChats) {
            return;
        }
        let at = self
            .find(&Piece::Search)
            .or_else(|| self.find(&Piece::projects()))
            .map(|(s, _)| (s, 0));
        if let Some(at) = at {
            self.insert(Item::new(Piece::WorkChats), at);
        }
    }

    fn tidy(&mut self) {
        let mut seen: Vec<Piece> = Vec::new();
        for sec in &mut self.sections {
            sec.items.retain(|i| {
                if seen.iter().any(|p| p.same(&i.piece)) {
                    return false;
                }
                seen.push(i.piece.clone());
                true
            });
        }
    }
}

/// Where `to` points once the item at `removed` is gone.
fn shift(to: Path, removed: Path) -> Path {
    if to.0 == removed.0 && removed.1 < to.1 {
        (to.0, to.1 - 1)
    } else {
        to
    }
}

fn file() -> PathBuf {
    crate::paths::store(crate::paths::SIDEBAR)
}

/// The optional tabs turned on in Settings › Tabs. Kept apart from the
/// layout, so a template or an undo in the builder leaves them as they are.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OptionalTabs {
    #[serde(default)]
    pub on: Vec<View>,
}

impl OptionalTabs {
    /// The saved choice. The first time, it keeps what `layout` already
    /// shows for someone who used Arakun before, so an update hides nothing,
    /// and starts with none on a new install. The choice is saved at once.
    pub fn load(layout: &Sidebar) -> Self {
        Self::load_from(&extensions_file(), layout, crate::state::exists())
    }

    fn load_from(path: &std::path::Path, layout: &Sidebar, used_before: bool) -> Self {
        let saved = crate::stored::load_with(path, |b| {
            Self::parse(b).ok_or_else(|| "not a list of tabs".to_string()) // l10n: logged
        });
        if let Some(saved) = saved {
            return saved;
        }
        let first = Self::first(layout, used_before);
        first.save_to(path);
        first
    }

    pub fn save(&self) {
        self.save_to(&extensions_file());
    }

    fn save_to(&self, path: &std::path::Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            crate::stored::write_soon(path, bytes, "could not save the tabs"); // l10n: logged
        }
    }

    /// Skips views this version does not know.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let mut on: Vec<View> = Vec::new();
        for x in v.get("on")?.as_array()? {
            let Ok(view) = serde_json::from_value::<View>(x.clone()) else {
                continue;
            };
            // Once each: "isometric" reads as Artifacts, which may be on too.
            if view.is_optional() && !on.contains(&view) {
                on.push(view);
            }
        }
        Some(OptionalTabs { on })
    }

    fn first(layout: &Sidebar, used_before: bool) -> Self {
        let on = if used_before {
            View::OPTIONAL
                .iter()
                .copied()
                // More views reaches every view without a row of its own.
                .filter(|v| layout.has(&Piece::view(*v)) || layout.has(&Piece::MoreViews))
                .collect()
        } else {
            Vec::new()
        };
        OptionalTabs { on }
    }

    /// Whether the rail shows `view`: always for the core, and for an
    /// optional tab once it is on.
    pub fn shows(&self, view: View) -> bool {
        !view.is_optional() || self.on.contains(&view)
    }

    /// Turns an optional tab on or off. False when nothing changed.
    pub fn set(&mut self, view: View, on: bool) -> bool {
        if !view.is_optional() || self.on.contains(&view) == on {
            return false;
        }
        if on {
            self.on.push(view);
        } else {
            self.on.retain(|v| *v != view);
        }
        true
    }
}

/// The tabs whose contents moved into the Session tab, Needs you and the
/// start screen, as their saved names.
const RETIRING: [(&str, &str); 4] = [
    ("github", "github"),
    ("linear", "linear"),
    ("artifacts", "artifacts"),
    // An older name of the Artifacts tab.
    ("isometric", "artifacts"),
];

/// Which of the retiring tabs were on, and whether the notice about them
/// was closed. Read from the raw files, not through `View`: once the views
/// are gone, parsing skips them and nothing else remembers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredTabs {
    #[serde(default)]
    pub on: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
}

impl RetiredTabs {
    /// Adds the retiring tabs `tabs` (the optional tabs file) has on. Never
    /// removes one, and stops once the notice was closed. True when it
    /// learned something.
    fn note(&mut self, tabs: &[u8]) -> bool {
        if self.told {
            return false;
        }
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(tabs) else {
            return false;
        };
        let mut learned = false;
        for name in v["on"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str())
        {
            let Some((_, tab)) = RETIRING.iter().find(|(saved, _)| *saved == name) else {
                continue;
            };
            if !self.on.iter().any(|t| t == tab) {
                self.on.push(tab.to_string());
                learned = true;
            }
        }
        learned
    }

    /// Notes the retiring tabs on now, at every launch until the notice
    /// was closed.
    pub fn remember() -> Self {
        let path = crate::paths::store(crate::paths::RETIRED_TABS);
        let mut it: Self = crate::stored::load_with(&path, |b| {
            serde_json::from_slice(b).map_err(|e| e.to_string())
        })
        .unwrap_or_default();
        if let Ok(tabs) = std::fs::read(extensions_file())
            && it.note(&tabs)
        {
            it.save();
        }
        it
    }

    pub fn save(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            crate::stored::write_soon(
                &crate::paths::store(crate::paths::RETIRED_TABS),
                bytes,
                "could not save the retired tabs", // l10n: logged
            );
        }
    }
}

fn extensions_file() -> PathBuf {
    crate::paths::store(crate::paths::EXTENSIONS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(s: &Sidebar) -> Vec<String> {
        s.sections
            .iter()
            .map(|sec| {
                format!(
                    "{}[{}]",
                    sec.title,
                    sec.items
                        .iter()
                        .map(|i| i.name())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect()
    }

    fn small() -> Sidebar {
        Sidebar {
            style: Style::default(),
            sections: vec![
                Section::new("A", vec![Piece::Search, Piece::view(View::Inbox)]),
                Section::new("B", vec![Piece::projects(), Piece::view(View::Runs)]),
                Section::new("C", vec![Piece::Settings]),
            ],
            known: View::ALL.to_vec(),
            offered_active: true,
            offered_help: true,
            offered_user: true,
            offered_chats: true,
            switcher_offered: false,
            left_switcher: true,
            trial_of: None,
        }
    }

    #[test]
    fn the_default_names_three_views_and_keeps_the_rest_in_more_views() {
        let s = Sidebar::default();
        assert_eq!(s.style, Style::default());
        let views = &s.sections[s.find(&Piece::MoreViews).unwrap().0];
        assert_eq!(
            views.items.iter().map(|i| i.name()).collect::<Vec<_>>(),
            [
                #[cfg(feature = "coderlabs")]
                "Tasks",
                "Runs",
                "Branches",
                "GitHub",
                "More views",
            ]
        );
        // An optional tab turned on in Settings › Tabs shows without a trip to
        // the builder: in More views.
        for v in [View::Notes, View::Marketplace, View::Linear, View::Usage] {
            assert!(s.hidden_views().contains(&v), "{v:?}");
        }
        assert!(!s.hidden_views().contains(&View::Runs));
        // Plan usage is one line, in Settings' segment.
        let at = s.find(&Piece::usage()).unwrap();
        assert_eq!(s.get(at).unwrap().piece, Piece::usage_line());
        assert_eq!(s.find(&Piece::Settings).unwrap().0, at.0);
    }

    #[test]
    fn a_fresh_sidebar_starts_with_needs_you_first() {
        let s = Sidebar::default();
        assert_eq!(s.preset(), Some(Preset::NeedsYou));
        assert_eq!(
            Sidebar::load_from(std::path::Path::new("/nonexistent/sidebar.json")),
            s
        );
        // Needs you sits above the projects, which list every project.
        let active = s.find(&Piece::active()).unwrap().0;
        let projects = s.find(&Piece::projects()).unwrap();
        assert!(active < projects.0);
        assert_eq!(s.get(projects).unwrap().piece, Piece::projects());
        assert_eq!(Preset::ALL[0], Preset::NeedsYou, "listed first");
    }

    /// A layout as saved before `left_switcher` existed.
    fn saved_before_needs_you(mut s: Sidebar) -> Vec<u8> {
        let mut v = serde_json::to_value(&s).unwrap();
        v.as_object_mut().unwrap().remove("left_switcher");
        s.left_switcher = false;
        serde_json::to_vec(&v).unwrap()
    }

    #[test]
    fn the_old_default_becomes_needs_you_first() {
        let mut old = Preset::Switcher.layout();
        old.style.side = Side::Right;
        old.sections[1].collapsed = true;
        let s = Sidebar::parse(&saved_before_needs_you(old)).unwrap();
        assert_eq!(s.preset(), Some(Preset::NeedsYou));
        assert_eq!(s.style.side, Side::Right, "the look stays");
        assert!(s.left_switcher);
        assert!(!s.offers_switcher());
        // The icon grid of before it went the same way.
        let mut grid = Preset::Switcher.layout();
        grid.sections = icon_grid_switcher();
        let s = Sidebar::parse(&saved_before_needs_you(grid)).unwrap();
        assert_eq!(s.preset(), Some(Preset::NeedsYou));
    }

    #[test]
    fn a_layout_of_ones_own_stays_as_it_is() {
        // Arranged by hand from the Switcher.
        let mut mine = Preset::Switcher.layout();
        mine.sections[0].items.pop();
        let s = Sidebar::parse(&saved_before_needs_you(mine.clone())).unwrap();
        assert_eq!(s.sections, mine.sections);
        // Another preset.
        let strip = Preset::ViewStrip.layout();
        let s = Sidebar::parse(&saved_before_needs_you(strip.clone())).unwrap();
        assert_eq!(s.sections, strip.sections);
        // The Switcher picked once Needs you first was the default.
        let picked = Preset::Switcher.layout();
        let s = Sidebar::parse(picked.to_json().as_bytes()).unwrap();
        assert_eq!(s.preset(), Some(Preset::Switcher));
        // The Switcher on trial from the offer: "Go back" still leads home.
        let trial = small().as_switcher();
        let s = Sidebar::parse(&saved_before_needs_you(trial)).unwrap();
        assert_eq!(s.preset(), Some(Preset::Switcher));
        assert!(s.trial_of.is_some());
    }

    #[test]
    fn a_saved_icon_grid_switcher_gets_named_views() {
        let mut old = Preset::Switcher.layout();
        old.sections = icon_grid_switcher();
        old.style.side = Side::Right;
        let s = Sidebar::parse(old.to_json().as_bytes()).unwrap();
        assert_eq!(s.sections, Preset::Switcher.layout().sections);
        assert_eq!(s.style.side, Side::Right);
        // One arranged by hand keeps its views.
        old.sections[4].items.pop();
        let s = Sidebar::parse(old.to_json().as_bytes()).unwrap();
        assert!(!s.has(&Piece::MoreViews));
    }

    #[test]
    fn a_usage_card_saved_before_the_line_stays_a_card() {
        let json = br#"{"sections":[{"items":[{"type":"usage"},{"type":"more_views"}]}]}"#;
        let s = Sidebar::parse(json).unwrap();
        let (sec, at) = s.find(&Piece::usage()).unwrap();
        assert_eq!(s.get((sec, at)).unwrap().piece, Piece::usage());
        assert_eq!(s.get((sec, at + 1)).unwrap().piece, Piece::MoreViews);
        // The card and the line are one piece: placing one moves the other.
        assert!(Piece::usage().same(&Piece::usage_line()));
    }

    #[test]
    fn a_segment_saved_with_the_old_options_and_pieces_loads_without_them() {
        let json = br#"{"sections":[
            {"title":"A","mode":"fixed","row":true,"line_above":true,
             "hide_in_icons":true,"action":"add_project","items":[
                {"type":"settings"},{"type":"separator"},
                {"type":"title","text":"Hi"},{"type":"spacer"}]},
            {"title":"B","mode":"scroll","items":[{"type":"projects"}]}
        ],"offered_active":true,"offered_help":true,"offered_user":true}"#;
        let s = Sidebar::parse(json).unwrap();
        let a = s.sections.iter().find(|x| x.title == "A").unwrap();
        let b = s.sections.iter().find(|x| x.title == "B").unwrap();
        assert_eq!(a.mode, Mode::List);
        assert_eq!(a.items, vec![Item::new(Piece::Settings)]);
        assert!(!a.scrolls());
        assert_eq!(b.mode, Mode::List);
        assert!(b.scrolls(), "projects scroll");
    }

    #[test]
    fn the_titled_projects_have_a_new_button() {
        let s = Sidebar::default();
        let with: Vec<&str> = s
            .sections
            .iter()
            .filter(|x| x.has_new_button())
            .map(|x| x.title.as_str())
            .collect();
        assert_eq!(with, ["Projects"]);
        // The Switcher's projects have no title, so no button.
        assert!(
            !Preset::Switcher
                .layout()
                .sections
                .iter()
                .any(Section::has_new_button)
        );
    }

    #[test]
    fn items_move_within_and_across_segments() {
        let mut s = small();
        assert!(s.move_item((1, 1), (1, 0)));
        assert_eq!(
            names(&s),
            ["A[Search,Inbox]", "B[Runs,Projects]", "C[Settings]"]
        );
        // Down past itself lands where it was aimed.
        assert!(s.move_item((0, 0), (0, 2)));
        assert_eq!(
            names(&s),
            ["A[Inbox,Search]", "B[Runs,Projects]", "C[Settings]"]
        );
        assert!(s.move_item((2, 0), (0, 0)));
        assert_eq!(
            names(&s),
            ["A[Settings,Inbox,Search]", "B[Runs,Projects]", "C[]"]
        );
    }

    #[test]
    fn a_piece_moves_instead_of_doubling() {
        let mut s = small();
        assert!(s.insert(Item::new(Piece::view(View::Runs)), (0, 0)));
        assert_eq!(
            names(&s),
            ["A[Runs,Search,Inbox]", "B[Projects]", "C[Settings]"]
        );
    }

    #[test]
    fn old_pins_leave_the_layout_for_pins_json() {
        let json = br#"{"sections":[{"title":"A","items":[
            {"type":"pin","pin":{"kind":"command","title":"Build","command":"make"}},
            {"type":"search"},
            {"type":"pin","label":"Our docs","pin":{"kind":"url","title":"Docs","url":"https://example.com"}}
        ]}],"offered_active":true,
        "trial_of":{"sections":[{"items":[
            {"type":"pin","pin":{"kind":"file","title":"a.rs","path":"/p/a.rs"}}
        ]}]}}"#;
        let keys: Vec<_> = old_pins(json)
            .iter()
            .map(|p| (p.key(), p.label.clone()))
            .collect();
        assert_eq!(
            keys,
            [
                ("shell:make".to_string(), "Build".to_string()),
                ("url:https://example.com".into(), "Our docs".into()),
                ("file:/p/a.rs".into(), "a.rs".into()),
            ]
        );
        // The layout itself reads without them.
        let s = Sidebar::parse(json).unwrap();
        assert!(s.has(&Piece::Search));
        assert!(old_pins(s.to_json().as_bytes()).is_empty());
        assert!(old_pins(b"{nope").is_empty());
    }

    #[test]
    fn a_segment_saved_before_peek_shows_what_is_inside() {
        let json = br#"{"sections":[{"title":"Tools","collapsible":true,"collapsed":true,"items":[{"type":"settings"}]}]}"#;
        let s = Sidebar::parse(json).unwrap();
        let tools = s.sections.iter().find(|x| x.title == "Tools").unwrap();
        assert!(tools.peek);
        let json =
            br#"{"sections":[{"title":"Tools","peek":false,"items":[{"type":"settings"}]}]}"#;
        let s = Sidebar::parse(json).unwrap();
        assert!(!s.sections.iter().find(|x| x.title == "Tools").unwrap().peek);
    }

    #[test]
    fn a_layout_survives_unknown_pieces_and_duplicates() {
        let json = br#"{"style":{"variant":"floating","side":"right","glow":3},"sections":[
            {"title":"A","items":[{"type":"view","view":"inbox"},{"type":"hologram"},{"type":"view","view":"teleporter"}]},
            {"title":"B","mode":"fixed","items":[{"type":"view","view":"inbox","label":"Mail"},{"type":"projects"}]}
        ],"known":["inbox","teleporter"]}"#;
        let s = Sidebar::parse(json).unwrap();
        // A layout from before the Active list gets it once, over the
        // projects, and the tabs head them, with no Search to sit by. The
        // User row would sit out of sight under the projects, so it waits in
        // Customize.
        assert_eq!(
            names(&s),
            ["A[Inbox]", "Active[Active]", "B[Work and Chats,Projects]"]
        );
        assert_eq!(s.style.variant, Variant::Floating);
        assert_eq!(s.style.side, Side::Right);
        assert!(s.style.badges);
        assert!(s.is_new(View::Phone));
        // One word in the file, where snake_case would split it.
        assert_eq!(serde_json::to_string(&View::GitHub).unwrap(), "\"github\"");
    }

    #[test]
    fn the_active_list_is_offered_once() {
        let mut s = small();
        s.offered_active = false;
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert_eq!(
            names(&s),
            [
                "A[Search,Inbox]",
                "Active[Active]",
                "B[Projects,Runs]",
                "C[Settings]"
            ]
        );
        // Taken out, it stays out.
        let mut s = s;
        s.remove((1, 0));
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert!(!s.has(&Piece::active()));
        // An old file that already holds it does not get a second one.
        let json =
            br#"{"sections":[{"title":"A","items":[{"type":"active"},{"type":"projects"}]}],"offered_chats":true}"#;
        let s = Sidebar::parse(json).unwrap();
        assert_eq!(names(&s), ["A[Active,Projects]"]);
        assert_eq!(s.get((0, 0)).unwrap().piece, Piece::Active);
    }

    #[test]
    fn help_is_offered_once_next_to_settings() {
        let mut s = small();
        s.offered_help = false;
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert_eq!(
            names(&s),
            ["A[Search,Inbox]", "B[Projects,Runs]", "C[Help,Settings]"]
        );
        // Taken out, it stays out.
        let mut s = s;
        s.remove((2, 0));
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert!(!s.has(&Piece::Help));
        // A saved preset is still that preset once Help is in.
        let mut old = Preset::NeedsYou.layout();
        let at = old.find(&Piece::Help).unwrap();
        old.remove(at);
        old.offered_help = false;
        let s = Sidebar::parse(old.to_json().as_bytes()).unwrap();
        assert_eq!(s.preset(), Some(Preset::NeedsYou));
    }

    #[test]
    fn the_work_and_chats_tabs_are_offered_once() {
        let mut s = small();
        s.offered_chats = false;
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert_eq!(
            names(&s),
            [
                "A[Work and Chats,Search,Inbox]",
                "B[Projects,Runs]",
                "C[Settings]"
            ]
        );
        // Taken out, they stay out.
        let mut s = s;
        s.remove((0, 0));
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert!(!s.has(&Piece::WorkChats));
        // Without Search, they head the projects' segment.
        let mut s = small();
        s.remove((0, 0));
        s.offered_chats = false;
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert_eq!(s.find(&Piece::WorkChats), Some((1, 0)));
    }

    #[test]
    fn every_preset_saved_before_chats_is_still_that_preset() {
        for preset in Preset::ALL {
            let mut old = preset.layout();
            let at = old.find(&Piece::WorkChats).unwrap();
            old.remove(at);
            old.offered_chats = false;
            // A Switcher saved before the move to Needs you first still moves.
            old.left_switcher = preset != Preset::Switcher;
            let s = Sidebar::parse(old.to_json().as_bytes()).unwrap();
            let expected = if preset == Preset::Switcher {
                Preset::NeedsYou
            } else {
                preset
            };
            assert_eq!(s.preset(), Some(expected), "{preset:?}");
        }
    }

    #[test]
    fn the_user_row_is_offered_once_next_to_help() {
        let mut s = small();
        s.offered_user = false;
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert_eq!(
            names(&s),
            ["A[Search,Inbox]", "B[Projects,Runs]", "C[User,Settings]"]
        );
        // Taken out, it stays out.
        let mut s = s;
        s.remove((2, 0));
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        assert!(!s.has(&Piece::User));
    }

    #[test]
    fn a_layout_saved_as_a_retired_preset_moves_to_needs_you_first() {
        let retired = retired_presets();
        assert_eq!(retired.len(), 5);
        for sections in retired {
            let mut old = Sidebar {
                sections,
                ..Sidebar::default()
            };
            old.style.collapse = Collapse::Icons;
            old.style.side = Side::Right;
            let s = Sidebar::parse(old.to_json().as_bytes()).unwrap();
            assert_eq!(s.preset(), Some(Preset::NeedsYou));
            // Its style stays: one saved as Icons stays narrowed.
            assert_eq!(s.style, old.style);
        }
        // One arranged by hand from it stays as it is.
        let mut mine = Sidebar {
            sections: retired_presets().swap_remove(0),
            ..Sidebar::default()
        };
        mine.sections[0].items.pop();
        let s = Sidebar::parse(mine.to_json().as_bytes()).unwrap();
        assert_eq!(s.sections, mine.sections);
    }

    #[test]
    fn every_preset_can_sign_in() {
        for p in Preset::ALL {
            assert!(p.layout().has(&Piece::User), "{}", p.label());
        }
    }

    #[test]
    fn presets_round_trip() {
        for p in Preset::ALL {
            let s = p.layout();
            assert_eq!(
                Sidebar::parse(s.to_json().as_bytes()),
                Some(s.clone()),
                "{}",
                p.label()
            );
            assert!(s.has(&Piece::projects()), "{}", p.label());
            // Every view once at most: a preset can't show one twice.
            let views: Vec<_> = s
                .sections
                .iter()
                .flat_map(|x| &x.items)
                .filter(|i| matches!(i.piece, Piece::View { .. }))
                .collect();
            assert_eq!(
                views.len(),
                View::ALL
                    .iter()
                    .filter(|v| s.has(&Piece::view(**v)))
                    .count(),
                "{}",
                p.label()
            );
        }
    }

    #[test]
    fn folding_or_unfolding_sections_keeps_the_preset() {
        for preset in Preset::ALL {
            let mut sidebar = preset.layout();
            for section in sidebar.sections.iter_mut().filter(|s| s.collapsible) {
                section.collapsed = !section.collapsed;
            }
            assert_eq!(sidebar.preset(), Some(preset), "{}", preset.label());
        }
    }

    #[test]
    fn rearranging_or_editing_sections_and_items_loses_the_preset() {
        fn after(edit: impl FnOnce(&mut Vec<Section>)) -> Option<Preset> {
            let mut sidebar = Preset::NeedsYou.layout();
            edit(&mut sidebar.sections);
            sidebar.preset()
        }
        assert_eq!(after(|_| {}), Some(Preset::NeedsYou));
        assert_eq!(after(|s| s.swap(0, 1)), None);
        assert_eq!(after(|s| s.truncate(s.len() - 1)), None);
        assert_eq!(after(|s| s[2].show_title = false), None);
        assert_eq!(after(|s| s[0].items.swap(0, 1)), None);
    }

    #[test]
    fn an_item_saved_with_a_name_emoji_or_counter_loads_as_the_piece() {
        let json = br#"{"sections": [{"items": [
            {"type": "view", "view": "runs", "label": "Mine", "emoji": "x",
             "badge": "dot", "only_when_busy": true}
        ]}]}"#;
        let s = Sidebar::parse(json).expect("parses");
        let at = s.find(&Piece::view(View::Runs)).expect("kept");
        assert_eq!(s.get(at), Some(&Item::new(Piece::view(View::Runs))));
        assert_eq!(s.get(at).map(Item::name).as_deref(), Some("Runs"));
    }

    #[test]
    fn the_core_views_are_not_optional() {
        for v in [View::Inbox, View::Runs, View::Branches, View::Marketplace] {
            assert!(!v.is_optional(), "{}", v.label());
        }
        assert!(View::OPTIONAL.iter().all(|v| View::ALL.contains(v)));
    }

    #[test]
    fn an_update_keeps_the_tabs_a_rail_had() {
        let mut layout = small();
        layout.insert(Item::new(Piece::view(View::Doop)), (1, 0));
        let before = OptionalTabs::first(&layout, true);
        assert_eq!(before.on, [View::Doop]);
        assert!(before.shows(View::Doop));
        assert!(!before.shows(View::Linear));
        // The core shows whether or not anything is on.
        assert!(before.shows(View::Runs));

        // More views holds every view: the default from before kept them all.
        let kept = OptionalTabs::first(&Sidebar::default(), true);
        assert_eq!(kept.on, View::OPTIONAL);

        let new = OptionalTabs::first(&Sidebar::default(), false);
        assert!(new.on.is_empty());
        assert!(View::OPTIONAL.iter().all(|v| !new.shows(*v)));
        assert!(new.shows(View::Marketplace));
    }

    #[test]
    fn a_layout_with_the_isometric_tab_opens_artifacts() {
        // What a version with the Isometric tab saved: the view in a section,
        // in `known`, and turned on.
        let old = br#"{"sections":[{"title":"Views","items":[
            {"type":"view","view":"runs"},
            {"type":"view","view":"isometric"},
            {"type":"view","view":"artifacts"}
        ]}],"known":["runs","isometric"]}"#;
        let s = Sidebar::parse(old).expect("the old layout still loads");
        // Both views were in the rail: Artifacts stays, once.
        assert_eq!(names(&s).join(" ").matches("Artifacts").count(), 1);
        assert!(s.has(&Piece::view(View::Artifacts)));
        assert!(s.known.contains(&View::Artifacts));
        // Saved again, it says artifacts.
        assert!(!s.to_json().contains("isometric"));

        let on = OptionalTabs::parse(br#"{"on":["isometric","linear"]}"#).unwrap();
        assert_eq!(on.on, [View::Artifacts, View::Linear]);
        // Both were on: Artifacts stays on, once.
        let both = OptionalTabs::parse(br#"{"on":["isometric","artifacts"]}"#).unwrap();
        assert_eq!(both.on, [View::Artifacts]);
    }

    #[test]
    fn linear_is_a_view_you_turn_on() {
        assert!(View::OPTIONAL.contains(&View::Linear));
        assert_eq!(View::Linear.label(), "Linear");
    }

    #[test]
    fn optional_tabs_turn_on_and_off_once() {
        let mut e = OptionalTabs::default();
        assert!(e.set(View::Linear, true));
        assert!(!e.set(View::Linear, true));
        assert!(!e.set(View::Runs, true), "the core is not optional");
        assert_eq!(e.on, [View::Linear]);
        assert!(e.set(View::Linear, false));
        assert!(e.on.is_empty());
    }

    #[test]
    fn saved_tabs_skip_what_this_version_lacks() {
        let e = OptionalTabs::parse(br#"{"on":["doop","teleporter","runs"]}"#).unwrap();
        assert_eq!(e.on, [View::Doop]);
        assert_eq!(
            OptionalTabs::parse(br#"{"on":[]}"#),
            Some(OptionalTabs::default())
        );
        assert_eq!(OptionalTabs::parse(b"{}"), None);
    }

    #[test]
    fn a_view_turned_on_lands_beside_the_other_views() {
        let mut s = small();
        assert!(s.place(View::Doop));
        // Beside Runs: Inbox in A shares the search box's row.
        assert_eq!(
            names(&s),
            ["A[Search,Inbox]", "B[Projects,Runs,Doop]", "C[Settings]"]
        );
        // On a tie the first segment wins.
        let mut tie = small();
        tie.sections[2]
            .items
            .push(Item::new(Piece::view(View::Notes)));
        assert_eq!(tie.home(), Some(1));
        assert!(!s.place(View::Doop), "already there");
        // With no view anywhere, it goes to the first scrolling segment.
        let mut bare = Sidebar {
            style: Style::default(),
            sections: vec![
                Section::new("A", vec![Piece::Search]),
                Section::new("B", vec![Piece::projects()]),
            ],
            known: View::ALL.to_vec(),
            offered_active: true,
            offered_help: true,
            offered_user: true,
            offered_chats: true,
            switcher_offered: false,
            left_switcher: true,
            trial_of: None,
        };
        assert!(bare.place(View::Notes));
        assert_eq!(names(&bare), ["A[Search]", "B[Projects,Notes]"]);
        let mut none = Sidebar {
            style: Style::default(),
            sections: vec![],
            known: vec![],
            offered_active: true,
            offered_help: true,
            offered_user: true,
            offered_chats: true,
            switcher_offered: false,
            left_switcher: true,
            trial_of: None,
        };
        assert!(!none.place(View::Notes));
        // Only fixed segments: the first still takes it, rather than nothing.
        let mut fixed = Sidebar {
            sections: vec![Section::new("A", vec![Piece::Search])],
            ..none
        };
        assert!(fixed.place(View::Notes));
        assert_eq!(names(&fixed), ["A[Search,Notes]"]);
    }

    #[test]
    fn a_new_piece_has_a_home_in_every_preset() {
        // The default layout: the row of views, not the Active list above it.
        let s = Sidebar::default();
        assert_eq!(s.sections[s.home().unwrap()].title, "Views");
        for p in Preset::ALL {
            assert!(p.layout().home().is_some(), "{}", p.label());
        }
    }

    #[test]
    fn team_lands_under_search() {
        let mut s = small();
        assert!(s.place_after_search(View::Teams));
        assert_eq!(
            names(&s),
            ["A[Search,Inbox,Team]", "B[Projects,Runs]", "C[Settings]"]
        );
        assert!(!s.place_after_search(View::Teams), "already there");
        let mut alone = Sidebar {
            style: Style::default(),
            sections: vec![
                Section::new("A", vec![Piece::Settings]),
                Section::new("B", vec![Piece::Search, Piece::view(View::Runs)]),
            ],
            known: View::ALL.to_vec(),
            ..small()
        };
        assert!(alone.place_after_search(View::Teams));
        assert_eq!(names(&alone), ["A[Settings]", "B[Search,Team,Runs]"]);
    }

    #[test]
    fn inbox_joins_search_only_when_next_to_it() {
        let sec = |pieces| Section::new("A", pieces);
        let inbox = || Piece::view(View::Inbox);
        let runs = || Piece::view(View::Runs);
        assert_eq!(
            sec(vec![Piece::Search, inbox()]).inbox_by_search(),
            Some((0, 1))
        );
        assert_eq!(
            sec(vec![runs(), inbox(), Piece::Search]).inbox_by_search(),
            Some((2, 1))
        );
        assert_eq!(
            sec(vec![Piece::Search, runs(), inbox()]).inbox_by_search(),
            None
        );
        assert_eq!(sec(vec![Piece::Search]).inbox_by_search(), None);
        assert_eq!(sec(vec![inbox()]).inbox_by_search(), None);
    }

    #[test]
    fn an_unreadable_layout_is_kept() {
        let dir = crate::stored::tests::scratch("sidebar");
        let path = dir.join("sidebar.json");
        // `sections` is required.
        let edited = r#"{"style":{}}"#;
        std::fs::write(&path, edited).unwrap();
        assert_eq!(Sidebar::load_from(&path), Sidebar::default());
        small().save_to(&path);
        assert_eq!(Sidebar::load_from(&path), small());
        assert_eq!(crate::stored::tests::kept(&path).as_deref(), Some(edited));
        crate::durable::flush();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unreadable_tabs_are_kept_when_the_first_choice_is_saved() {
        let dir = crate::stored::tests::scratch("extensions");
        let path = dir.join("extensions.json");
        std::fs::write(&path, "{}").unwrap();
        let e = OptionalTabs::load_from(&path, &Sidebar::default(), false);
        assert!(e.on.is_empty());
        assert_eq!(OptionalTabs::load_from(&path, &Sidebar::default(), true), e);
        assert_eq!(crate::stored::tests::kept(&path).as_deref(), Some("{}"));
        crate::durable::flush();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_a_layout_from_before_the_switcher_is_offered_it() {
        // A file saved before the flag existed.
        let old = Sidebar::parse(br#"{"sections":[{"items":[{"type":"projects"}]}]}"#).unwrap();
        assert!(old.offers_switcher());
        // A fresh install starts on Needs you first; a template was a choice.
        assert!(!Sidebar::default().offers_switcher());
        assert!(!Preset::ViewStrip.layout().offers_switcher());
        // Saved on the Switcher before the flag existed.
        let mut on = Preset::Switcher.layout();
        on.switcher_offered = false;
        assert!(!on.offers_switcher());
        let mut answered = small();
        answered.switcher_offered = true;
        assert!(!answered.offers_switcher());
    }

    #[test]
    fn the_switcher_keeps_the_style() {
        let mut old = small();
        old.style.side = Side::Right;
        let s = old.as_switcher();
        assert_eq!(s.style.side, Side::Right);
        assert_eq!(s.sections, Preset::Switcher.layout().sections);
        assert!(!s.offers_switcher());
        // The way back survives a save and load, and is answered.
        let s = Sidebar::parse(s.to_json().as_bytes()).unwrap();
        let back = s.trial_of.as_deref().unwrap();
        assert_eq!(back.sections, old.sections);
        assert!(!back.offers_switcher());
        // A piece this version does not know, in either layout, is skipped
        // without losing the layout or the way back.
        let mut v: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        let unknown = serde_json::json!({"type": "from-a-newer-arakun"});
        for path in ["/sections/0/items", "/trial_of/sections/0/items"] {
            v.pointer_mut(path)
                .unwrap()
                .as_array_mut()
                .unwrap()
                .push(unknown.clone());
        }
        let s = Sidebar::parse(v.to_string().as_bytes()).unwrap();
        assert!(s.has(&Piece::view(View::Inbox)));
        assert_eq!(s.trial_of.as_deref().unwrap().sections, old.sections);
    }

    #[test]
    fn folded_to_icons_every_view_but_the_inbox_goes_to_more_views() {
        let s = Preset::Switcher.layout();
        assert!(!s.folds_away(&Piece::view(View::Inbox)));
        assert!(s.folds_away(&Piece::view(View::Runs)));
        assert!(!s.folds_away(&Piece::Search));
        let folded = s.folded_views();
        // The placed ones first, in the rail's order, then the rest.
        let runs = folded.iter().position(|v| *v == View::Runs).unwrap();
        let notes = folded.iter().position(|v| *v == View::Notes).unwrap();
        assert!(runs < notes);
        assert!(!folded.contains(&View::Inbox));
        assert_eq!(folded.len(), View::ALL.len() - 1);
        // Without More views there is nowhere to fold to: the views stay.
        let mut bare = s.clone();
        let at = bare.find(&Piece::MoreViews).unwrap();
        bare.remove(at);
        assert!(!bare.folds_away(&Piece::view(View::Runs)));
    }

    #[test]
    fn a_preset_keeps_the_look() {
        let mine = Style {
            variant: Variant::Floating,
            collapse: Collapse::Icons,
            side: Side::Right,
            density: Density::Compact,
            badges: false,
            ..Style::default()
        };
        for p in Preset::ALL {
            assert_eq!(p.apply(&mine).style, mine, "{}", p.label());
        }
    }

    #[test]
    fn the_view_strip_keeps_views_in_a_strip_and_sessions_beside_it() {
        let s = Preset::ViewStrip.layout();
        assert!(s.has_strip());
        assert!(!Sidebar::default().has_strip());
        let strip = s.sections.iter().find(|x| x.mode == Mode::Strip).unwrap();
        let pieces: Vec<&Piece> = strip.items.iter().map(|i| &i.piece).collect();
        // Sessions, then the Inbox, first; the account last.
        assert_eq!(pieces[..2], [&Piece::Sessions, &Piece::view(View::Inbox)]);
        assert_eq!(pieces.last(), Some(&&Piece::User));
        assert!(pieces.contains(&&Piece::Settings));
        assert!(pieces.contains(&&Piece::usage_line()));
        assert!(pieces.contains(&&Piece::view(View::Runs)));
        // The panel holds the sessions with their tabs, and New session.
        let panel: Vec<&Piece> = s
            .sections
            .iter()
            .filter(|x| x.mode != Mode::Strip)
            .flat_map(|x| &x.items)
            .map(|i| &i.piece)
            .collect();
        assert_eq!(
            panel,
            [
                &Piece::active(),
                &Piece::WorkChats,
                &Piece::projects(),
                &Piece::NewSession
            ]
        );
        assert_eq!(s.preset(), Some(Preset::ViewStrip));
        // Ctrl+B hides the panel; the strip stays whatever collapse says.
        assert_eq!(s.style.collapse, Collapse::Hide);
    }

    #[test]
    fn a_mode_from_a_newer_arakun_is_a_list() {
        let json = br#"{"sections":[
            {"title":"A","mode":"orbit","items":[{"type":"projects"}]},
            {"title":"B","mode":"strip","items":[{"type":"sessions"},{"type":"new_session"}]}
        ],"offered_chats":true}"#;
        let s = Sidebar::parse(json).unwrap();
        let a = s.sections.iter().find(|x| x.title == "A").unwrap();
        let b = s.sections.iter().find(|x| x.title == "B").unwrap();
        assert_eq!(a.mode, Mode::List);
        assert_eq!(b.mode, Mode::Strip);
        assert_eq!(b.items.len(), 2);
    }

    #[test]
    fn a_preset_title_is_translated_and_a_typed_one_shows_as_typed() {
        assert_eq!(shown_title("Projects"), "Projects");
        assert_eq!(shown_title("My tools"), "My tools");
        assert!(preset_title("My tools").is_none());
        // Every title a preset saves has its text.
        for p in Preset::ALL {
            for sec in p.layout().sections {
                assert!(preset_title(&sec.title).is_some(), "{}", sec.title);
            }
        }
    }

    #[test]
    fn retired_tabs_are_noted_from_the_raw_file_and_never_forgotten() {
        let mut r = RetiredTabs::default();
        assert!(r.note(br#"{"on": ["github", "notes", "isometric"]}"#));
        assert_eq!(r.on, ["github", "artifacts"]);
        // Turned on later: noted at the next launch; turned off: kept.
        assert!(r.note(br#"{"on": ["linear"]}"#));
        assert_eq!(r.on, ["github", "artifacts", "linear"]);
        assert!(!r.note(br#"{"on": []}"#));
        // A file holding names this build has no view for still counts.
        let mut fresh = RetiredTabs::default();
        assert!(fresh.note(br#"{"on": ["github", "made-up"]}"#));
        assert_eq!(fresh.on, ["github"]);
        // After the notice, nothing more.
        let mut told = RetiredTabs {
            told: true,
            ..Default::default()
        };
        assert!(!told.note(br#"{"on": ["github"]}"#));
        assert!(told.on.is_empty());
    }
}
