use std::sync::Arc;

use rssr_api::Backend;
use rssr_infra::{
    local_backend::{LocalBackend, NativeHost, native_local_backend, native_local_backend_in},
    store::{LibraryStore, local::open_local_library},
};
use tokio::sync::OnceCell;

static APP_SERVICES: OnceCell<Arc<AppServices>> = OnceCell::const_new();

/// A failure to open the library, as a domain error first so its kind (busy, storage, …)
/// survives into the backend error the UI shows (B2-D5).
fn open_failure(error: rssr_infra::store::StoreError) -> anyhow::Error {
    anyhow::Error::new(rssr_domain::DomainError::from(error)).context("打开本地资料库失败")
}

/// This process's backend: the use cases over the local library.
pub struct AppServices {
    backend: Arc<LocalBackend<NativeHost>>,
    /// The library under the backend, closed as the desktop app exits.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    store: LibraryStore,
}

/// Closes this process's library, if it was opened, and waits for its connections to close (the
/// last one checkpoints the log into the main file). The desktop app calls it as its event loop
/// ends. Android must tolerate process death at any time, including a system reclaim without
/// a final event. It does not rely on exit handlers to persist acknowledged writes.
#[cfg(not(target_os = "android"))]
pub fn close_local_library() {
    if let Some(services) = APP_SERVICES.get()
        && let Err(error) = services.store.close_blocking()
    {
        tracing::warn!(%error, "关闭资料库失败");
    }
}

impl AppServices {
    pub async fn shared() -> anyhow::Result<Arc<Self>> {
        APP_SERVICES
            .get_or_try_init(|| async {
                #[cfg(target_os = "android")]
                tracing::info!("Android 开始打开本地资料库");
                let opened = open_local_library().await.map_err(open_failure)?;
                tracing::info!(library = %opened.path.display(), "本地资料库已打开");
                if let Some(imported) = &opened.imported {
                    tracing::info!(?imported, "已从 v0.1 数据导入资料库");
                }
                let data_dir = opened.path.parent().map(std::path::Path::to_path_buf);
                Self::over_in(opened.store, data_dir.as_deref())
            })
            .await
            .map(Arc::clone)
    }

    /// The services over an opened library; [`Self::shared`] builds the process-wide one over the
    /// local library.
    pub(crate) fn over(store: LibraryStore) -> Arc<Self> {
        Arc::new(Self { backend: Arc::new(native_local_backend(store.clone())), store })
    }

    /// [`Self::over`], keeping the WebDAV synchronization profile in `data_dir` (none: no
    /// automatic synchronization).
    fn over_in(
        store: LibraryStore,
        data_dir: Option<&std::path::Path>,
    ) -> anyhow::Result<Arc<Self>> {
        let Some(data_dir) = data_dir else {
            return Ok(Self::over(store));
        };
        let backend = native_local_backend_in(
            store.clone(),
            rssr_infra::outbound::OutboundPolicy::Unrestricted,
            data_dir,
        )?;
        Ok(Arc::new(Self { backend: Arc::new(backend), store }))
    }

    pub(crate) fn backend(&self) -> Arc<dyn Backend> {
        self.backend.clone()
    }
}

#[cfg(test)]
mod open_failure_tests {
    use rssr_api::{BackendError, ErrorCode};
    use rssr_infra::store::StoreError;

    #[test]
    fn opening_failures_keep_their_kind() {
        let busy: BackendError = super::open_failure(StoreError::ConnectionTimeout).into();
        assert_eq!(busy.code, ErrorCode::Unavailable);
        let corrupt: BackendError = super::open_failure(StoreError::NotALibrary).into();
        assert_eq!(corrupt.code, ErrorCode::Storage);
    }
}
