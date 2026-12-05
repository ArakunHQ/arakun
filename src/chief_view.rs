//! The Chief tab: the orchestrator at the left, the worker sessions it started
//! in a column, the tools each one called fanning out to the right, and a side
//! panel with what needs the person (permission requests) and recent activity.
//! Everything comes from session state the shell already holds (`crate::chief`);
//! watching costs no tokens. Only Allow and Deny change anything.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EntityId, EventEmitter, FocusHandle,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder,
    Pixels, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, point, px, size,
};

use crate::agent::{Setting, Thread};
use crate::chief::{self, Digest, Line, Phase, Queued, Role, Slot, ToolUse};
use crate::model::Status;
use crate::t;
use crate::theme::{self, FontSans as _};
use crate::ui::{self, ButtonKind, Tone, Type};

/// A session the shell hands the view: what it keeps about it, and its agent
/// when the agent is running.
#[derive(Clone, PartialEq)]
pub struct Source {
    pub env: PathBuf,
    pub id: SharedString,
    pub title: SharedString,
    /// The project's name, and the environment's branch.
    pub project: SharedString,
    pub branch: SharedString,
    /// The pull request the session opened, while it watches it.
    pub pr: Option<u64>,
    /// The model the session was started with, when the agent isn't running.
    pub model: String,
    pub status: Status,
    pub updated: u64,
    pub thread: Option<Entity<Thread>>,
}

pub enum ChiefEvent {
    /// Answer the permission request `req` of session `id`.
    Answer {
        env: PathBuf,
        id: SharedString,
        req: String,
        allow: bool,
    },
    Open {
        env: PathBuf,
        id: SharedString,
    },
}

impl EventEmitter<ChiefEvent> for ChiefView {}

pub struct ChiefView {
    focus: FocusHandle,
    scroll: ScrollHandle,
    sources: Vec<Source>,
    queued: Vec<Queued>,
    /// A redraw on every change of a running agent, so tool calls show as
    /// they happen.
    watched: Vec<(EntityId, Subscription)>,
    /// What the transcripts of sessions whose agent has stopped hold, read
    /// in the background, with the `updated` they were read at.
    history: HashMap<SharedString, (u64, Digest)>,
    reading: HashSet<SharedString>,
}

/// Column widths and row heights of the board. Fixed, so the connectors can
/// be drawn from the layout without measuring it.
const ORCH_W: f32 = 232.;
const ORCH_H: f32 = 176.;
const LINK_W: f32 = 56.;
const CARD_W: f32 = 340.;
const FAN_W: f32 = 32.;
const CARD_H: f32 = 84.;
const ROW_GAP: f32 = 12.;
const AVATAR: f32 = 40.;
/// Tool chips shown per session before the rest fold into "+N".
const CHIPS: usize = 4;
/// Rows in the activity list.
const ACTIVITY: usize = 8;
/// Sessions of a role not running and quiet for longer than this stay out.
const QUIET_SECS: u64 = 24 * 3600;

/// One worker, read from its source and its agent.
struct Worker {
    at: usize,
    role: Option<Role>,
    task: SharedString,
    phase: Phase,
    said: Option<String>,
    last: Option<String>,
    model: String,
    context: Option<u64>,
    turns: usize,
    tools: Vec<ToolUse>,
    ask: Option<Ask>,
}

/// A permission request waiting on the person.
struct Ask {
    req: String,
    title: String,
    command: String,
}

/// An orchestrator: a session that started others with `arakun agent`.
struct Orchestrator {
    at: usize,
    said: Option<String>,
    model: String,
    started: usize,
}

impl ChiefView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            sources: Vec::new(),
            queued: Vec::new(),
            watched: Vec::new(),
            history: HashMap::new(),
            reading: HashSet::new(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// The sessions to show, and the follow-ups queued with `--after`.
    pub fn set_sources(
        &mut self,
        sources: Vec<Source>,
        queued: Vec<Queued>,
        cx: &mut Context<Self>,
    ) {
        if sources == self.sources && queued == self.queued {
            return;
        }
        let live: HashSet<EntityId> = sources
            .iter()
            .filter_map(|s| s.thread.as_ref().map(Entity::entity_id))
            .collect();
        self.watched.retain(|(id, _)| live.contains(id));
        for thread in sources.iter().filter_map(|s| s.thread.as_ref()) {
            if !self.watched.iter().any(|(id, _)| *id == thread.entity_id()) {
                let sub = cx.observe(thread, |_, _, cx| cx.notify());
                self.watched.push((thread.entity_id(), sub));
            }
        }
        self.sources = sources;
        self.queued = queued;
        self.read_history(cx);
        cx.notify();
    }

    /// Reads, off the main thread, the transcript of each recent session
    /// whose agent stopped: a finished worker, or an orchestrator Arakun put
    /// to rest, still shows its tools and the sessions it started.
    fn read_history(&mut self, cx: &mut Context<Self>) {
        let now = crate::model::unix_now();
        let known: Vec<String> = self.sources.iter().map(|s| s.id.to_string()).collect();
        let due: Vec<(SharedString, u64)> = self
            .sources
            .iter()
            .filter(|s| s.thread.is_none() && now.saturating_sub(s.updated) < QUIET_SECS)
            .filter(|s| {
                self.history
                    .get(&s.id)
                    .is_none_or(|(at, _)| *at != s.updated)
            })
            .filter(|s| !self.reading.contains(&s.id))
            .map(|s| (s.id.clone(), s.updated))
            .collect();
        for (id, updated) in due {
            self.reading.insert(id.clone());
            let path = crate::state::transcript_path(&id);
            let known = known.clone();
            cx.spawn(async move |this, cx| {
                let digest = cx
                    .background_spawn(async move {
                        let known: Vec<&str> = known.iter().map(String::as_str).collect();
                        // No transcript (a server's session, one never run):
                        // nothing more to show than what the shell knows.
                        Thread::read_transcript(&path)
                            .map(|t| chief::digest(&t.entries, &known))
                            .unwrap_or_default()
                    })
                    .await;
                this.update(cx, |v, cx| {
                    v.reading.remove(&id);
                    v.history.insert(id, (updated, digest));
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// What a session's entries say: its agent's now, else its transcript's.
    fn digest_of(&self, s: &Source, known: &[&str], cx: &App) -> Option<Digest> {
        match &s.thread {
            Some(thread) => Some(chief::digest(thread.read(cx).entries(), known)),
            None => self.history.get(&s.id).map(|(_, d)| d.clone()),
        }
    }

    fn read(&self, cx: &App) -> (Vec<Orchestrator>, Vec<Worker>) {
        let known: Vec<&str> = self.sources.iter().map(|s| s.id.as_ref()).collect();
        let digests: Vec<Option<Digest>> = self
            .sources
            .iter()
            .map(|s| self.digest_of(s, &known, cx))
            .collect();
        let mut chiefs = Vec::new();
        // The title each worker was started with: its agent may have
        // renamed it since, and the role is only in that request.
        let mut started: HashMap<&str, Option<&str>> = HashMap::new();
        for (at, s) in self.sources.iter().enumerate() {
            let Some(d) = &digests[at] else { continue };
            let Some(sent) = &d.dispatched else { continue };
            chiefs.push(Orchestrator {
                at,
                said: d.said.clone(),
                model: s
                    .thread
                    .as_ref()
                    .map_or_else(|| s.model.clone(), |t| model_of(s, t.read(cx))),
                started: sent.len(),
            });
            started.extend(sent.iter().map(|d| (d.id.as_str(), d.title.as_deref())));
        }
        let now = crate::model::unix_now();
        let chief_ids: HashSet<usize> = chiefs.iter().map(|c| c.at).collect();
        let mut workers = Vec::new();
        for (at, s) in self.sources.iter().enumerate() {
            if chief_ids.contains(&at) {
                continue;
            }
            let asked = started.get(s.id.as_ref());
            let (role, task) = match asked.copied().flatten() {
                Some(title) if chief::split_title(title).0.is_some() => chief::split_title(title),
                _ => chief::split_title(&s.title),
            };
            let shown = asked.is_some()
                || (role.is_some()
                    && (s.thread.is_some() || now.saturating_sub(s.updated) < QUIET_SECS));
            if !shown {
                continue;
            }
            let d = digests[at].clone().unwrap_or_default();
            let mut w = Worker {
                at,
                role,
                task: task.to_string().into(),
                phase: Phase::of(s.status),
                said: d.said,
                last: d.last,
                model: s.model.clone(),
                context: None,
                turns: d.turns,
                tools: d.tools,
                ask: None,
            };
            if let Some(thread) = &s.thread {
                let t = thread.read(cx);
                w.model = model_of(s, t);
                w.context = t.usage().context_percent();
                w.ask = t.pending_permission().map(|p| {
                    let command = t
                        .entries()
                        .iter()
                        .rev()
                        .find_map(|e| match &**e {
                            crate::agent::Entry::Tool(c) if c.id == p.tool_call_id => {
                                Some(chief::call_command(c))
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| p.title.clone());
                    Ask {
                        req: p.tool_call_id.clone(),
                        title: p.title.clone(),
                        command,
                    }
                });
                if w.ask.is_some() {
                    w.phase = Phase::NeedsYou;
                }
            }
            workers.push(w);
        }
        (chiefs, workers)
    }

    fn label_of(&self, w: &Worker) -> SharedString {
        match w.role {
            Some(r) => r.name().into(),
            None => self.sources[w.at].title.clone(),
        }
    }
}

fn model_of(s: &Source, t: &Thread) -> String {
    t.setting(Setting::Model)
        .map(|(m, _)| m)
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| s.model.clone())
}

impl Render for ChiefView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (chiefs, workers) = self.read(cx);
        let asks: Vec<&Worker> = workers.iter().filter(|w| w.ask.is_some()).collect();
        let header = div()
            .flex_none()
            .px(ui::sp(ui::PAGE_PAD))
            .pt(ui::sp(ui::PAGE_PAD))
            .pb(ui::sp(16.))
            .child(ui::page_title(
                t!("chief-title"),
                Some(
                    t!(
                        "chief-subtitle",
                        sessions = workers.len(),
                        asks = asks.len()
                    )
                    .into_any_element(),
                ),
            ));
        let body = if chiefs.is_empty() && workers.is_empty() && self.queued.is_empty() {
            ui::empty_state(
                "bot",
                &t!("chief-empty-title"),
                &t!("chief-empty-body"),
                None,
            )
            .into_any_element()
        } else {
            // The side panel goes under the board when both don't fit.
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(ui::sp(16.))
                .child(self.render_board(&chiefs, &workers, cx))
                .child(self.render_side(&asks, &workers, cx))
                .into_any_element()
        };
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::background())
            .font_sans()
            .text_color(theme::text())
            .child(header)
            .child(
                div()
                    .id("chief-body")
                    .track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(ui::sp(ui::PAGE_PAD))
                    .pb(ui::sp(32.))
                    .child(body),
            )
    }
}

impl ChiefView {
    fn render_board(
        &self,
        chiefs: &[Orchestrator],
        workers: &[Worker],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slots: Vec<Slot> = workers
            .iter()
            .map(|w| Slot {
                id: self.sources[w.at].id.clone(),
                role: w.role,
                phase: w.phase,
                updated: self.sources[w.at].updated,
            })
            .collect();
        let lines = chief::arrange(&slots, &self.queued);
        let rows = lines.len().max(1) as f32;
        let height = (rows * (CARD_H + ROW_GAP) - ROW_GAP).max(ORCH_H);
        let orch_top = ((height - ORCH_H) / 2.).max(0.);

        // What the connectors need: each line's kind, its color, and where a
        // follow-up's session sits (the nearest session above it).
        let mut wires: Vec<Wire> = Vec::new();
        for (row, line) in lines.iter().enumerate() {
            match line {
                Line::Session(i) => wires.push(Wire::Session {
                    row,
                    color: phase_color(workers[*i].phase),
                    tools: !workers[*i].tools.is_empty(),
                }),
                Line::Queued(_, true) => {
                    let parent = lines[..row]
                        .iter()
                        .rposition(|l| matches!(l, Line::Session(_)))
                        .unwrap_or(row);
                    wires.push(Wire::Chain { row, parent });
                }
                Line::Queued(..) => {}
            }
        }
        let has_chief = !chiefs.is_empty();
        let connectors = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
                paint_wires(bounds, &wires, has_chief, orch_top, window)
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let orchestrators = div()
            .absolute()
            .left_0()
            .top(px(orch_top))
            .w(px(ORCH_W))
            .flex()
            .flex_col()
            .gap(ui::sp(12.))
            .children(if chiefs.is_empty() {
                vec![self.render_no_chief()]
            } else {
                chiefs.iter().map(|c| self.render_chief(c, cx)).collect()
            });

        let mut column = div()
            .absolute()
            .top_0()
            .left(px(ORCH_W + LINK_W))
            .flex()
            .flex_col()
            .gap(ui::sp(12.));
        let mut fans = div()
            .absolute()
            .top_0()
            .left(px(ORCH_W + LINK_W + CARD_W + FAN_W))
            .right_0()
            .flex()
            .flex_col()
            .gap(ui::sp(12.));
        for line in &lines {
            match line {
                Line::Session(i) => {
                    let w = &workers[*i];
                    column = column.child(self.render_worker(w, cx));
                    fans = fans.child(render_tools(w, self.sources[w.at].id.clone()));
                }
                Line::Queued(q, _) => {
                    column = column.child(self.render_queued(*q, &slots, workers));
                    fans = fans.child(div().h(px(CARD_H)));
                }
            }
        }

        ui::surface_card()
            .flex_1()
            .min_w(px(ORCH_W + LINK_W + CARD_W + FAN_W + 200.))
            .child(
                div()
                    .flex()
                    .px(ui::sp(24.))
                    .pt(ui::sp(16.))
                    .pb(ui::sp(12.))
                    .child(ui::overline(&t!("chief-column-orchestrator")).w(px(ORCH_W + LINK_W)))
                    .child(ui::overline(&t!("chief-column-sessions")).w(px(CARD_W + FAN_W)))
                    .child(ui::overline(&t!("chief-column-tools"))),
            )
            .child(
                div().px(ui::sp(24.)).pb(ui::sp(24.)).child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(height))
                        .child(connectors)
                        .child(orchestrators)
                        .child(column)
                        .child(fans),
                ),
            )
            .into_any_element()
    }

    fn render_chief(&self, c: &Orchestrator, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.sources[c.at];
        let (env, id) = (s.env.clone(), s.id.clone());
        let phase = Phase::of(s.status);
        let name = t!("chief-orchestrator-name");
        ui::labelled(
            div().id(("chief-orchestrator", c.at)),
            gpui::Role::Button,
            t!("chief-open-session", name = &*s.title),
        )
        .h(px(ORCH_H))
        .flex()
        .flex_col()
        .gap(ui::sp(8.))
        .p(ui::sp(16.))
        .rounded(ui::rad(ui::RADIUS_LG))
        .border_1()
        .border_color(theme::border())
        .bg(theme::background())
        .cursor_pointer()
        .hover(|d| d.bg(theme::fill_hover()))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(ChiefEvent::Open {
                env: env.clone(),
                id: id.clone(),
            })
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(ui::sp(12.))
                .child(avatar(
                    None,
                    // Between turns the orchestrator rests rather than celebrates.
                    match phase {
                        Phase::Done => Mood::Calm,
                        p => Mood::of(p, false),
                    },
                    AVATAR,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .flex_1()
                        .child(ui::text(Type::Heading, theme::text(), name))
                        .child(
                            ui::mono(join_dots(&[&c.model, &phase.word()]), theme::text_faint())
                                .truncate(),
                        ),
                ),
        )
        .child(
            ui::text(
                Type::Body,
                theme::text_muted(),
                c.said.clone().unwrap_or_else(|| s.title.to_string()),
            )
            .min_w_0()
            .text_ellipsis()
            .line_clamp(3),
        )
        .child(div().flex_1())
        .child(ui::text(
            Type::Caption,
            theme::text_faint(),
            t!("chief-orchestrator-started", count = c.started),
        ))
        .into_any_element()
    }

    fn render_no_chief(&self) -> AnyElement {
        div()
            .h(px(ORCH_H))
            .flex()
            .flex_col()
            .gap(ui::sp(8.))
            .p(ui::sp(16.))
            .rounded(ui::rad(ui::RADIUS_LG))
            .border_1()
            .border_color(theme::border_subtle())
            .child(avatar(None, Mood::Queued, AVATAR))
            .child(ui::text(
                Type::Heading,
                theme::text_muted(),
                t!("chief-orchestrator-none"),
            ))
            .child(ui::text(
                Type::Caption,
                theme::text_faint(),
                t!("chief-orchestrator-none-body"),
            ))
            .into_any_element()
    }

    fn render_worker(&self, w: &Worker, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.sources[w.at];
        let (env, id) = (s.env.clone(), s.id.clone());
        let looping = w.tools.iter().any(|t| t.looping);
        let mood = Mood::of(w.phase, looping);
        let label = self.label_of(w);
        let mut meta = vec![s.project.to_string()];
        meta.push(match s.pr {
            Some(n) => format!("#{n}"),
            None => s.branch.to_string(),
        });
        if let Some(pct) = w.context {
            meta.push(t!("chief-context", pct = pct).to_string());
        }
        if w.turns > 0 {
            meta.push(t!("chief-turns", count = w.turns).to_string());
        }
        if let Some(last) = &w.last {
            meta.push(last.clone());
        }
        let needs_you = w.phase == Phase::NeedsYou;
        let line = w.said.clone().unwrap_or_else(|| w.task.to_string());
        ui::labelled(
            div().id(("chief-session", w.at)),
            gpui::Role::Button,
            t!("chief-open-session", name = &*s.title),
        )
        .h(px(CARD_H))
        .w(px(CARD_W))
        .flex()
        .items_center()
        .gap(ui::sp(12.))
        .px(ui::sp(12.))
        .rounded(ui::rad(ui::RADIUS_LG))
        .border_1()
        .border_color(if needs_you {
            theme::needs_you()
        } else {
            theme::border()
        })
        .bg(theme::background())
        .cursor_pointer()
        .hover(|d| d.bg(theme::fill_hover()))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(ChiefEvent::Open {
                env: env.clone(),
                id: id.clone(),
            })
        }))
        .child(avatar(w.role, mood, AVATAR))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(ui::sp(2.))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(ui::sp(6.))
                        .min_w_0()
                        .child(
                            // The role's color stays on the avatar: as text,
                            // the lighter hues fall under contrast in light mode.
                            ui::text(Type::Label, theme::text(), label)
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate(),
                        )
                        .when_some(w.role, |d, r| {
                            d.child(
                                ui::text(Type::Caption, theme::text_faint(), r.duty()).truncate(),
                            )
                        })
                        .child(div().flex_1())
                        .child(phase_tag(w.phase, looping)),
                )
                .child(ui::text(Type::Body, theme::text(), line).truncate())
                .child(ui::mono(meta.join(" · "), theme::text_faint()).truncate()),
        )
        .into_any_element()
    }

    fn render_queued(&self, q: usize, slots: &[Slot], workers: &[Worker]) -> AnyElement {
        let chain = &self.queued[q];
        let (role, task) = chief::split_title(&chain.title);
        let after = slots
            .iter()
            .position(|s| s.id == chain.after)
            .map(|i| self.label_of(&workers[i]))
            .unwrap_or_else(|| chain.after.clone());
        let label: SharedString = match role {
            Some(r) => r.name().into(),
            None => task.to_string().into(),
        };
        let waits = if chain.waiting_quota {
            t!("chief-queued-quota")
        } else {
            t!("chief-queued-after", name = &*after)
        };
        div()
            .h(px(CARD_H))
            .w(px(CARD_W))
            .flex()
            .items_center()
            .gap(ui::sp(12.))
            .px(ui::sp(12.))
            .rounded(ui::rad(ui::RADIUS_LG))
            .border_1()
            .border_color(theme::border_subtle())
            .child(avatar(role, Mood::Queued, AVATAR))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(ui::sp(2.))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(ui::sp(6.))
                            .child(
                                ui::text(Type::Label, theme::text_muted(), label)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .child(div().flex_1())
                            .child(phase_tag(Phase::Queued, false)),
                    )
                    .child(ui::text(Type::Body, theme::text_subtle(), task.to_string()).truncate())
                    .child(
                        ui::mono(join_dots(&[&chain.model, &waits]), theme::text_faint())
                            .truncate(),
                    ),
            )
            .into_any_element()
    }

    fn render_side(
        &self,
        asks: &[&Worker],
        workers: &[Worker],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut side = div()
            .w(px(320.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(ui::sp(16.));
        for w in asks {
            side = side.child(self.render_ask(w, cx));
        }
        let now = crate::model::unix_now();
        let mut recent: Vec<&Worker> = workers.iter().collect();
        recent.sort_by_key(|w| std::cmp::Reverse(self.sources[w.at].updated));
        recent.truncate(ACTIVITY);
        let rows = recent.into_iter().map(|w| {
            let s = &self.sources[w.at];
            let detail = w
                .last
                .clone()
                .or_else(|| w.said.clone())
                .unwrap_or_else(|| w.task.to_string());
            div()
                .flex()
                .gap(ui::sp(8.))
                .py(ui::sp(8.))
                .border_b_1()
                .border_color(theme::border_subtle())
                .child(
                    div()
                        .w(px(2.))
                        .flex_none()
                        .rounded(ui::rad(ui::RADIUS_SM))
                        .bg(w.role.map_or(theme::border_strong(), Role::color)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(ui::sp(2.))
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .flex()
                                .gap(ui::sp(6.))
                                .child(
                                    ui::text(Type::Label, theme::text(), self.label_of(w))
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate(),
                                )
                                .child(ui::text(Type::Caption, theme::text_faint(), w.phase.word()))
                                .child(div().flex_1())
                                .child(ui::text(
                                    Type::Caption,
                                    theme::text_faint(),
                                    crate::account::ago(s.updated, now),
                                )),
                        )
                        .child(ui::mono(detail, theme::text_subtle()).truncate()),
                )
        });
        side.child(
            ui::surface_card()
                .p(ui::sp(16.))
                .child(ui::heading(t!("chief-activity")))
                .child(div().flex().flex_col().mt(ui::sp(8.)).children(rows)),
        )
        .into_any_element()
    }

    /// A permission card, as docs/design.md has it: who asks and what, the
    /// command in mono, Deny on the left and Allow on the right.
    fn render_ask(&self, w: &Worker, cx: &mut Context<Self>) -> AnyElement {
        let Some(ask) = &w.ask else {
            return div().into_any_element();
        };
        let s = &self.sources[w.at];
        let answer = |allow: bool| {
            let (env, id, req) = (s.env.clone(), s.id.clone(), ask.req.clone());
            cx.listener(move |_, _, _, cx| {
                cx.emit(ChiefEvent::Answer {
                    env: env.clone(),
                    id: id.clone(),
                    req: req.clone(),
                    allow,
                })
            })
        };
        let deny = answer(false);
        let allow = answer(true);
        let who = self.label_of(w);
        div()
            .flex()
            .flex_col()
            .gap(ui::sp(12.))
            .p(ui::sp(16.))
            .rounded(ui::rad(ui::RADIUS_XL))
            .border_1()
            .border_color(theme::needs_you())
            .bg(theme::fill_raised())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(ui::sp(8.))
                    .child(avatar(w.role, Mood::Asks, 24.))
                    .child(
                        ui::text(Type::Label, theme::text(), t!("chief-asks", name = &*who))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate(),
                    ),
            )
            .child(
                div()
                    .px(ui::sp(12.))
                    .py(ui::sp(8.))
                    .rounded(ui::rad(ui::RADIUS))
                    .border_1()
                    .border_color(theme::border())
                    .bg(theme::background())
                    .child(ui::text(Type::Mono, theme::text(), ask.command.clone()).line_clamp(4)),
            )
            .when(ask.title != ask.command, |d| {
                d.child(ui::text(
                    Type::Caption,
                    theme::text_subtle(),
                    ask.title.clone(),
                ))
            })
            .child(
                div()
                    .flex()
                    .gap(ui::sp(8.))
                    .child(
                        ui::button(
                            ("chief-deny", w.at),
                            t!("chief-deny"),
                            ButtonKind::Outline,
                            true,
                        )
                        .flex_1()
                        .on_click(deny),
                    )
                    .child(
                        ui::button(
                            ("chief-allow", w.at),
                            t!("chief-allow"),
                            ButtonKind::Primary,
                            true,
                        )
                        .flex_1()
                        .on_click(allow),
                    ),
            )
            .into_any_element()
    }
}

fn render_tools(w: &Worker, id: SharedString) -> AnyElement {
    let shown = w.tools.iter().take(CHIPS);
    let rest = w.tools.len().saturating_sub(CHIPS);
    div()
        .id(SharedString::from(format!("chief-tools-{id}")))
        .h(px(CARD_H))
        .flex()
        .items_center()
        .gap(ui::sp(8.))
        .children(shown.map(|tool| {
            let (border, fg) = if tool.looping {
                (theme::attention().into(), theme::attention().into())
            } else if tool.running {
                (theme::working(), theme::working())
            } else {
                (theme::border(), theme::text())
            };
            let label = if tool.looping {
                t!(
                    "chief-tool-loop",
                    name = tool.name.clone(),
                    count = tool.count
                )
            } else {
                t!("chief-tool", name = tool.name.clone(), count = tool.count)
            };
            div()
                .id(SharedString::from(format!(
                    "chief-tool-{}-{}",
                    w.at, tool.name
                )))
                .role(gpui::Role::Label)
                .aria_label(label.clone())
                .tooltip(ui::tip_text(label))
                .flex()
                .flex_none()
                .items_center()
                .gap(ui::sp(6.))
                .h(px(ui::CONTROL_H))
                .px(ui::sp(8.))
                .rounded(ui::rad(ui::RADIUS))
                .border_1()
                .border_color(border)
                .bg(theme::background())
                .when(tool.looping, |d| {
                    d.child(ui::icon("rotate-ccw", 12.).text_color(fg))
                })
                .child(ui::mono(tool.name.clone(), fg))
                .child(ui::mono(tool.count.to_string(), theme::text_faint()))
        }))
        .when(rest > 0, |d| {
            d.child(ui::mono(
                t!("chief-tools-more", count = rest),
                theme::text_faint(),
            ))
        })
        .into_any_element()
}

/// The parts that are known, between middle dots.
fn join_dots(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn phase_tag(phase: Phase, looping: bool) -> AnyElement {
    if looping && phase == Phase::Working {
        return ui::tag(t!("chief-phase-looping"), Tone::Warning).into_any_element();
    }
    let tone = match phase {
        Phase::NeedsYou => Tone::Accent,
        Phase::Working => Tone::Info,
        Phase::Failed => Tone::Danger,
        Phase::Queued | Phase::Done => Tone::Neutral,
    };
    ui::tag(phase.word(), tone).into_any_element()
}

/// The connector's color for a session: blue while it works, the accent when
/// it needs you, quiet otherwise.
fn phase_color(phase: Phase) -> Hsla {
    match phase {
        Phase::NeedsYou => theme::needs_you(),
        Phase::Working => theme::working(),
        Phase::Failed => theme::error().into(),
        Phase::Queued | Phase::Done => theme::border_strong(),
    }
}

/// A line of the board to connect.
#[derive(Clone, Copy)]
enum Wire {
    Session {
        row: usize,
        color: Hsla,
        tools: bool,
    },
    /// A follow-up at `row`, queued after the session at `parent`.
    Chain { row: usize, parent: usize },
}

fn paint_wires(
    bounds: Bounds<Pixels>,
    wires: &[Wire],
    has_chief: bool,
    orch_top: f32,
    window: &mut Window,
) {
    let o = bounds.origin;
    let at = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    let mid = |row: usize| row as f32 * (CARD_H + ROW_GAP) + CARD_H / 2.;
    let stroke =
        |from: gpui::Point<Pixels>, to: gpui::Point<Pixels>, color: Hsla, window: &mut Window| {
            let mut p = PathBuilder::stroke(px(1.5));
            p.move_to(from);
            let dx = (to.x - from.x) * 0.5;
            p.cubic_bezier_to(to, point(from.x + dx, from.y), point(to.x - dx, to.y));
            if let Ok(path) = p.build() {
                window.paint_path(path, color);
            }
        };
    let card_left = ORCH_W + LINK_W;
    let card_right = card_left + CARD_W;
    let hub = at(ORCH_W, orch_top + ORCH_H / 2.);
    for wire in wires {
        match *wire {
            Wire::Session { row, color, tools } => {
                if has_chief {
                    stroke(hub, at(card_left, mid(row)), color, window);
                }
                if tools {
                    stroke(
                        at(card_right, mid(row)),
                        at(card_right + FAN_W, mid(row)),
                        theme::border_strong(),
                        window,
                    );
                }
            }
            Wire::Chain { row, parent } => {
                // A bracket on the column's left edge, from the session to the
                // follow-up waiting on it.
                let x = card_left - 12.;
                let mut p = PathBuilder::stroke(px(1.5));
                p.move_to(at(card_left, mid(parent)));
                p.line_to(at(x, mid(parent)));
                p.line_to(at(x, mid(row)));
                p.line_to(at(card_left, mid(row)));
                if let Ok(path) = p.build() {
                    window.paint_path(path, theme::text_faint());
                }
            }
        }
    }
    // The hub's own dot, where the lines leave the orchestrator.
    if has_chief && !wires.is_empty() {
        let r = px(3.);
        window.paint_quad(gpui::fill(
            Bounds::new(point(hub.x - r, hub.y - r), size(r * 2., r * 2.)),
            theme::text_subtle(),
        ));
    }
}

/// What an avatar's eyes say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mood {
    Calm,
    Working,
    Asks,
    Queued,
    Done,
    Stuck,
}

impl Mood {
    fn of(phase: Phase, looping: bool) -> Mood {
        match phase {
            Phase::NeedsYou => Mood::Asks,
            Phase::Working if looping => Mood::Stuck,
            Phase::Working => Mood::Working,
            Phase::Queued => Mood::Queued,
            Phase::Failed => Mood::Stuck,
            Phase::Done => Mood::Done,
        }
    }
}

/// The avatars are 10 by 10 cells: one body for all, an accessory per role
/// (`a`), and eyes and mouth that change with the mood.
const BODY: [&str; 10] = [
    "..........",
    "..........",
    "..........",
    "..######..",
    ".########.",
    ".########.",
    ".########.",
    ".########.",
    "..######..",
    "..##..##..",
];

fn accessory(role: Option<Role>) -> [&'static str; 6] {
    match role {
        Some(Role::Tuerca) => [
            "...aaaa...",
            "..aa..aa..",
            "...aaaa...",
            "..........",
            "..........",
            "..........",
        ],
        Some(Role::Crono) => [
            "..a....a..",
            "..aa..aa..",
            "....aa....",
            "..........",
            "..........",
            "..........",
        ],
        Some(Role::Vigia) => [
            "....aaa...",
            "....a.....",
            "....a.....",
            "..........",
            "..........",
            "..........",
        ],
        Some(Role::Escriba) => [
            ".......a..",
            "......a...",
            ".....a....",
            "..........",
            "..........",
            "..........",
        ],
        Some(Role::Sabueso) => [
            "..........",
            "..........",
            "..........",
            "a........a",
            "a........a",
            "a........a",
        ],
        Some(Role::Pincel) => [
            "......a...",
            "..aaaaa...",
            ".aaaaaaa..",
            "..........",
            "..........",
            "..........",
        ],
        Some(Role::Voz) => [
            "..........",
            "..aaaaaa..",
            ".a......a.",
            ".a......a.",
            "a........a",
            "..........",
        ],
        Some(Role::Cuentas) => [
            "....aa....",
            "...a..a...",
            "....aa....",
            "..........",
            "..........",
            "..........",
        ],
        // The orchestrator: a crown.
        None => [
            "..a.aa.a..",
            "..aaaaaa..",
            "..........",
            "..........",
            "..........",
            "..........",
        ],
    }
}

/// Eye whites (`w`) and dark marks (`k`) over the body, rows 5 to 8.
fn face(mood: Mood) -> [&'static str; 4] {
    match mood {
        Mood::Calm | Mood::Asks => ["..ww..ww..", "..wk..wk..", "....kk....", ".........."],
        Mood::Working => ["..wk..wk..", "..wk..wk..", "....kk....", ".........."],
        Mood::Queued => ["..........", "..kk..kk..", "..........", ".........."],
        Mood::Done => ["..........", "..ww..ww..", "...k..k...", "....kk...."],
        Mood::Stuck => ["..kw..kw..", "..wk..wk..", "...kkkk...", ".........."],
    }
}

/// A worker's avatar: the shared body in its role's color (gray while
/// queued), its accessory, and eyes that say how it is doing. Asking for
/// something adds the accent's mark, the one place the avatar uses it.
fn avatar(role: Option<Role>, mood: Mood, side: f32) -> AnyElement {
    let body = match (role, mood) {
        (_, Mood::Queued) => theme::border_strong(),
        (Some(r), _) => r.color(),
        (None, _) => theme::text_muted(),
    };
    let trim = if mood == Mood::Queued {
        theme::border()
    } else {
        theme::text_subtle()
    };
    let (white, ink, badge) = (theme::brand_paper(), theme::brand_ink(), theme::needs_you());
    let acc = accessory(role);
    let eyes = face(mood);
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _: &mut App| {
            let cell = bounds.size.width / 10.;
            let mut put = |col: usize, row: usize, color: Hsla| {
                let origin = point(
                    bounds.origin.x + cell * col as f32,
                    bounds.origin.y + cell * row as f32,
                );
                window.paint_quad(gpui::fill(Bounds::new(origin, size(cell, cell)), color));
            };
            for (row, line) in BODY.iter().enumerate() {
                for (col, c) in line.bytes().enumerate() {
                    if c == b'#' {
                        put(col, row, body);
                    }
                }
            }
            for (row, line) in acc.iter().enumerate() {
                for (col, c) in line.bytes().enumerate() {
                    if c == b'a' {
                        put(col, row, trim);
                    }
                }
            }
            for (i, line) in eyes.iter().enumerate() {
                for (col, c) in line.bytes().enumerate() {
                    match c {
                        b'w' => put(col, i + 5, white),
                        b'k' => put(col, i + 5, ink),
                        _ => {}
                    }
                }
            }
            if mood == Mood::Asks {
                for (col, row) in [(8, 0), (9, 0), (8, 1), (9, 1)] {
                    put(col, row, badge);
                }
            }
        },
    )
    .flex_none()
    .size(px(side))
    .into_any_element()
}
