use crate::router::AppRoute;
use dioxus_router::Navigator;

#[cfg(target_os = "android")]
use dioxus::mobile::{
    tao::event::{Event as TaoEvent, WindowEvent as TaoWindowEvent},
    use_window, use_wry_event_handler,
};
use dioxus::prelude::*;

#[cfg(any(target_os = "android", test))]
use rssr_presentation::navigation::back::{Action, BackPolicy, Event as PolicyEvent};
use rssr_presentation::navigation::{Destination, back::Navigation};

#[cfg(any(target_os = "android", all(test, not(target_arch = "wasm32"))))]
mod android_bridge;
#[cfg(any(target_os = "android", all(test, not(target_arch = "wasm32"))))]
mod back_capture;
#[cfg(target_os = "android")]
static BACK_CAPTURE: back_capture::BackCaptureGate = back_capture::BackCaptureGate::new();

fn navigation(navigator: Navigator, page: Destination) -> Navigation {
    Navigation::resolve(page, navigator.can_go_back(), |target| {
        history().current_route() == AppRoute::from(target).to_string()
    })
}

/// The toolbar back button uses history or the current page's fallback.
///
/// Synchronous on every platform. The click is a DOM event, and `reading_position.js` records the
/// reading position in its capture phase before the route changes, so there is nothing to wait
/// for. On Android the button used to wait for a further capture round trip like the system key;
/// after returning to a reader through Home it then stayed unresponsive for seconds (the cause of
/// that stall was not pinned down).
pub(crate) fn navigate_back(navigator: Navigator, page: Destination) -> bool {
    match navigation(navigator, page) {
        Navigation::History => navigator.go_back(),
        Navigation::Replace(target) => {
            navigator.replace(AppRoute::from(target));
        }
        Navigation::Stay => return false,
    }
    true
}

/// The Android system back key. No DOM event records the reading position, so it is captured first
/// (at most 500 ms); presses while waiting merge, and the request is dropped if the route changed
/// meanwhile.
#[cfg(target_os = "android")]
fn navigate_back_after_capture(navigator: Navigator, page: Destination) {
    // The policy has already established a target. Re-resolve it after capture,
    // just as toolbar navigation does, provided the route is still current.
    let Some(guard) = BACK_CAPTURE.try_acquire() else {
        return;
    };
    let route = history().current_route();
    spawn(back_capture::finish_capture(
        guard,
        crate::ui::reading_position::capture_current_position(),
        move || history().current_route() == route,
        move || {
            navigate_back(navigator, page);
        },
    ));
}

#[cfg(any(target_os = "android", test))]
#[derive(Clone, Copy)]
struct BackAdapter {
    policy: Signal<BackPolicy>,
    // Render projection only: decisions never read this signal.
    exit_hint: Signal<bool>,
}

#[cfg(any(target_os = "android", test))]
impl BackAdapter {
    fn handle(mut self, event: PolicyEvent) -> Action {
        let (action, visible) = self.policy.with_mut(|policy| {
            let action = policy.handle(event);
            (action, policy.hint_visible())
        });
        if *self.exit_hint.peek() != visible {
            self.exit_hint.set(visible);
        }
        action
    }
}

/// Page overlays get first refusal. Only the Android host registers for
/// system back and owns the timer and task dismissal.
pub(crate) fn use_mobile_back_navigation(dismiss: impl Fn() -> bool + 'static) -> Signal<bool> {
    let exit_hint = use_signal(|| false);

    #[cfg(target_os = "android")]
    {
        let adapter = BackAdapter { policy: use_signal(BackPolicy::default), exit_hint };
        let navigator = use_navigator();
        let window = use_window();

        let restore_window_interactivity = move || {
            let window = window.clone();
            spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(16)).await;
                window.set_visible(true);
                let _ = window.set_focus();
            });
        };

        // tao 在 Android 上不送按键与关窗事件（输入队列未接通），系统返回键由 MainActivity
        // 经 JNI 转来，见下方 `android`；这里只在回到前台时恢复窗口。
        use_wry_event_handler(move |event, _| match event {
            TaoEvent::Resumed => {
                // 退到后台再回来，之前那次“再按一次”不再算数。
                adapter.handle(PolicyEvent::Resumed);
                restore_window_interactivity();
            }
            TaoEvent::WindowEvent { event: TaoWindowEvent::Focused(true), .. } => {
                restore_window_interactivity();
            }
            _ => {}
        });

        let page = Destination::from(use_route::<AppRoute>());
        let at_home = page == Destination::Entries;
        let on_back = use_callback(move |pressed_at| {
            let event =
                PolicyEvent::press(page, pressed_at, dismiss(), || navigation(navigator, page));
            match adapter.handle(event) {
                Action::None => {}
                Action::Navigate => {
                    navigate_back_after_capture(navigator, page);
                }
                Action::FinishTask => android_bridge::finish_task(),
                Action::ArmHintTimeout(round) => {
                    spawn(async move {
                        tokio::time::sleep_until(round.expires_at.into()).await;
                        adapter.handle(PolicyEvent::HintExpired(round));
                    });
                }
            }
        });
        let registration = use_hook(move || {
            let (registration, mut receiver) = android_bridge::register(at_home);
            spawn(async move {
                while let Some(pressed_at) = receiver.recv().await {
                    on_back.call(pressed_at);
                }
            });
            registration
        });
        use_drop(move || android_bridge::unregister(registration));
    }

    #[cfg(not(target_os = "android"))]
    let _ = dismiss;

    exit_hint
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harness() -> Element {
        let policy = use_signal(BackPolicy::default);
        let exit_hint = use_signal(|| false);
        use_context_provider(|| BackAdapter { policy, exit_hint });
        rsx! {}
    }

    #[test]
    fn adapter_publishes_prompt_state_after_each_event() {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::APP, || {
            let adapter: BackAdapter = consume_context();
            let home_back = PolicyEvent::Home;
            let at = std::time::Instant::now();
            let Action::ArmHintTimeout(old) = adapter.handle(home_back(at)) else {
                panic!("expected first prompt");
            };
            assert!(*adapter.exit_hint.peek());
            adapter.handle(PolicyEvent::Resumed);
            assert!(!*adapter.exit_hint.peek());
            let Action::ArmHintTimeout(current) = adapter.handle(home_back(at)) else {
                panic!("expected new prompt after resume");
            };
            adapter.handle(PolicyEvent::HintExpired(old));
            assert!(*adapter.exit_hint.peek());
            adapter.handle(PolicyEvent::HintExpired(current));
            assert!(!*adapter.exit_hint.peek());
            adapter.handle(home_back(current.expires_at));
            assert_eq!(adapter.handle(home_back(current.expires_at)), Action::FinishTask);
            assert!(!*adapter.exit_hint.peek());
        });
    }
}
