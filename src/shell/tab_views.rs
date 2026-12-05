//! The views behind the tabs that show one page each (Runs, Memory, GitHub, Linear…),
//! with the subscriptions that tie them to the shell. One view per kind lives
//! for the whole window; the tab only decides when it is drawn.

use gpui::{AppContext, Context, Entity, Subscription, Window};

use super::Shell;
use crate::agent::AgentKind;
use crate::artifacts_view::{ArtifactsEvent, ArtifactsView};
use crate::branches_view::BranchesView;
#[cfg(feature = "chief")]
use crate::chief_view::ChiefView;
use crate::ci::Ci;
#[cfg(feature = "cloudflare")]
use crate::cloudflare_view::CloudflareView;
use crate::doop_view::DoopView;
use crate::extensions_view::ExtensionsView;
#[cfg(feature = "gallery")]
use crate::gallery_view::GalleryView;
use crate::github::GitHub;
use crate::github::pilot::Pilot;
use crate::github_view::GitHubView;
use crate::linear_view::LinearView;
use crate::memory_view::{MemoryEvent, MemoryView};
use crate::model::{self, TabKind};
use crate::phone_view::PhoneView;
#[cfg(feature = "posthog")]
use crate::posthog_view::PostHogView;
use crate::runs_view::RunsView;
use crate::servers_view::ServersView;
use crate::sidebar::{OptionalTabs, View};
use crate::usage_view::{UsageEvent, UsageView};

pub(super) struct TabViews {
    pub runs: Entity<RunsView>,
    pub memory: Entity<MemoryView>,
    #[cfg(feature = "cloudflare")]
    pub cloudflare: Entity<CloudflareView>,
    #[cfg(feature = "posthog")]
    pub posthog: Entity<PostHogView>,
    pub linear: Entity<LinearView>,
    pub doop: Entity<DoopView>,
    pub branches: Entity<BranchesView>,
    pub github: Entity<GitHubView>,
    pub extensions: Entity<ExtensionsView>,
    pub phone: Entity<PhoneView>,
    pub servers: Entity<ServersView>,
    pub usage: Entity<UsageView>,
    #[cfg(feature = "gallery")]
    pub gallery: Entity<GalleryView>,
    pub artifacts: Entity<ArtifactsView>,
    #[cfg(feature = "chief")]
    pub chief: Entity<ChiefView>,
    _subs: Vec<Subscription>,
}

impl TabViews {
    pub fn new(
        ci: &Entity<Ci>,
        github: &Entity<GitHub>,
        pilot: &Entity<Pilot>,
        extensions: OptionalTabs,
        teams: &Entity<crate::arakun_teams::Teams>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let runs = cx.new(|cx| RunsView::new(ci.clone(), cx));
        let memory = cx.new(MemoryView::new);
        #[cfg(feature = "cloudflare")]
        let cloudflare = cx.new(CloudflareView::new);
        #[cfg(feature = "posthog")]
        let posthog = cx.new(PostHogView::new);
        let linear = cx.new(|cx| LinearView::new(window, cx));
        let doop = cx.new(DoopView::new);
        let branches = cx.new(BranchesView::new);
        let github = cx.new(|cx| GitHubView::new(github.clone(), pilot.clone(), cx));
        let extensions = cx.new(|cx| ExtensionsView::new(extensions, cx));
        let phone = cx.new(PhoneView::new);
        let servers = cx.new(ServersView::new);
        let usage = cx.new(UsageView::new);
        #[cfg(feature = "gallery")]
        let gallery = cx.new(GalleryView::new);
        let artifacts = cx.new(|cx| ArtifactsView::new(teams.clone(), cx));
        #[cfg(feature = "chief")]
        let chief = cx.new(ChiefView::new);
        let subs = vec![
            #[cfg(feature = "chief")]
            cx.subscribe_in(&chief, window, |this, _, ev, window, cx| {
                this.on_chief_event(ev, window, cx)
            }),
            cx.subscribe_in(&runs, window, |this, _, ev, window, cx| {
                this.on_runs_event(ev, window, cx)
            }),
            cx.subscribe_in(&memory, window, |this, _, ev, window, cx| match ev {
                MemoryEvent::Edit(path) => this.edit_in_terminal(path, None, window, cx),
            }),
            #[cfg(feature = "cloudflare")]
            cx.subscribe_in(&cloudflare, window, |this, _, ev, window, cx| {
                this.on_cloudflare_event(ev, window, cx)
            }),
            // Open, its pages are tabs the shell draws: their counts follow the view.
            #[cfg(feature = "cloudflare")]
            cx.observe(&cloudflare, |this, _, cx| {
                if this.shows_subnav_view(View::Cloudflare) {
                    cx.notify();
                }
            }),
            #[cfg(feature = "posthog")]
            cx.subscribe_in(&posthog, window, |this, _, ev, window, cx| {
                this.on_posthog_event(ev, window, cx)
            }),
            cx.subscribe_in(&linear, window, |this, _, ev, window, cx| {
                this.on_linear_event(ev, window, cx)
            }),
            cx.subscribe_in(&doop, window, |this, _, ev, window, cx| {
                this.on_doop_event(ev, window, cx)
            }),
            cx.subscribe_in(&branches, window, |this, _, ev, window, cx| {
                this.on_branches_event(ev, window, cx)
            }),
            cx.subscribe_in(&github, window, |this, _, ev, window, cx| {
                this.on_github_view_event(ev, window, cx)
            }),
            cx.subscribe_in(&extensions, window, |this, _, ev, window, cx| {
                this.on_extensions_event(ev, window, cx)
            }),
            cx.observe(&extensions, |this, _, cx| {
                if this.shows_subnav_view(View::Marketplace) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&phone, window, |this, _, ev, window, cx| {
                this.on_phone_event(ev, window, cx)
            }),
            cx.subscribe_in(&servers, window, |this, _, ev, window, cx| {
                this.on_servers_event(ev, window, cx)
            }),
            cx.subscribe_in(&usage, window, |this, _, ev, window, cx| match ev {
                UsageEvent::OpenUrl(url) => this.open_url(url.clone(), window, cx),
                UsageEvent::ClaudeSignIn => {
                    if let Some(cmd) = crate::agent::login_command(AgentKind::Claude) {
                        this.spawn_terminal_command(Some(cmd), true, window, cx);
                    }
                }
                UsageEvent::PlanUpdated => {
                    this.check_limit_alerts(cx);
                    this.resume_quota_chains(window, cx);
                    this.phone_usage_changed(cx);
                }
                UsageEvent::Open(place) => this.open_usage_place(place, window, cx),
            }),
            // New artifact and Change in the Artifacts tab start sessions; a link
            // of a page that wants a tab of its own gets a browser tab.
            cx.subscribe_in(&artifacts, window, |this, _, ev, window, cx| {
                let env = this.env().path.clone();
                match ev {
                    // A server's environment: the session starts there, in
                    // this folder, where the tab's copy comes from.
                    ArtifactsEvent::Ask { prompt, .. } if this.env().remote.is_some() => {
                        let agent = this.env().agent;
                        let picks = super::sessions::server_picks(this.env(), agent);
                        let first = super::servers::FirstPrompt {
                            env,
                            text: prompt.clone(),
                            agent,
                            note: None,
                            mentions_from: None,
                            desktop: true,
                        };
                        this.servers_start_first(first, agent, &picks, cx);
                        cx.notify();
                    }
                    ArtifactsEvent::Sync => this.server_artifacts_sync(cx),
                    ArtifactsEvent::Ask { title, prompt } => {
                        this.start_session_in(
                            &env,
                            model::default_agent(),
                            title.clone().into(),
                            prompt.clone(),
                            true,
                            window,
                            cx,
                        );
                    }
                    ArtifactsEvent::Browse(url) => {
                        this.push_browser_tab(&env, url.clone(), true, false, window, cx);
                    }
                }
            }),
        ];
        Self {
            runs,
            memory,
            #[cfg(feature = "cloudflare")]
            cloudflare,
            #[cfg(feature = "posthog")]
            posthog,
            linear,
            doop,
            branches,
            github,
            extensions,
            phone,
            servers,
            usage,
            #[cfg(feature = "gallery")]
            gallery,
            artifacts,
            #[cfg(feature = "chief")]
            chief,
            _subs: subs,
        }
    }

    /// Focuses the view that draws a `kind` tab, when it is one of these.
    pub fn focus(&self, kind: &TabKind, window: &mut Window, cx: &mut gpui::App) {
        match kind {
            TabKind::Runs => self.runs.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Memory => self.memory.update(cx, |v, cx| v.focus(window, cx)),
            #[cfg(feature = "cloudflare")]
            TabKind::Cloudflare => self.cloudflare.update(cx, |v, cx| v.focus(window, cx)),
            #[cfg(feature = "posthog")]
            TabKind::PostHog => self.posthog.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Linear => self.linear.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Doop => self.doop.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Branches => self.branches.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::GitHub => self.github.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Marketplace => self.extensions.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Phone => self.phone.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Servers => self.servers.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Usage => self.usage.update(cx, |v, cx| v.focus(window, cx)),
            #[cfg(feature = "gallery")]
            TabKind::Gallery => self.gallery.update(cx, |v, cx| v.focus(window, cx)),
            TabKind::Artifacts => self.artifacts.update(cx, |v, cx| v.focus(window, cx)),
            #[cfg(feature = "chief")]
            TabKind::Chief => self.chief.update(cx, |v, cx| v.focus(window, cx)),
            _ => {}
        }
    }
}
