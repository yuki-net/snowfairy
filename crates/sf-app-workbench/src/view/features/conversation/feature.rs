use crate::view::features::{localizer, translate as tr};
use gpui::{Context, Render, Window, div, prelude::*, px};
use sf_app_core::state::{ConversationRecord, Project};
use sf_protocol::ids::{ConversationId, ProjectId};
use sf_ui_kit::components::{ButtonAlign, ButtonOptions, ButtonSize, ButtonVariant, button_with};
use sf_ui_kit::theme;
use sf_ui_kit::tokens;
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) enum ConversationEvent {
    RegisterProject,
    RegisterSource(ProjectId),
    Create {
        project: ProjectId,
        primary: PathBuf,
        sub: Option<PathBuf>,
    },
    Switch(ConversationId),
    Source(sf_app_core::state::SourceRole),
}

pub(crate) struct ConversationFeature {
    pub(crate) records: Vec<ConversationRecord>,
    pub(crate) active: Option<ConversationId>,
    pub(crate) context: Option<ConversationId>,
    projects: Vec<Project>,
    selected_project: Option<ProjectId>,
    primary: Option<PathBuf>,
    sub: Option<PathBuf>,
    error: Option<String>,
    _focus_scope: Option<gpui::Subscription>,
}
impl gpui::EventEmitter<ConversationEvent> for ConversationFeature {}
impl ConversationFeature {
    pub(crate) fn new() -> Self {
        Self {
            records: Vec::new(),
            active: None,
            context: None,
            projects: Vec::new(),
            selected_project: None,
            primary: None,
            sub: None,
            error: None,
            _focus_scope: None,
        }
    }
    pub(crate) fn new_in(cx: &mut Context<Self>) -> Self {
        let mut feature = Self::new();
        feature._focus_scope =
            Some(cx.observe_global::<sf_ui_kit::focus_scope::FocusScope>(|_, cx| cx.notify()));
        feature
    }
    fn select_project(&mut self, id: ProjectId) {
        self.primary = self
            .projects
            .iter()
            .find(|project| project.id() == &id)
            .map(|project| project.root().to_owned());
        self.sub = None;
        self.selected_project = Some(id);
    }
    pub(crate) fn update(
        &mut self,
        records: Vec<ConversationRecord>,
        projects: Vec<Project>,
        error: Option<String>,
        active: ConversationId,
        cx: &mut Context<Self>,
    ) {
        let switched = self.active.as_ref() != Some(&active);
        self.records = records;
        self.projects = projects;
        self.error = error;
        if switched || self.selected_project.is_none() {
            let selected = self
                .records
                .iter()
                .find(|record| record.id == active)
                .and_then(|record| project_of(&self.projects, record))
                .map(|project| project.id().clone())
                .or_else(|| self.projects.first().map(|project| project.id().clone()));
            if let Some(selected) = selected
                && self.selected_project.as_ref() != Some(&selected)
            {
                self.select_project(selected);
            }
        }
        self.active = Some(active);
        cx.notify();
    }
}

fn project_of<'a>(projects: &'a [Project], record: &ConversationRecord) -> Option<&'a Project> {
    let current = record.workspace.root.as_deref();
    let parked = record
        .other_workspace
        .as_ref()
        .and_then(|workspace| workspace.root.as_deref());
    projects.iter().find(|project| {
        project
            .sources()
            .any(|source| Some(source.as_path()) == current || Some(source.as_path()) == parked)
    })
}

fn action_options(primary: bool, full_width: bool, align: ButtonAlign) -> ButtonOptions {
    let mut options = ButtonOptions::new(ButtonSize::Sm);
    options.variant = ButtonVariant::Outline;
    options.primary = primary;
    options.full_width = full_width;
    options.align = align;
    options
}

impl Render for ConversationFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = localizer(cx);
        let colors = theme::colors(cx);
        let sources = self
            .projects
            .iter()
            .find(|project| Some(project.id()) == self.selected_project.as_ref())
            .map(|project| project.sources().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        let mut view = div()
            .flex()
            .flex_col()
            .gap(tokens::spacing::SM)
            .min_w(px(0.0))
            .text_size(tokens::typography::FONT_BODY)
            .line_height(tokens::typography::LINE_HEIGHT_BODY)
            .text_color(colors.text_primary)
            .child(
                button_with(
                    "conversation-register-project",
                    tr(&locale, "conversation.register-project"),
                    action_options(false, true, ButtonAlign::Start),
                    cx,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ConversationEvent::RegisterProject))),
            )
            .children(self.error.clone());
        for (index, project) in self.projects.iter().enumerate() {
            let id = project.id().clone();
            let selected = Some(&id) == self.selected_project.as_ref();
            view = view.child(
                button_with(
                    ("conversation-project", index),
                    project.display_name().to_owned(),
                    action_options(selected, true, ButtonAlign::Start),
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_project(id.clone());
                    cx.notify();
                })),
            );
        }
        if let Some(project) = self.selected_project.clone() {
            view = view.child(
                button_with(
                    "conversation-add-repository",
                    tr(&locale, "conversation.add-repository"),
                    action_options(false, true, ButtonAlign::Start),
                    cx,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(ConversationEvent::RegisterSource(project.clone()))
                })),
            );
        }
        view = view.child(div().child(tr(&locale, "conversation.select-source")));
        view = view.children(sources.iter().enumerate().map(|(index, source)| {
            let primary_source = source.clone();
            div()
                .flex()
                .flex_col()
                .gap(tokens::spacing::XS)
                .child(
                    div()
                        .whitespace_nowrap()
                        .child(source.display().to_string()),
                )
                .child(
                    div().flex().gap(tokens::spacing::XS).child(
                        button_with(
                            ("conversation-source-primary", index),
                            tr(&locale, "conversation.primary"),
                            action_options(
                                self.primary.as_ref() == Some(source),
                                false,
                                ButtonAlign::Center,
                            ),
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.sub.as_ref() == Some(&primary_source) {
                                this.sub = None;
                            }
                            this.primary = Some(primary_source.clone());
                            cx.notify();
                        })),
                    ),
                )
        }));
        if let (Some(project), Some(primary)) =
            (self.selected_project.clone(), self.primary.clone())
        {
            let sub = self.sub.clone();
            view = view.child(
                button_with(
                    "conversation-create",
                    tr(&locale, "conversation.create"),
                    action_options(true, true, ButtonAlign::Start),
                    cx,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(ConversationEvent::Create {
                        project: project.clone(),
                        primary: primary.clone(),
                        sub: sub.clone(),
                    });
                })),
            );
        }
        let visible_records = self
            .records
            .iter()
            .filter(|record| {
                project_of(&self.projects, record)
                    .is_some_and(|project| Some(project.id()) == self.selected_project.as_ref())
            })
            .collect::<Vec<_>>();
        view = view.children(visible_records.iter().enumerate().map(|(index, record)| {
            let id = record.id.clone();
            let active = self.active.as_ref() == Some(&id);
            let mut options = ButtonOptions::new(ButtonSize::Md);
            options.variant = ButtonVariant::Soft;
            options.selected = active;
            options.full_width = true;
            options.align = ButtonAlign::Start;
            button_with(
                ("conversation-record", index),
                tr(&locale, "conversation.record-title").replace("{n}", &(index + 1).to_string()),
                options,
                cx,
            )
            .on_click(
                cx.listener(move |_, _, _, cx| cx.emit(ConversationEvent::Switch(id.clone()))),
            )
        }));
        let active_record = self
            .records
            .iter()
            .find(|record| {
                self.context
                    .as_ref()
                    .or(self.active.as_ref())
                    .is_some_and(|id| &record.id == id)
            })
            .cloned();
        if let Some(record) = active_record {
            let number = self
                .records
                .iter()
                .position(|candidate| candidate.id == record.id)
                .map_or(1, |index| index + 1);
            let title =
                tr(&locale, "conversation.record-title").replace("{n}", &number.to_string());
            let root = record
                .workspace
                .root
                .as_ref()
                .map(|root| root.display().to_string())
                .unwrap_or_default();
            view = view
                .child(
                    div()
                        .whitespace_nowrap()
                        .child(tr(&locale, "conversation.target").replace("{title}", &title)),
                )
                .child(
                    button_with(
                        "conversation-target-primary",
                        tr(&locale, "conversation.primary-path").replace("{path}", &root),
                        action_options(true, true, ButtonAlign::Start),
                        cx,
                    )
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.emit(ConversationEvent::Source(
                            sf_app_core::state::SourceRole::Primary,
                        ))
                    })),
                );
        }
        view
    }
}
