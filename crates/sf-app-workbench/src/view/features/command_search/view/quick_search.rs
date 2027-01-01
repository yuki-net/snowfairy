use super::*;

impl QuickSearch {
    pub(crate) fn set_locale_packs(
        &mut self,
        packs: &[sf_protocol::localization::LocalePack],
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        let _ = self.locale.replace_external(packs);
        let _ = self.locale.set_active(locale);
        cx.notify();
    }
    pub(crate) fn new(
        cx: &mut Context<Self>,
        on_event: impl Fn(QuickSearchEvent, &mut Window, &mut Context<QuickSearch>) + 'static,
    ) -> Self {
        let search = cx.new(|cx| SearchInput::new("", cx));
        let focus_handle = search.read(cx).focus_handle(cx);
        let subscription = cx.subscribe(
            &search,
            |this, _, event: &SearchInputEvent, cx| match event {
                SearchInputEvent::Changed(_) => {
                    this.refresh_matches(cx);
                    cx.notify();
                }
                SearchInputEvent::Submitted(_) => {
                    this.pending_submit = true;
                    cx.notify();
                }
            },
        );
        Self {
            focus_handle,
            search,
            _search_subscription: subscription,
            pending_submit: false,
            universal: false,
            category: SearchCategory::All,
            locale: sf_ui_kit::localization::Localizer::bundled(),
            path_title: None,
            input_mode: None,
            provider: CommandSearchProvider::default(),
            matches: Vec::new(),
            selected_index: 0,
            on_event: Box::new(on_event),
            results_scroll: ScrollState::new(),
        }
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    pub(crate) fn open(&mut self, provider: CommandSearchProvider, cx: &mut Context<Self>) {
        self.path_title = None;
        self.input_mode = None;
        self.provider = provider;
        self.selected_index = 0;
        self.search
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        self.refresh_matches(cx);
        cx.notify();
    }

    pub(crate) fn open_universal(
        &mut self,
        provider: CommandSearchProvider,
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        self.universal = true;
        self.category = SearchCategory::All;
        self.selected_index = 0;
        let _ = self.locale.set_active(locale);
        let placeholder = self.t("quick-search.placeholder");
        self.search
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        self.open(provider, cx);
    }

    pub(super) fn t(&self, key: &str) -> String {
        self.locale
            .resolve(&sf_protocol::localization::MessageId::new(key))
    }

    pub(super) fn select_category(&mut self, category: SearchCategory, cx: &mut Context<Self>) {
        self.category = category;
        self.selected_index = 0;
        self.refresh_matches(cx);
        cx.notify();
    }

    pub(crate) fn open_path(&mut self, title: &str, suggested: &str, cx: &mut Context<Self>) {
        self.path_title = Some(title.to_owned());
        self.input_mode = Some(QuickInputMode::Path);
        self.selected_index = 0;
        let query = suggested.to_owned();
        self.search.update(cx, |input, cx| {
            input.set_placeholder("relative/path.ts".to_owned(), cx);
            input.set_text(query, cx);
            input.select_all(cx);
        });
        self.refresh_matches(cx);
        cx.notify();
    }

    pub(super) fn refresh_matches(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_owned();
        self.matches =
            if self.path_title.is_some() || (self.universal && !self.category.available()) {
                Vec::new()
            } else {
                self.provider.search(&query)
            };
        self.selected_index = self
            .selected_index
            .min(self.matches.len().saturating_sub(1));
    }

    pub(super) fn previous(&mut self, _: &SearchPrevious, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = previous_selection(self.selected_index, self.matches.len()) {
            self.selected_index = index;
            cx.notify();
        }
    }

    pub(super) fn next(&mut self, _: &SearchNext, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = next_selection(self.selected_index, self.matches.len()) {
            self.selected_index = index;
            cx.notify();
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_owned();
        if let Some(QuickInputMode::Path) = self.input_mode {
            (self.on_event)(QuickSearchEvent::SubmitPath(query), window, cx);
            return;
        }
        if let Some(command) = selected_command(&self.matches, self.selected_index) {
            (self.on_event)(QuickSearchEvent::Execute(command), window, cx);
        }
    }

    pub(super) fn submit_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.submit(window, cx);
    }

    pub(super) fn dismiss(
        &mut self,
        _: &SearchDismiss,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        (self.on_event)(QuickSearchEvent::Dismiss, window, cx);
    }

    pub(super) fn execute_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.matches.get(index) {
            (self.on_event)(QuickSearchEvent::Execute(item.command.clone()), window, cx);
        }
    }
}
