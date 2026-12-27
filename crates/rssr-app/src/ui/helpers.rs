use std::{cell::Cell, rc::Rc};

use dioxus::prelude::*;

// Keep cancellation in the owning Dioxus scope, including a scope dropped while
// its receive task is waiting. The task itself keeps its existing scope lifetime.
pub(crate) fn use_listener_cleanup() -> Rc<Cell<Option<document::Eval>>> {
    let bridge = use_hook(|| Rc::new(Cell::new(None::<document::Eval>)));
    let cleanup = Rc::clone(&bridge);
    use_drop(move || {
        if let Some(eval) = cleanup.get() {
            let _ = eval.send(());
        }
    });
    bridge
}

pub(crate) fn use_reactive_task<T>(dependency: T, mut task: impl FnMut(T) + Copy + 'static)
where
    T: Clone + PartialEq + 'static,
{
    use_resource(use_reactive!(|(dependency)| async move {
        task(dependency.clone());
    }));
}

pub(crate) fn use_reactive_side_effect<T>(dependency: T, mut effect: impl FnMut(T) + Copy + 'static)
where
    T: Clone + PartialEq + 'static,
{
    use_effect(use_reactive!(|(dependency)| {
        effect(dependency.clone());
    }));
}
