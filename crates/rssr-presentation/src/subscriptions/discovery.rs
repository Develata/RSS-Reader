use url::Url;

/// The host forwards this request to its existing subscription service.
/// A choice uses the selected feed as input and the discovered page as fallback.
#[derive(Debug, PartialEq, Eq)]
pub struct AddRequest {
    pub raw_url: String,
    pub fallback_site_url: Option<Url>,
    pub token: u64,
}

/// One form. Keep the application's candidate type intact, including its
/// display metadata. The rules need only its URL, and only when selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery<C> {
    draft: String,
    submitted: Option<String>,
    token: u64,
    choices: Option<(Url, Vec<C>)>,
}

impl<C> Default for Discovery<C> {
    fn default() -> Self {
        Self { draft: String::new(), submitted: None, token: 0, choices: None }
    }
}

impl<C> Discovery<C> {
    pub fn draft(&self) -> &str {
        &self.draft
    }

    pub fn change_draft(&mut self, value: String) {
        self.choices = None;
        self.draft = value;
    }

    pub fn pending_token(&self) -> Option<u64> {
        self.submitted.as_ref().map(|_| self.token)
    }

    pub fn candidates(&self) -> &[C] {
        self.choices.as_ref().map_or(&[], |(_, items)| items.as_slice())
    }

    pub fn cancel_choices(&mut self) {
        self.choices = None;
    }

    pub fn begin_add(&mut self) -> Option<AddRequest> {
        if self.submitted.is_some() {
            return None;
        }
        Some(self.start(self.draft.clone(), None))
    }

    /// Selection consumes the batch only after validating the index. No
    /// candidate or page URL needs to be cloned to construct the command.
    pub fn select(&mut self, index: usize, url: impl FnOnce(C) -> Url) -> Option<AddRequest> {
        if self.submitted.is_some() || index >= self.candidates().len() {
            return None;
        }
        let (page, mut choices) = self.choices.take()?;
        let raw_url = url(choices.swap_remove(index)).into();
        Some(self.start(raw_url, Some(page)))
    }

    fn start(&mut self, raw_url: String, fallback_site_url: Option<Url>) -> AddRequest {
        self.token = self.token.wrapping_add(1);
        self.submitted = Some(self.draft.clone());
        AddRequest { raw_url, fallback_site_url, token: self.token }
    }

    /// Deliver candidates before finishing the add. True means that the
    /// originating draft still owns this choice and its prompt.
    pub fn offer(&mut self, token: u64, page_url: Url, candidates: Vec<C>) -> bool {
        if token != self.token || self.submitted.as_deref() != Some(self.draft.as_str()) {
            return false;
        }
        self.choices = Some((page_url, candidates));
        true
    }

    /// A committed subscription counts as saved even if its first refresh
    /// failed. A failed or unknown write always keeps the draft for review.
    pub fn finish(&mut self, token: u64, saved: bool) {
        if token == self.token
            && let Some(submitted) = self.submitted.take()
            && saved
            && submitted == self.draft
        {
            self.draft.clear();
        }
    }
}
