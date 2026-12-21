//! Android Activity input transport. The page hook dispatches each timestamp to the shared policy.
use std::time::Instant;
use tokio::sync::mpsc::{self, Receiver, Sender, error::TrySendError};

#[derive(Default)]
struct BackRegistry {
    generation: u64,
    active: Option<(u64, Sender<Instant>)>,
}

impl BackRegistry {
    fn register(&mut self, at_home: bool) -> (u64, Receiver<Instant>) {
        // Home confirms an exit with two distinct keys, even between UI frames.
        // Other routes coalesce repeats while handling a single back navigation.
        let (sender, receiver) = mpsc::channel(if at_home { 2 } else { 1 });
        self.generation += 1;
        self.active = Some((self.generation, sender));
        (self.generation, receiver)
    }

    fn unregister(&mut self, generation: u64) {
        if self.active.as_ref().is_some_and(|(active, _)| *active == generation) {
            self.active = None;
        }
    }

    fn dispatch(&self) -> bool {
        self.active.as_ref().is_some_and(|(_, sender)| {
            // Coalesce a burst while the UI is busy; never turn a full queue into exit.
            matches!(sender.try_send(Instant::now()), Ok(()) | Err(TrySendError::Full(_)))
        })
    }
}

#[cfg(target_os = "android")]
static BACK: std::sync::Mutex<BackRegistry> =
    std::sync::Mutex::new(BackRegistry { generation: 0, active: None });

#[cfg(target_os = "android")]
pub(super) fn register(at_home: bool) -> (u64, Receiver<Instant>) {
    BACK.lock().unwrap_or_else(|error| error.into_inner()).register(at_home)
}

#[cfg(target_os = "android")]
pub(super) fn unregister(generation: u64) {
    BACK.lock().unwrap_or_else(|error| error.into_inner()).unregister(generation);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_dioxus_main_MainActivity_dispatchSystemBack(
    _env: jni::JNIEnv,
    _activity: jni::objects::JObject,
) -> jni::sys::jboolean {
    let handled = std::panic::catch_unwind(|| {
        BACK.lock().unwrap_or_else(|error| error.into_inner()).dispatch()
    });
    match handled {
        Ok(value) => u8::from(value),
        Err(_) => {
            tracing::error!("Android 返回输入桥接发生 panic");
            jni::sys::JNI_TRUE
        }
    }
}

#[cfg(target_os = "android")]
pub(super) fn finish_task() {
    use jni::{JavaVM, objects::JObject};
    let result = (|| -> anyhow::Result<()> {
        let context = ndk_context::android_context();
        // Both references are owned by the Android host, not this call.
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(context.context().cast()) };
        if let Err(error) = env.call_method(&activity, "finishReaderTask", "()V", &[]) {
            let _ = env.exception_clear();
            return Err(error.into());
        }
        Ok(())
    })();
    if let Err(error) = result {
        tracing::error!(%error, "无法结束 Android 阅读器任务");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_page_cleanup_cannot_unregister_the_new_page() {
        let mut registry = BackRegistry::default();
        let (old, mut old_receiver) = registry.register(false);
        let (new, mut new_receiver) = registry.register(false);
        registry.unregister(old);
        assert!(registry.dispatch());
        assert!(old_receiver.try_recv().is_err());
        assert!(new_receiver.try_recv().is_ok());
        registry.unregister(new);
        assert!(!registry.dispatch());
    }

    #[test]
    fn a_busy_home_page_retains_the_confirmation_without_queueing_a_third_back() {
        let mut registry = BackRegistry::default();
        let (_, mut receiver) = registry.register(true);
        for _ in 0..3 {
            assert!(registry.dispatch());
        }
        let first = receiver.try_recv().unwrap();
        let second = receiver.try_recv().unwrap();
        assert!(second >= first);
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn busy_ui_coalesces_back_but_closed_page_does_not_accept_it() {
        let mut registry = BackRegistry::default();
        let (_, mut receiver) = registry.register(false);
        for _ in 0..100 {
            assert!(registry.dispatch());
        }
        assert!(receiver.try_recv().is_ok());
        assert!(receiver.try_recv().is_err());
        drop(receiver);
        assert!(!registry.dispatch());
    }
}
