#[derive(Debug, Clone)]
pub enum ShellCommand {
    LoadAuthenticatedShell,
    /// Reads the settings again, nothing more: the shell's read-only refresh (C4b item 2).
    LoadSettings,
    ResolveStartupRoute,
    ManualRefresh,
    /// Waits for the synchronization after this process's first periodic refresh.
    AwaitStartupSync,
}
