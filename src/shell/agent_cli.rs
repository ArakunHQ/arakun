//! `arakun agent …`: OpenCode and Workers AI sessions an agent starts and follows from its
//! shell (see `crate::control`). They are ordinary sessions, listed in their
//! environment's sidebar, so the user can open one and watch it work.

use std::path::{Path, PathBuf};

use futures::channel::oneshot;
use gpui::{App, AppContext as _, Context, SharedString, Window};

use super::sessions::{opencode_draft, status_of};
use super::{PendingEnv, Shell};
use crate::agent::log::{head, render_log};
use crate::agent::{AgentKind, Entry, Setting, Thread, ThreadStatus, plan, workers_ai};
use crate::control::{self, Reply, Request};
use crate::island::AlertKind;
use crate::model::{self, Status};
use crate::phone::wire;
use crate::state;

/// Pause queued Claude chains when Claude's 5-hour window reaches this percent.
const CHAIN_PAUSE_PCT: u64 = 90;
/// Resume quota-held Claude chains once the 5-hour window drops below this percent.
const CHAIN_RESUME_PCT: u64 = 85;
/// Maximum bytes of the finished dependency's reply forwarded into a chained prompt.
const HANDOFF_MAX_BYTES: usize = 4_000;

/// A session queued by `arakun agent start --after <id>` (or held by the 5-hour quota guard).
#[derive(Clone, Debug)]
pub(super) struct PendingChain {
    pub after: SharedString,
    pub req: Request,
    pub handoff: Option<String>,
    pub waiting_quota: bool,
}

impl Shell {
    pub(super) fn agent_command(
        &mut self,
        req: &Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        let arg = |i: usize| req.args.get(i).map_or("", String::as_str);
        let sub = arg(0);
        if sub == "new" {
            let mut deferred = false;
            let reply = self.agent_new(req, None, &mut deferred, window, cx);
            // `agent new --worktree` is routed to `agent_new_worktree` before this.
            return if deferred {
                // l10n: CLI output stays English.
                Reply::err("could not create the environment here")
            } else {
                reply
            };
        }
        if sub == "ls" {
            let mut all = false;
            let mut working = false;
            let mut limit = None;
            for flag in req.args.iter().skip(1) {
                match flag.as_str() {
                    "all" => all = true,
                    "working" => working = true,
                    s if let Some(n) = s.strip_prefix("limit=").and_then(|n| n.parse().ok()) => {
                        limit = Some(n);
                    }
                    _ => {}
                }
            }
            return Reply::ok(self.agent_listing(all, working, limit, cx));
        }
        if sub == "pending" {
            return Reply::ok(self.window_pending(arg(1) == "json", cx));
        }
        let (env_path, id) = match self.find_session(arg(1)) {
            Ok(found) => found,
            Err(e) => return Reply::err(e),
        };
        match sub {
            "status" => {
                let (status, _, error) = self.agent_state(&env_path, &id, cx);
                if let Some((perm_title, perm_id)) =
                    self.pending_permission_info(&env_path, &id, cx)
                {
                    // l10n: CLI output stays English.
                    // l10n: CLI output stays English.
                    return Reply::ok(format!("waiting\npermission: {perm_title} ({perm_id})"));
                }
                let last = match error {
                    Some(e) => e,
                    None if status == Status::Working => {
                        self.working_detail(&env_path, &id, cx).unwrap_or_default()
                    }
                    None => self
                        .with_entries(&id, cx, |entries| {
                            entries.iter().rev().find_map(|e| match &**e {
                                Entry::Agent { text } if !text.trim().is_empty() => {
                                    Some(text.trim().to_string())
                                }
                                _ => None,
                            })
                        })
                        .flatten()
                        .unwrap_or_default(),
                };
                Reply::ok(format!("{}\n{last}", wire::status(status)))
            }
            "approve" | "deny" => {
                let req_id = arg(2);
                let note = arg(3);
                self.resolve_window_permission(&env_path, &id, req_id, sub == "approve", note, cx)
            }
            "log" => {
                let lines = arg(2).parse().unwrap_or(control::AGENT_LOG);
                let (status, model, error) = self.agent_state(&env_path, &id, cx);
                let title = self
                    .find_env(&env_path)
                    .and_then(|e| Some(e.sessions[e.session_index(&id)?].title.clone()));
                let mut out = format!(
                    "{id}  {}  {model}  {}  {}",
                    wire::status(status),
                    title.unwrap_or_default(),
                    env_path.display()
                );
                if let Some(e) = error {
                    out.push_str(&format!("\nerror: {e}"));
                }
                let log = self
                    .with_entries(&id, cx, |entries| render_log(entries, lines))
                    .unwrap_or_default();
                out.push_str("\n\n");
                out.push_str(if log.is_empty() {
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    "(nothing yet)"
                } else {
                    &log
                });
                Reply::ok(out)
            }
            "send" => {
                if self.send_to_session(&env_path, &id, arg(2).to_string(), window, cx) {
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    Reply::ok(format!("sent to {id}"))
                } else {
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    Reply::err(format!("could not start the agent of {id}"))
                }
            }
            "stop" => {
                let thread = self
                    .session_mut(&env_path, &id)
                    .and_then(|s| s.live.as_ref().map(|l| l.thread.clone()));
                match thread {
                    Some(t) if cli_status(t.read(cx)) == Status::Working => {
                        t.update(cx, |t, cx| t.cancel(cx));
                        Reply::ok(format!("stopping {id}"))
                    }
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    _ => Reply::ok(format!("{id} is not working")),
                }
            }
            other => Reply::err(format!(
                // l10n: a reply to `arakun agent`, printed in the terminal.
                "unknown command `arakun agent {other}` (see arakun help)"
            )),
        }
    }

    /// `arakun agent new`, from `[new, model, dir, title, ask, prompt, effort, mode, worktree, after]`
    /// (older clients omit trailing optional elements).
    ///
    /// With `--worktree` and no `made` environment yet, everything is checked
    /// and `deferred` is set instead of starting: the caller makes the worktree
    /// off the window thread and calls again with its path.
    fn agent_new(
        &mut self,
        req: &Request,
        made: Option<PathBuf>,
        deferred: &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        let (model, dir, title, ask, prompt, effort, mode, worktree, after) = match &req.args[..] {
            [_, model, dir, title, ask, prompt] => {
                (model, dir, title, ask, prompt, "", "", false, "")
            }
            [_, model, dir, title, ask, prompt, effort] => (
                model,
                dir,
                title,
                ask,
                prompt,
                effort.as_str(),
                "",
                false,
                "",
            ),
            [_, model, dir, title, ask, prompt, effort, mode] => (
                model,
                dir,
                title,
                ask,
                prompt,
                effort.as_str(),
                mode.as_str(),
                false,
                "",
            ),
            [_, model, dir, title, ask, prompt, effort, mode, wt] => (
                model,
                dir,
                title,
                ask,
                prompt,
                effort.as_str(),
                mode.as_str(),
                wt == "worktree",
                "",
            ),
            [_, model, dir, title, ask, prompt, effort, mode, wt, after] => (
                model,
                dir,
                title,
                ask,
                prompt,
                effort.as_str(),
                mode.as_str(),
                wt == "worktree",
                after.as_str(),
            ),
            // l10n: a reply to `arakun agent`, printed in the terminal.
            _ => return Reply::err("arakun agent new: bad request (see arakun help)"),
        };
        if !after.is_empty() {
            return self.queue_chain(req, after, model, dir, made, deferred, window, cx);
        }
        // `claude/<model>`: a Claude Code session, visible in the app, its permissions
        // asked there as always (never auto-allowed from here).
        if let Some(claude) = model.strip_prefix("claude/") {
            let offered: Vec<String> =
                crate::agent::acp_option(&crate::agent::catalog::claude_options(), Setting::Model)
                    .map(|o| o.options.iter().map(|c| c.id.to_string()).collect())
                    .unwrap_or_default();
            // `claude/` alone (`agent start --agent claude`) keeps Claude Code's default.
            if !claude.is_empty() && !offered.is_empty() && !offered.iter().any(|m| m == claude) {
                return Reply::err(format!(
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    "Claude doesn't offer {claude}; pick one of: {}",
                    offered.join(", ")
                ));
            }
            let dir = if dir.is_empty() {
                req.cwd.clone()
            } else {
                PathBuf::from(dir)
            };
            let env_path = match self.target_env(&dir, worktree, made, window, cx) {
                Ok(Some(path)) => path,
                Ok(None) => {
                    *deferred = true;
                    return Reply::ok("");
                }
                Err(e) => return Reply::err(e),
            };
            let title: SharedString = match title.as_str() {
                "" => head(
                    prompt
                        .lines()
                        .map(str::trim)
                        .find(|l| !l.is_empty())
                        .unwrap_or(""),
                    TITLE_CHARS,
                ),
                t => t.to_string(),
            }
            .into();
            let mut extra = Vec::new();
            if !claude.is_empty() {
                extra.push((Setting::Model, claude.to_string()));
            }
            if !effort.is_empty() {
                extra.push((Setting::Effort, effort.to_string()));
            }
            // The permission mode (default, plan, acceptEdits, bypassPermissions):
            // a session asked to bypass is still asked about its tools in the app.
            if !mode.is_empty() {
                extra.push((Setting::Mode, mode.to_string()));
            }
            let Some(id) = self.start_session_with(
                &env_path,
                AgentKind::Claude,
                title,
                prompt.clone(),
                false,
                extra,
                window,
                cx,
            ) else {
                return Reply::err(format!(
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    "could not start a session in {}",
                    env_path.display()
                ));
            };
            self.save(cx);
            cx.notify();
            let model = format!("claude/{claude}");
            return Reply::ok(format!(
                "{id}  {}  {}",
                model.trim_end_matches('/'),
                env_path.display()
            ));
        }
        let native = model
            .strip_prefix(workers_ai::CLI_PREFIX)
            .and_then(workers_ai::model);
        if native.is_none() && !model.is_empty() && !crate::agent::opencode_all_models() {
            let offered = crate::agent::opencode_models();
            if !offered.contains(model) {
                let all = [offered, workers_ai::cli_models()].concat();
                return Reply::err(format!(
                    // l10n: a reply to `arakun agent`, printed in the terminal.
                    "arakun does not offer {model}; pick one of:\n  {}",
                    all.join("\n  ")
                ));
            }
        }
        let dir = if dir.is_empty() {
            req.cwd.clone()
        } else {
            PathBuf::from(dir)
        };
        let env_path = match self.target_env(&dir, worktree, made, window, cx) {
            Ok(Some(path)) => path,
            Ok(None) => {
                *deferred = true;
                return Reply::ok("");
            }
            Err(e) => return Reply::err(e),
        };
        let title: SharedString = match title.as_str() {
            "" => head(
                prompt
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .unwrap_or(""),
                TITLE_CHARS,
            ),
            t => t.to_string(),
        }
        .into();
        // Not remembered for the environment: the user's next session starts on their own pick.
        let (mut extra, picked) = if let Some(m) = native {
            (vec![(Setting::Model, m.id.to_string())], model.clone())
        } else if model.is_empty() {
            let draft = self.find_env(&env_path).and_then(|e| {
                opencode_draft(e)
                    .into_iter()
                    .find(|(s, _)| *s == Setting::Model)
                    .map(|(_, v)| v)
            });
            let default = crate::agent::acp_option(
                &crate::agent::catalog::opencode_options(),
                Setting::Model,
            )
            .map(|o| o.current.clone())
            .filter(|m| !m.is_empty());
            let pinned = crate::agent::opencode_models()
                .into_iter()
                .next()
                .filter(|_| !crate::agent::opencode_all_models());
            (
                Vec::new(),
                draft
                    .or(default)
                    .or(pinned)
                    .unwrap_or_else(|| "default".into()),
            )
        } else {
            (vec![(Setting::Model, model.clone())], model.clone())
        };
        if let Err(e) = check_effort(native, &picked, effort) {
            return Reply::err(e);
        }
        if !effort.is_empty() {
            extra.push((Setting::Effort, effort.to_string()));
        }
        let agent = if native.is_some() {
            AgentKind::WorkersAi
        } else {
            AgentKind::OpenCode
        };
        let started = self.start_session_with(
            &env_path,
            agent,
            title,
            prompt.clone(),
            false,
            extra,
            window,
            cx,
        );
        let Some(id) = started else {
            return Reply::err(format!(
                // l10n: a reply to `arakun agent`, printed in the terminal.
                "could not start a session in {}",
                env_path.display()
            ));
        };
        let auto_allow = ask.is_empty();
        if let Some(s) = self.session_mut(&env_path, &id) {
            s.cli_model = Some(picked.clone());
            s.auto_allow = auto_allow;
            if let Some(live) = &s.live {
                live.thread.update(cx, |t, _| t.set_auto_allow(auto_allow));
            }
        }
        self.save(cx);
        cx.notify();
        Reply::ok(format!("{id}  {picked}  {}", env_path.display()))
    }

    /// Queues a chained session to start after `after` finishes, or launches it
    /// immediately with `after`'s final reply when `after` already finished.
    fn queue_chain(
        &mut self,
        req: &Request,
        after: &str,
        model: &str,
        dir: &str,
        made: Option<PathBuf>,
        deferred: &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Reply {
        let (dep_env, dep_id) = match self.find_session(after) {
            Ok(found) => found,
            Err(e) => return Reply::err(e),
        };
        let mut stripped = req.clone();
        // Drop the trailing `after` arg so launching the chain executes directly.
        if stripped.args.len() >= 10 {
            stripped.args.truncate(9);
        }
        let target = if dir.is_empty() {
            req.cwd.display().to_string()
        } else {
            dir.to_string()
        };
        let (dep_status, _, dep_err) = self.agent_state(&dep_env, &dep_id, cx);
        if dep_status == Status::Error || dep_err.is_some() {
            // l10n: CLI output stays English.
            return Reply::err(format!("cannot chain after {dep_id}: it ended in error"));
        }
        // Waiting for permission or an answer is not finished either.
        if matches!(dep_status, Status::Working | Status::NeedsInput) {
            self.pending_chains.push(PendingChain {
                after: dep_id.clone(),
                req: stripped,
                handoff: None,
                waiting_quota: false,
            });
            // l10n: CLI output stays English.
            return Reply::ok(format!("queued  after={dep_id}  {target}"));
        }
        let handoff = self
            .with_entries(&dep_id, cx, |entries| {
                entries.iter().rev().find_map(|e| match &**e {
                    Entry::Agent { text } if !text.trim().is_empty() => {
                        Some(text.trim().to_string())
                    }
                    _ => None,
                })
            })
            .flatten()
            .unwrap_or_default();
        if let Some(pct) = claude_quota_hold(model, CHAIN_PAUSE_PCT) {
            self.pending_chains.push(PendingChain {
                after: dep_id.clone(),
                req: stripped,
                handoff: Some(handoff),
                waiting_quota: true,
            });
            // l10n: CLI output stays English.
            return Reply::ok(format!("queued  waiting-quota({pct}%)  {target}"));
        }
        apply_handoff(&mut stripped, &dep_id, &handoff);
        self.agent_new(&stripped, made, deferred, window, cx)
    }

    /// Fires any sessions queued with `--after <id>` once `id` finishes.
    pub(super) fn run_chains_after(
        &mut self,
        id: &str,
        status: Status,
        last_reply: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ready = match take_finished_chains(&mut self.pending_chains, id, status) {
            Finished::Waiting => return,
            Finished::Failed(count) => {
                self.notify(
                    AlertKind::Failure,
                    // l10n: internal chain notice.
                    "Chained session cancelled",
                    // l10n: internal chain notice.
                    &format!("{id} ended in error; {count} queued follow-up(s) cancelled"),
                    None,
                    cx,
                );
                return;
            }
            Finished::Done(ready) => ready,
        };
        for mut chain in ready {
            chain.handoff = Some(last_reply.to_string());
            self.launch_or_hold_chain(chain, window, cx);
        }
    }

    /// Resumes any queued Claude chains that were held while Claude's 5-hour
    /// window was >= 90%, once it drops below 85%.
    pub(super) fn resume_quota_chains(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.pending_chains.iter().any(|c| c.waiting_quota) {
            return;
        }
        if claude_quota_hold("claude/", CHAIN_RESUME_PCT).is_some() {
            return;
        }
        for chain in take_quota_held(&mut self.pending_chains) {
            self.launch_or_hold_chain(chain, window, cx);
        }
    }

    fn launch_or_hold_chain(
        &mut self,
        mut chain: PendingChain,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = chain.req.args.get(1).map_or("", String::as_str);
        if let Some(pct) = claude_quota_hold(model, CHAIN_PAUSE_PCT) {
            chain.waiting_quota = true;
            let after = chain.after.clone();
            self.pending_chains.push(chain);
            self.notify(
                AlertKind::Warning,
                // l10n: internal chain notice.
                "Chained session paused",
                // l10n: internal chain notice.
                &format!("Claude 5-hour limit is at {pct}%; holding follow-up after {after}"),
                None,
                cx,
            );
            return;
        }
        if let Some(handoff) = chain.handoff.as_deref() {
            apply_handoff(&mut chain.req, &chain.after, handoff);
        }
        self.start_cli_session(
            chain.req,
            window,
            cx,
            Box::new(|this, reply, _, cx| {
                if !reply.ok {
                    this.notify(
                        AlertKind::Failure,
                        // l10n: internal chain notice.
                        "Could not start chained session",
                        &reply.message,
                        None,
                        cx,
                    );
                }
            }),
        );
    }

    /// The environment to start a session in: the `made` worktree, else the
    /// existing environment holding `dir`. `None`: `worktree` asks for a new
    /// one, which [`Self::agent_new_worktree`] makes first.
    fn target_env(
        &mut self,
        dir: &Path,
        worktree: bool,
        made: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<PathBuf>, String> {
        match made {
            Some(path) => Ok(Some(path)),
            None if worktree => Ok(None),
            None => self.env_holding(dir, window, cx).map(Some),
        }
    }

    /// `arakun agent new --worktree`: answers through `done` once the session
    /// started in its new worktree, or that failed.
    pub(super) fn agent_new_worktree(
        &mut self,
        req: Request,
        done: oneshot::Sender<Reply>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_cli_session(
            req,
            window,
            cx,
            Box::new(|_, reply, _, _| {
                let _ = done.send(reply);
            }),
        );
    }

    /// Starts the session `req` (an `agent new`) describes and hands the
    /// outcome to `finish`. The request is checked first; a worktree is made on
    /// the background executor so the window stays responsive, and `finish`
    /// then runs later.
    fn start_cli_session(
        &mut self,
        req: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
        finish: Finish,
    ) {
        let mut deferred = false;
        let reply = self.agent_new(&req, None, &mut deferred, window, cx);
        if !deferred {
            finish(self, reply, window, cx);
            return;
        }
        let dir = match req.args.get(2).map(String::as_str) {
            Some("") | None => req.cwd.clone(),
            Some(d) => PathBuf::from(d),
        };
        let plan = match self.worktree_plan(&dir, window, cx) {
            Ok(plan) => plan,
            Err(e) => {
                finish(self, Reply::err(e), window, cx);
                return;
            }
        };
        let WorktreePlan {
            repo,
            project_name,
            start,
            name,
        } = plan;
        self.pending_envs.push(PendingEnv {
            repo: repo.clone(),
            name: name.clone(),
        });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let (key, shown) = (repo.clone(), name.clone());
            let made = cx
                .background_spawn(crate::guard::task(async move {
                    make_worktree(&repo, &project_name, start.as_deref(), name)
                }))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.pending_envs
                    .retain(|p| !(p.repo == key && p.name == shown));
                let reply = match made {
                    Ok((path, branch)) => {
                        this.worktree_created(&key, path.clone(), branch, window, cx);
                        let mut deferred = false;
                        this.agent_new(&req, Some(path), &mut deferred, window, cx)
                    }
                    Err(e) => {
                        cx.notify();
                        // l10n: CLI output stays English.
                        Reply::err(format!("could not create the environment: {e}"))
                    }
                };
                finish(this, reply, window, cx);
            });
        })
        .detach();
    }

    /// What making a worktree for `dir` needs from the window: its project is
    /// registered (without changing what is on screen) and a free name picked.
    fn worktree_plan(
        &mut self,
        dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<WorktreePlan, String> {
        if !dir.is_dir() {
            // l10n: CLI output stays English.
            return Err(format!("not a directory: {}", dir.display()));
        }
        let repo = crate::git::main_root(dir)
            // l10n: CLI output stays English.
            .map_err(|_| format!("{} is not a git repository", dir.display()))?;
        if !crate::git::has_commits(&repo).unwrap_or(false) {
            return Err(format!(
                // l10n: CLI output stays English.
                "{} has no commits yet, so a new environment can't be created",
                repo.display()
            ));
        }
        let _ = self.env_holding(&repo, window, cx)?;
        let project = self
            .projects
            .iter()
            .find(|p| p.path == repo)
            // l10n: CLI output stays English.
            .ok_or_else(|| format!("project not found for {}", repo.display()))?;
        let project_name = project.name.to_string();
        let start = project.base.clone();
        let pending: Vec<&str> = self
            .pending_envs
            .iter()
            .filter(|p| p.repo == repo)
            .map(|p| p.name.as_str())
            .collect();
        let name = crate::env_name::random(|n| {
            pending.contains(&n) || crate::dialogs::folder_taken(&project_name, n)
        });
        Ok(WorktreePlan {
            repo,
            project_name,
            start,
            name,
        })
    }

    /// Adds the worktree made for a session to its project and runs the
    /// project's setup script in a terminal there, the way a new environment
    /// from the sidebar does, but leaves the visible environment alone.
    fn worktree_created(
        &mut self,
        repo: &Path,
        path: PathBuf,
        branch: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pi) = self.projects.iter().position(|p| p.path == repo) else {
            return;
        };
        crate::telemetry::capture(
            crate::telemetry::events::ENVIRONMENT_CREATED,
            &[("auto_name", "true")],
        );
        let project = &mut self.projects[pi];
        if project.env_index(&path).is_none() {
            let mut env = crate::model::Environment::new(path.clone(), Some(branch.clone()), false);
            env.placeholder = Some(branch);
            env.follow_branch();
            project.environments.push(env);
        }
        let setup = project.setup.clone();
        self.refresh_project(pi, cx);
        self.save(cx);
        cx.notify();
        if let Some(script) = setup {
            self.run_in_terminal(&path, &script, false, window, cx);
        }
    }

    /// Pending permission title and id for a live window session, if any.
    fn pending_permission_info(
        &self,
        env_path: &Path,
        id: &str,
        cx: &App,
    ) -> Option<(String, String)> {
        let s = self
            .find_env(env_path)
            .and_then(|e| Some(&e.sessions[e.session_index(id)?]))?;
        let t = s.live.as_ref()?.thread.read(cx);
        let p = t.pending_permission()?;
        Some((p.title.clone(), p.tool_call_id.clone()))
    }

    /// One-line live telemetry while a window session is working.
    fn working_detail(&self, env_path: &Path, id: &str, cx: &App) -> Option<String> {
        let s = self
            .find_env(env_path)
            .and_then(|e| Some(&e.sessions[e.session_index(id)?]))?;
        let t = s.live.as_ref()?.thread.read(cx);
        let mut parts = Vec::new();
        let turns = t
            .entries()
            .iter()
            .filter(|e| matches!(&***e, Entry::User { .. }))
            .count();
        if turns > 0 {
            // l10n: CLI output stays English.
            parts.push(if turns == 1 {
                "1 turn".into()
            } else {
                format!("{turns} turns")
            });
        }
        if let Some(pct) = t.usage().context_percent() {
            // l10n: CLI output stays English.
            parts.push(format!("{pct}% context"));
        }
        if let Some(elapsed) = t.turn_elapsed() {
            parts.push(format!("{}s", elapsed.as_secs()));
        }
        if let Some(detail) = t.status_detail().filter(|d| !d.trim().is_empty()) {
            parts.push(detail.trim().to_string());
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// Pending permission requests across all live window sessions.
    fn window_pending(&self, json: bool, cx: &App) -> String {
        let mut items = Vec::new();
        for e in self.projects.iter().flat_map(|p| &p.environments) {
            for s in &e.sessions {
                let Some(live) = &s.live else { continue };
                let t = live.thread.read(cx);
                let Some(p) = t.pending_permission() else {
                    continue;
                };
                items.push((
                    s.id.to_string(),
                    p.tool_call_id.clone(),
                    s.title.to_string(),
                    p.title.clone(),
                    e.path.display().to_string(),
                ));
            }
        }
        if json {
            let v: Vec<serde_json::Value> = items
                .into_iter()
                .map(|(session, req_id, title, summary, cwd)| {
                    serde_json::json!({
                        "session": session,
                        "req_id": req_id,
                        "source": "window",
                        "title": title,
                        "summary": summary,
                        "cwd": cwd,
                    })
                })
                .collect();
            return serde_json::to_string(&v).unwrap_or_else(|_| "[]".into());
        }
        items
            .into_iter()
            .map(|(session, req_id, title, summary, cwd)| {
                format!("{session}  {req_id}  [window]  {title}  {cwd}\n  {summary}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn resolve_window_permission(
        &mut self,
        env_path: &Path,
        id: &str,
        req_id: &str,
        approve: bool,
        note: &str,
        cx: &mut Context<Self>,
    ) -> Reply {
        let thread = self
            .session_mut(env_path, id)
            .and_then(|s| s.live.as_ref().map(|l| l.thread.clone()));
        let Some(thread) = thread else {
            // l10n: CLI output stays English.
            return Reply::err(format!("{id} is not running"));
        };
        let perm = thread
            .read(cx)
            .pending_permission()
            .map(|p| (p.tool_call_id.clone(), p.title.clone()));
        let Some((tool_call_id, title)) = perm else {
            // l10n: CLI output stays English.
            return Reply::err(format!("{id} has nothing pending"));
        };
        if !req_id.is_empty() && req_id != tool_call_id {
            // l10n: CLI output stays English.
            return Reply::err(format!("{id} is waiting on {tool_call_id}, not {req_id}"));
        }
        thread.update(cx, |t, cx| {
            if approve {
                t.allow_permission(cx);
            } else if !note.trim().is_empty() {
                t.decline_permission(note.trim(), cx);
            } else {
                t.reject_permission(cx);
            }
        });
        cx.notify();
        let verb = if approve { "approved" } else { "denied" };
        Reply::ok(format!("{verb} {tool_call_id}: {title}"))
    }

    /// The environment holding `dir`. A folder of no project becomes one,
    /// quietly: what is on screen stays as it is.
    fn env_holding(
        &mut self,
        dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<PathBuf, String> {
        if let Some(env) = self.env_for(dir) {
            return Ok(env);
        }
        if !dir.is_dir() {
            // l10n: a reply to `arakun agent`, printed in the terminal.
            return Err(format!("not a directory: {}", dir.display()));
        }
        let root = crate::git::main_root(dir).unwrap_or_else(|_| dir.to_path_buf());
        let known = self.projects.iter().position(|p| p.path == root);
        let pi = match known {
            Some(pi) => pi,
            None => {
                self.projects.push(state::new_project(&root));
                self.projects.len() - 1
            }
        };
        // Its worktrees now, so a folder in one of them finds its environment.
        if let Ok(trees) = crate::git::worktrees(&root) {
            self.projects[pi].sync_worktrees(trees);
        }
        // The first project: the row gets the tab it must never be without.
        self.settle_strip(cx);
        self.refresh_project(pi, cx);
        self.sync_ci_roots(cx);
        self.push_linear_host(cx);
        // A mapping broken when the project went can be sent again.
        if known.is_none() {
            self.sync_linear(window, cx);
        }
        self.sync_poll(window, cx);
        self.save(cx);
        cx.notify();
        self.env_for(dir).ok_or_else(|| {
            format!(
                // l10n: a reply to `arakun agent`, printed in the terminal.
                "{} is in no environment of {}",
                dir.display(),
                root.display()
            )
        })
    }

    /// The session `id` names, by its id or the start of one, in any environment.
    fn find_session(&self, id: &str) -> Result<(PathBuf, SharedString), String> {
        if id.is_empty() {
            // l10n: a reply to `arakun agent`, printed in the terminal.
            return Err("say which session (`arakun agent ls` lists them)".into());
        }
        let all: Vec<(&Path, &SharedString)> = self
            .projects
            .iter()
            .flat_map(|p| &p.environments)
            .flat_map(|e| e.sessions.iter().map(move |s| (e.path.as_path(), &s.id)))
            .collect();
        let hits: Vec<_> = match all.iter().find(|(_, s)| s.as_ref() == id) {
            Some(exact) => vec![exact],
            None => all.iter().filter(|(_, s)| s.starts_with(id)).collect(),
        };
        match hits[..] {
            [(path, sid)] => Ok((path.to_path_buf(), (*sid).clone())),
            // l10n: a reply to `arakun agent`, printed in the terminal.
            [] => Err(format!("no session {id} (`arakun agent ls` lists them)")),
            // l10n: a reply to `arakun agent`, printed in the terminal.
            _ => Err(format!("more than one session starts with {id}")),
        }
    }

    /// A session's status, model and error, from its agent when it is running.
    fn agent_state(&self, env_path: &Path, id: &str, cx: &App) -> (Status, String, Option<String>) {
        let Some(s) = self
            .find_env(env_path)
            .and_then(|e| Some(&e.sessions[e.session_index(id)?]))
        else {
            return (Status::Idle, "-".into(), None);
        };
        let saved = s
            .cli_model
            .clone()
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "-".into());
        let Some(live) = &s.live else {
            return (s.status, saved, None);
        };
        let t = live.thread.read(cx);
        let model = t
            .setting(Setting::Model)
            .map(|(m, _)| m)
            .filter(|m| !m.is_empty())
            .map(|m| {
                if t.kind() == AgentKind::WorkersAi {
                    format!("{}{m}", workers_ai::CLI_PREFIX)
                } else {
                    m
                }
            })
            .unwrap_or(saved);
        let error = match t.status() {
            ThreadStatus::Error(e) => Some(e.lines().next().unwrap_or("").trim().to_string()),
            _ => None,
        };
        (cli_status(t), model, error)
    }

    /// `f` over a session's entries: its agent's when it is running, else its transcript's.
    fn with_entries<R>(
        &self,
        id: &str,
        cx: &App,
        f: impl FnOnce(&[std::sync::Arc<Entry>]) -> R,
    ) -> Option<R> {
        let live = self
            .projects
            .iter()
            .flat_map(|p| &p.environments)
            .flat_map(|e| &e.sessions)
            .find(|s| s.id.as_ref() == id)
            .and_then(|s| s.live.as_ref());
        if let Some(live) = live {
            return Some(f(live.thread.read(cx).entries()));
        }
        let path = state::transcript_path(id);
        let transcript = path
            .exists()
            .then(|| Thread::read_transcript(&path).ok())
            .flatten()?;
        Some(f(&transcript.entries))
    }

    fn agent_listing(&self, all: bool, working: bool, limit: Option<usize>, cx: &App) -> String {
        let mut rows: Vec<(u64, String)> = Vec::new();
        for e in self.projects.iter().flat_map(|p| &p.environments) {
            let listed = |s: &&model::Session| {
                (all || matches!(s.agent, AgentKind::OpenCode | AgentKind::WorkersAi))
                    && !crate::headless::shown(&s.id)
            };
            for s in e.sessions.iter().filter(listed) {
                let (status, model, _) = self.agent_state(&e.path, &s.id, cx);
                if working && status != Status::Working {
                    continue;
                }
                let cli = if s.cli_model.is_some() { "  [cli]" } else { "" };
                let kind = if all {
                    format!("{:?}  ", s.agent)
                } else {
                    String::new()
                };
                rows.push((
                    s.updated,
                    format!(
                        "{}  {}  {kind}{model}  {}  {}{cli}",
                        s.id,
                        wire::status(status),
                        s.title,
                        e.path.display()
                    ),
                ));
            }
        }
        rows.sort_by_key(|(updated, _)| std::cmp::Reverse(*updated));
        // Queued follow-ups are the newest entries: first, and inside `-n`.
        let mut out: Vec<String> = Vec::new();
        if all || working {
            for c in &self.pending_chains {
                let model = c.req.args.get(1).map_or("-", String::as_str);
                let dir = c.req.args.get(2).map_or("", String::as_str);
                let title = c.req.args.get(3).map_or("", String::as_str);
                let state = if c.waiting_quota {
                    "waiting-quota".to_string()
                } else {
                    format!("after={}", c.after)
                };
                out.push(format!("queued  {state}  {model}  {title}  {dir}"));
            }
        }
        out.extend(rows.into_iter().map(|(_, row)| row));
        if let Some(n) = limit {
            out.truncate(n);
        }
        if out.is_empty() {
            return if working {
                // l10n: a reply to `arakun agent`, printed in the terminal.
                "no working sessions".into()
            } else {
                // l10n: a reply to `arakun agent`, printed in the terminal.
                "no OpenCode or Workers AI sessions; `arakun agent new <prompt>` starts one".into()
            };
        }
        out.join("\n")
    }
}

/// What happens with the outcome of [`Shell::start_cli_session`].
type Finish = Box<dyn FnOnce(&mut Shell, Reply, &mut Window, &mut Context<Shell>)>;

/// What [`Shell::agent_new_worktree`] hands to the background executor.
struct WorktreePlan {
    repo: PathBuf,
    project_name: String,
    start: Option<String>,
    name: String,
}

/// Adds the worktree and returns its path and branch. A branch can already
/// have the random name, and git would check it out instead, so another is
/// picked then, and once more if git refuses the first.
fn make_worktree(
    repo: &Path,
    project_name: &str,
    start: Option<&str>,
    mut name: String,
) -> anyhow::Result<(PathBuf, String)> {
    let local = crate::git::branches(repo)
        .map(|b| b.local)
        .unwrap_or_default();
    let taken = |n: &str, also: &str| {
        n == also || local.iter().any(|b| b == n) || crate::dialogs::folder_taken(project_name, n)
    };
    if local.contains(&name) {
        name = crate::env_name::random(|n| taken(n, ""));
    }
    let base = crate::git::new_env_base(repo, start);
    let mut result = Err(anyhow::anyhow!("not tried"));
    for _ in 0..2 {
        let path = crate::model::worktree_path(project_name, &name);
        result = crate::git::add_worktree(repo, &path, &name, base.as_deref(), true)
            .map(|()| (path, name.clone()));
        if result.is_ok() {
            break;
        }
        name = crate::env_name::random(|n| taken(n, &name));
    }
    result
}

/// Returns the current Claude 5-hour usage percent when `model` targets Claude
/// and usage is at or above `threshold`, signalling that a queued chain should wait.
fn claude_quota_hold(model: &str, threshold: u64) -> Option<u64> {
    let now = crate::account::unix_now();
    let pct = plan::latest().and_then(|p| p.five_hour_at(now));
    quota_hold(model, pct, threshold)
}

/// [`claude_quota_hold`] for a known 5-hour percent; `None` for models that
/// are not Claude and when the usage is not known.
fn quota_hold(model: &str, pct: Option<u64>, threshold: u64) -> Option<u64> {
    if !model.starts_with("claude/") {
        return None;
    }
    pct.filter(|p| *p >= threshold)
}

/// What a finished turn of session `id` means for the chains queued after it.
#[derive(Debug)]
enum Finished {
    /// `id` is not finished (it asks for input, or subagents still run).
    Waiting,
    /// `id` ended in error: this many chains were cancelled.
    Failed(usize),
    /// `id` finished: these chains are ready to start.
    Done(Vec<PendingChain>),
}

/// Takes the chains waiting on `id` out of `chains`, unless `id` is not done.
fn take_finished_chains(chains: &mut Vec<PendingChain>, id: &str, status: Status) -> Finished {
    if !matches!(status, Status::Idle | Status::Error) {
        return Finished::Waiting;
    }
    let (ready, keep): (Vec<_>, Vec<_>) = std::mem::take(chains)
        .into_iter()
        .partition(|c| !c.waiting_quota && c.after.as_ref() == id);
    *chains = keep;
    if status == Status::Error && !ready.is_empty() {
        return Finished::Failed(ready.len());
    }
    Finished::Done(ready)
}

/// Takes the chains held for the 5-hour limit out of `chains`.
fn take_quota_held(chains: &mut Vec<PendingChain>) -> Vec<PendingChain> {
    let (held, keep): (Vec<_>, Vec<_>) = std::mem::take(chains)
        .into_iter()
        .partition(|c| c.waiting_quota);
    *chains = keep;
    held
}

/// Prepends a bounded handoff from `dep_id` onto the prompt in `req.args[5]`.
fn apply_handoff(req: &mut Request, dep_id: &str, handoff: &str) {
    let trimmed = handoff.trim();
    if trimmed.is_empty() {
        return;
    }
    let Some(prompt) = req.args.get_mut(5) else {
        return;
    };
    let cut = trimmed.floor_char_boundary(HANDOFF_MAX_BYTES.min(trimmed.len()));
    let suffix = if cut < trimmed.len() { "…" } else { "" };
    *prompt = format!(
        // l10n: prompt text sent to an agent stays English.
        "Previous session ({dep_id}) finished with:\n{}{suffix}\n\n{prompt}",
        &trimmed[..cut]
    );
}

/// What a session is doing, for an agent waiting on it: a prompt still waiting
/// for the agent to connect already counts as work.
fn cli_status(t: &Thread) -> Status {
    match status_of(t) {
        Status::Idle if !t.queued().is_empty() && !t.queue_paused() => Status::Working,
        s => s,
    }
}

/// An `--effort` the model can't take, with the ones it can. OpenCode's levels
/// are known only for the model its sessions start on.
fn check_effort(
    native: Option<&workers_ai::Model>,
    model: &str,
    effort: &str,
) -> Result<(), String> {
    if effort.is_empty() {
        return Ok(());
    }
    let offered: Vec<String> = match native {
        Some(m) => m.efforts.iter().map(|e| e.to_string()).collect(),
        None => {
            let options = crate::agent::catalog::opencode_options();
            let default =
                crate::agent::acp_option(&options, Setting::Model).map(|o| o.current.clone());
            if !model.is_empty() && default.as_deref() != Some(model) {
                return Ok(());
            }
            match crate::agent::acp_option(&options, Setting::Effort) {
                Some(o) => o.options.iter().map(|c| c.id.clone()).collect(),
                None => {
                    return Err(format!(
                        // l10n: a reply to `arakun agent`, printed in the terminal.
                        "{} takes no --effort",
                        if model.is_empty() {
                            // l10n: a reply to `arakun agent`, printed in the terminal.
                            "this model"
                        } else {
                            model
                        }
                    ));
                }
            }
        }
    };
    if offered.iter().any(|e| e == effort) {
        Ok(())
    } else {
        let name = if model.is_empty() {
            // l10n: a reply to `arakun agent`, printed in the terminal.
            "the default model"
        } else {
            model
        };
        Err(format!(
            // l10n: a reply to `arakun agent`, printed in the terminal.
            "{name} takes no --effort {effort}; pick one of: {}",
            offered.join(", ")
        ))
    }
}

const TITLE_CHARS: usize = 60;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_handoff_prepends_and_bounds_previous_reply() {
        let mut req = Request {
            cwd: PathBuf::from("/p"),
            cmd: "agent".into(),
            args: vec![
                "new".into(),
                "claude/sonnet".into(),
                "/p".into(),
                String::new(),
                String::new(),
                "run tests".into(),
                String::new(),
                String::new(),
            ],
            side: false,
            action: None,
            sandboxed: false,
        };
        apply_handoff(&mut req, "s1", "all green");
        assert!(req.args[5].starts_with("Previous session (s1) finished with:\nall green\n\n"));
        assert!(req.args[5].ends_with("run tests"));

        let mut req2 = Request {
            cwd: PathBuf::from("/p"),
            cmd: "agent".into(),
            args: vec![
                "new".into(),
                "claude/sonnet".into(),
                "/p".into(),
                String::new(),
                String::new(),
                "next".into(),
            ],
            side: false,
            action: None,
            sandboxed: false,
        };
        let huge = "a".repeat(HANDOFF_MAX_BYTES + 200);
        apply_handoff(&mut req2, "s2", &huge);
        assert!(req2.args[5].contains('…'));
        assert!(req2.args[5].len() < HANDOFF_MAX_BYTES + 100);
    }

    #[test]
    fn non_claude_models_never_trigger_claude_quota_hold() {
        assert_eq!(claude_quota_hold("workers-ai/@cf/test", 0), None);
        assert_eq!(claude_quota_hold("", 0), None);
    }

    fn chain(after: &str, waiting_quota: bool) -> PendingChain {
        PendingChain {
            after: after.to_string().into(),
            req: Request {
                cwd: PathBuf::from("/p"),
                cmd: "agent".into(),
                args: vec!["new".into(), "claude/sonnet".into()],
                side: false,
                action: None,
                sandboxed: false,
            },
            handoff: None,
            waiting_quota,
        }
    }

    #[test]
    fn a_chain_waits_while_its_dependency_works() {
        for status in [Status::Working, Status::NeedsInput] {
            let mut chains = vec![chain("a", false)];
            assert!(matches!(
                take_finished_chains(&mut chains, "a", status),
                Finished::Waiting
            ));
            assert_eq!(chains.len(), 1);
        }
    }

    #[test]
    fn a_chain_starts_when_its_dependency_goes_idle() {
        let mut chains = vec![chain("a", false), chain("b", false), chain("a", true)];
        let Finished::Done(ready) = take_finished_chains(&mut chains, "a", Status::Idle) else {
            panic!("the chain should be ready");
        };
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].after.as_ref(), "a");
        // The other session's chain and the one held for the limit stay queued.
        assert_eq!(chains.len(), 2);
    }

    #[test]
    fn a_chain_is_cancelled_when_its_dependency_fails() {
        let mut chains = vec![chain("a", false), chain("a", false), chain("b", false)];
        assert!(matches!(
            take_finished_chains(&mut chains, "a", Status::Error),
            Finished::Failed(2)
        ));
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].after.as_ref(), "b");
    }

    #[test]
    fn an_error_with_no_chain_after_it_cancels_nothing() {
        let mut chains = vec![chain("b", false)];
        assert!(matches!(
            take_finished_chains(&mut chains, "a", Status::Error),
            Finished::Done(ready) if ready.is_empty()
        ));
    }

    #[test]
    fn claude_chains_pause_at_90_and_resume_below_85() {
        let model = "claude/sonnet";
        assert_eq!(quota_hold(model, Some(89), CHAIN_PAUSE_PCT), None);
        assert_eq!(quota_hold(model, Some(90), CHAIN_PAUSE_PCT), Some(90));
        assert_eq!(quota_hold(model, Some(100), CHAIN_PAUSE_PCT), Some(100));
        // Held at 90 and above, released only once under 85: 85 still holds.
        assert_eq!(quota_hold(model, Some(87), CHAIN_RESUME_PCT), Some(87));
        assert_eq!(quota_hold(model, Some(85), CHAIN_RESUME_PCT), Some(85));
        assert_eq!(quota_hold(model, Some(84), CHAIN_RESUME_PCT), None);
        // No reading of the window: do not hold.
        assert_eq!(quota_hold(model, None, CHAIN_PAUSE_PCT), None);
        assert_eq!(quota_hold("workers-ai/x", Some(99), CHAIN_PAUSE_PCT), None);
    }

    #[test]
    fn only_held_chains_resume() {
        let mut chains = vec![chain("a", true), chain("b", false)];
        assert_eq!(take_quota_held(&mut chains).len(), 1);
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].after.as_ref(), "b");
    }
}
