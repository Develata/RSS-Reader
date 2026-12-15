//! Conversion only. The application keeps the endpoint codec and wire types.
use rssr_application::{RemoteEndpoint, RemoteSyncView, RemoteTarget, SavedRemote};
use rssr_presentation::settings::webdav::{Input, ProfileUpdate, Target};

pub(super) fn typed_endpoint(input: &Input) -> Result<RemoteEndpoint, String> {
    let endpoint = rssr_application::endpoint_with_credentials(
        input.endpoint(),
        input.username(),
        input.password(),
    )?;
    Ok(RemoteEndpoint { endpoint, remote_path: rssr_application::REMOTE_CONFIG_FILE.to_owned() })
}

pub(super) fn resolve(target: Target<'_>) -> Result<RemoteTarget, String> {
    match target {
        Target::Typed(input) => typed_endpoint(input).map(RemoteTarget::Endpoint),
        Target::Saved { endpoint, remote_path } => Ok(RemoteTarget::Saved(SavedRemote {
            endpoint: endpoint.to_owned(),
            remote_path: remote_path.to_owned(),
        })),
    }
}

pub(super) fn summary(view: RemoteSyncView) -> ProfileUpdate {
    rssr_presentation::settings::webdav::report::summary(view, crate::datetime::local_timestamp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_presentation::settings::{
        SettingsSession,
        webdav::{Direction, Edit},
    };

    #[test]
    fn a_summary_uses_the_displayed_endpoint_and_path_without_reencoding() {
        let mut page = SettingsSession::new(Default::default(), Default::default());
        let ticket = page.begin_profile_read().unwrap();
        let view = RemoteSyncView {
            available: true,
            profile: Some(rssr_application::RemoteSyncProfileView {
                endpoint: "https://alice@dav.example/".into(),
                remote_path: "legacy.json".into(),
                has_base: false,
                last_report: None,
            }),
            ..Default::default()
        };
        let _ = page.finish_profile(ticket, Some(summary(view)));
        let transfer = page.begin_transfer(Direction::Upload, resolve).unwrap();
        assert_eq!(
            transfer.target,
            RemoteTarget::Saved(SavedRemote {
                endpoint: "https://alice@dav.example/".into(),
                remote_path: "legacy.json".into(),
            })
        );
    }

    /// The user name and password typed apart go into the endpoint encoded, whatever they hold;
    /// a password alone is refused; `Debug` never shows it.
    #[test]
    fn credentials_typed_apart_reach_the_endpoint() {
        let mut state = SettingsSession::new(Default::default(), Default::default());
        state.edit_webdav(Edit::Endpoint("https://dav.example/dav/网盘/rssr".into()));
        assert_eq!(
            typed_endpoint(state.webdav().input()).unwrap().endpoint,
            "https://dav.example/dav/网盘/rssr"
        );

        state.edit_webdav(Edit::Password("p@ss/1?#%41:x".into()));
        assert!(typed_endpoint(state.webdav().input()).is_err(), "a password needs a user name");

        state.edit_webdav(Edit::Username("Develata".into()));
        let typed = typed_endpoint(state.webdav().input()).unwrap();
        assert_eq!(typed.remote_path, "rss-reader.json", "one file per endpoint folder");
        let endpoint = typed.endpoint;
        let url = url::Url::parse(&endpoint).unwrap();
        // Every character but letters and digits encoded, `%` included (the decoding that gives
        // the password back is the WebDAV client's, tested there).
        assert_eq!(url.username(), "Develata");
        assert_eq!(url.password(), Some("p%40ss%2F1%3F%23%2541%3Ax"));
        assert_eq!(url.host_str(), Some("dav.example"));

        let shown = format!("{:?}", state.webdav().input());
        assert!(!shown.contains("p@ss") && !shown.contains("p%40ss"), "{shown}");

        // One format: credentials written into the endpoint are refused, fields or not.
        state.edit_webdav(Edit::Endpoint("https://alice:secret@dav.example/dav/".into()));
        let error = typed_endpoint(state.webdav().input()).unwrap_err();
        assert!(error.contains("下面两栏"), "{error}");
        state.edit_webdav(Edit::Username(String::new()));
        state.edit_webdav(Edit::Password(String::new()));
        assert!(typed_endpoint(state.webdav().input()).is_err());
    }
}
