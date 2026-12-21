//! One settings mount owns its inputs and profile reads. The host owns the
//! transfer until completion, even if that mount has disappeared.
use super::{
    Notice, PullOutcome, PullTicket, SettingsSession, UserSettings, request_lifecycle::Identity,
};

#[cfg(feature = "command-types")]
pub mod report;

pub const DOWNLOAD_CONFIRMATION: &str =
    "从 WebDAV 下载配置会覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击才会执行。";
pub const FOLLOW_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

#[derive(Default)]
pub(super) struct WebDav {
    owner: Identity,
    card: Card,
    request: Option<ProfileTicket>,
    syncing: bool,
    following: Option<Identity>,
}

/// Borrow only while rendering. This input is never part of a settings patch.
#[derive(Default)]
pub struct Card {
    input: Input,
    password_visible: bool,
    confirm: bool,
    profile: Profile,
}

/// Raw values for the host's existing endpoint codec. Neither these nor the
/// unvalidated URL belong in a debug log.
#[derive(Default)]
pub struct Input {
    endpoint: String,
    username: String,
    password: String,
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Input(<redacted>)")
    }
}

impl Input {
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub fn username(&self) -> &str {
        &self.username
    }
    pub fn password(&self) -> &str {
        &self.password
    }
}

pub enum Edit {
    Endpoint(String),
    Username(String),
    Password(String),
    TogglePassword,
}

/// Only the displayed, password-free address and path identify a saved target.
/// The host formats the localized report with its own time zone.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Unavailable,
    Unsaved,
    Damaged(String),
    Saved {
        endpoint: String,
        remote_path: String,
        status: String,
        attention: bool,
    },
}

impl Profile {
    /// Only the already displayed endpoint or profile problem belongs in the description.
    pub fn description(&self) -> Option<String> {
        match self {
            Self::Damaged(problem) => Some(format!("保存的自动同步设置无法读取：{problem}")),
            Self::Saved { endpoint, .. } => Some(format!(
                "已记住 {endpoint}。启动后和修改配置后自动同步；两边都改过时不会自动处理，需要手动上传或下载。"
            )),
            Self::Unavailable | Self::Unsaved => None,
        }
    }

    fn saved(&self) -> Option<(&str, &str)> {
        match self {
            Self::Saved { endpoint, remote_path, .. } => Some((endpoint, remote_path)),
            _ => None,
        }
    }
}

impl Card {
    pub fn input(&self) -> &Input {
        &self.input
    }
    pub fn password_toggle_label(&self) -> &'static str {
        if self.password_visible { "隐藏密码" } else { "显示密码" }
    }

    pub fn password_visible(&self) -> bool {
        self.password_visible
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn confirming(&self) -> bool {
        self.confirm
    }
    pub fn download_label(&self) -> &'static str {
        if self.confirm { "确认下载并覆盖" } else { "下载配置" }
    }

    fn target(&self) -> Target<'_> {
        match self.profile.saved() {
            Some((endpoint, remote_path)) => Target::Saved { endpoint, remote_path },
            None => Target::Typed(&self.input),
        }
    }
}

pub enum Target<'a> {
    Typed(&'a Input),
    Saved { endpoint: &'a str, remote_path: &'a str },
}

#[derive(Clone, Copy)]
pub enum Direction {
    Upload,
    Download,
}

/// Resolve the target while the input is borrowed. Only the resulting owned
/// backend value and the single-use ticket travel into the host's task.
pub struct Transfer<T> {
    pub target: T,
    pub ticket: TransferTicket,
}

pub struct TransferTicket {
    owner: Identity,
    pull: Option<PullTicket>,
}

/// Every completion requests one global reread. Its status goes to the named
/// recipient, even on failure, unknown outcome or a missing remote file.
#[must_use = "request a library reread and deliver the result"]
pub enum Reread {
    Page(Option<PullOutcome>),
    Shell(Option<UserSettings>),
}

impl TransferTicket {
    /// Pass the active settings session, if any. A reopened page is a new owner.
    pub fn finish(
        self,
        current: Option<&mut SettingsSession>,
        stored: Option<UserSettings>,
    ) -> Reread {
        let Some(page) = current.filter(|s| self.owner.matches(&s.webdav.owner)) else {
            return Reread::Shell(stored);
        };
        Reread::Page(self.pull.and_then(|ticket| page.finish_pull(ticket, stored)))
    }
}

#[derive(Clone, Debug)]
pub struct ProfileTicket {
    id: Identity,
    writing: bool,
}

#[derive(Debug)]
pub struct FollowTicket(Identity);

pub struct ProfileUpdate {
    pub profile: Profile,
    pub syncing: bool,
}

#[must_use = "stale replies must not publish their status either"]
pub enum ProfileResult {
    Stale,
    Applied { follow: Option<FollowTicket> },
}

fn info(message: &str) -> Notice {
    Notice { message: message.into(), tone: "info" }
}

impl SettingsSession {
    pub fn webdav(&self) -> &Card {
        &self.webdav.card
    }

    pub fn edit_webdav(&mut self, edit: Edit) {
        let card = &mut self.webdav.card;
        match edit {
            Edit::Endpoint(value) => card.input.endpoint = value,
            Edit::Username(value) => card.input.username = value,
            Edit::Password(value) => card.input.password = value,
            Edit::TogglePassword => {
                card.password_visible = !card.password_visible;
                return;
            }
        }
        card.confirm = false;
    }

    /// Validation precedes confirmation and the shared settings write gate.
    /// Refusing a busy write leaves the user's confirmation intact.
    pub fn begin_transfer<T>(
        &mut self,
        direction: Direction,
        resolve: impl FnOnce(Target<'_>) -> Result<T, String>,
    ) -> Result<Transfer<T>, Notice> {
        let target = resolve(self.webdav.card.target())
            .map_err(|message| Notice { message, tone: "error" })?;
        let pull = match direction {
            Direction::Upload => None,
            Direction::Download if !self.webdav.card.confirm => {
                self.webdav.card.confirm = true;
                return Err(info(DOWNLOAD_CONFIRMATION));
            }
            Direction::Download => Some(
                self.begin_pull()
                    .ok_or_else(|| info("设置仍在保存，完成后再从 WebDAV 下载配置。"))?,
            ),
        };
        self.webdav.card.confirm = false;
        let ticket = TransferTicket { owner: self.webdav.owner.clone(), pull };
        Ok(Transfer { target, ticket })
    }

    pub fn begin_profile_read(&mut self) -> Option<ProfileTicket> {
        self.webdav.request(false)
    }

    /// Remember and forget share this gate, separate from saving settings.
    pub fn begin_profile_write(&mut self) -> Result<ProfileTicket, Notice> {
        self.webdav
            .request(true)
            .ok_or_else(|| info("上一次 WebDAV 自动同步设置仍在处理，完成后再试。"))
    }

    /// Return no update on failure. The old summary stays visible and only the
    /// owning request may release a write or publish a status.
    pub fn finish_profile(
        &mut self,
        ticket: ProfileTicket,
        update: Option<ProfileUpdate>,
    ) -> ProfileResult {
        let state = &mut self.webdav;
        if !state.request.as_ref().is_some_and(|r| r.id.matches(&ticket.id)) {
            return ProfileResult::Stale;
        }
        state.request = None;
        let can_follow = ticket.writing || update.is_some();
        if let Some(update) = update {
            if state.card.profile.saved() != update.profile.saved() {
                state.card.confirm = false;
            }
            state.card.profile = update.profile;
            state.syncing = update.syncing;
        }
        let follow = if can_follow && state.syncing && state.following.is_none() {
            let id = Identity::default();
            state.following = Some(id.clone());
            Some(FollowTicket(id))
        } else {
            None
        };
        ProfileResult::Applied { follow }
    }

    /// Called once after FOLLOW_INTERVAL. A write that overlaps the timer
    /// decides for itself whether to schedule the next read when it ends.
    pub fn follow_profile(&mut self, ticket: FollowTicket) -> Option<ProfileTicket> {
        let state = &mut self.webdav;
        if !state.following.as_ref().is_some_and(|id| id.matches(&ticket.0)) {
            return None;
        }
        state.following = None;
        if !state.syncing {
            return None;
        }
        self.begin_profile_read()
    }
}

impl WebDav {
    fn request(&mut self, writing: bool) -> Option<ProfileTicket> {
        if self.request.as_ref().is_some_and(|r| r.writing) {
            return None;
        }
        let ticket = ProfileTicket { id: Identity::default(), writing };
        self.request = Some(ticket.clone());
        Some(ticket)
    }
}
