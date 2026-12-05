//! The Chief tab's side of the shell: opening it, handing it the sessions on
//! each draw, and doing what it asks (answer a permission, open a session).

use gpui::{Context, SharedString, Window};

use super::Shell;
use crate::chief::Queued;
use crate::chief_view::{ChiefEvent, Source};
use crate::model::TabKind;

impl Shell {
    /// Opens (or focuses) the Chief tab.
    pub(super) fn open_chief_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_projects() {
            self.open_picker(window, cx);
            return;
        }
        // l10n: the tab's stored title, like the other views' names
        self.show_view_tab("Chief", TabKind::Chief, |k| matches!(k, TabKind::Chief));
        self.note_active_tab(cx);
        self.views.chief.update(cx, |v, cx| v.focus(window, cx));
        cx.notify();
    }

    /// Hands the Chief tab every session it may show, and the follow-ups
    /// queued with `--after`. The view picks the workers and orchestrators.
    pub(super) fn sync_chief(&self, cx: &mut Context<Self>) {
        let mut sources = Vec::new();
        for p in &self.projects {
            for e in &p.environments {
                for s in &e.sessions {
                    if s.settled || crate::headless::shown(&s.id) {
                        continue;
                    }
                    sources.push(Source {
                        env: e.path.clone(),
                        id: s.id.clone(),
                        title: s.title.clone(),
                        project: p.name.clone(),
                        branch: e.branch.clone(),
                        pr: s.watch.as_ref().and_then(|w| pr_number(&w.url)),
                        model: s.cli_model.clone().unwrap_or_default(),
                        status: s.status,
                        updated: s.updated,
                        thread: s.live.as_ref().map(|l| l.thread.clone()),
                    });
                }
            }
        }
        let queued = self
            .pending_chains
            .iter()
            .map(|c| Queued {
                after: c.after.clone(),
                // `agent new`'s arguments: [new, model, dir, title, …].
                title: c.req.args.get(3).cloned().unwrap_or_default(),
                model: c.req.args.get(1).cloned().unwrap_or_default(),
                waiting_quota: c.waiting_quota,
            })
            .collect();
        self.views
            .chief
            .update(cx, |v, cx| v.set_sources(sources, queued, cx));
    }

    pub(super) fn on_chief_event(
        &mut self,
        ev: &ChiefEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            ChiefEvent::Answer {
                env,
                id,
                req,
                allow,
            } => {
                // The same path as `arakun agent approve/deny`; its reply is
                // for the terminal, and the card goes away with the request.
                let _ = self.resolve_window_permission(env, id, req, *allow, "", cx);
            }
            ChiefEvent::Open { env, id } => self.open_chief_session(env, id.clone(), window, cx),
        }
    }

    fn open_chief_session(
        &mut self,
        env: &std::path::Path,
        id: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.projects.iter().enumerate().find_map(|(pi, p)| {
            p.environments
                .iter()
                .position(|e| e.path == env)
                .map(|ei| (pi, ei))
        });
        if let Some((pi, ei)) = found {
            self.open_session_at(pi, ei, id, window, cx);
        }
    }
}

/// The number at the end of a pull request's address.
fn pr_number(url: &str) -> Option<u64> {
    url.trim_end_matches('/')
        .rsplit_once("/pull/")
        .and_then(|(_, n)| n.split(['/', '#', '?']).next()?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::pr_number;

    #[test]
    fn a_pull_request_address_gives_its_number() {
        assert_eq!(
            pr_number("https://github.com/ArakunAI/arakun/pull/2571"),
            Some(2571)
        );
        assert_eq!(
            pr_number("https://github.com/ArakunAI/arakun/pull/2571/files#diff"),
            Some(2571)
        );
        assert_eq!(pr_number("https://github.com/ArakunAI/arakun"), None);
    }
}
