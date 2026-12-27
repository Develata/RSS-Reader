//! Host-measured placement, independent of CSS, window width or renderer.
//! A drawer is transient. Opening it never changes the preferred side rail.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DirectoryPlacement {
    #[default]
    Off,
    Rail,
    Drawer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirectoryPanel {
    rail_collapsed: bool,
    drawer_open: bool,
}

impl DirectoryPanel {
    pub fn rail_collapsed(self) -> bool {
        self.rail_collapsed
    }

    pub fn is_open(self, placement: DirectoryPlacement) -> bool {
        match placement {
            DirectoryPlacement::Off => false,
            DirectoryPlacement::Rail => !self.rail_collapsed,
            DirectoryPlacement::Drawer => self.drawer_open,
        }
    }

    pub fn set_open(&mut self, placement: DirectoryPlacement, open: bool) {
        match placement {
            DirectoryPlacement::Off => {}
            DirectoryPlacement::Rail => self.rail_collapsed = !open,
            DirectoryPlacement::Drawer => self.drawer_open = open,
        }
    }

    /// Whether changing layout retired a modal and requires host focus recovery.
    pub fn adapt(&mut self, placement: DirectoryPlacement) -> bool {
        placement != DirectoryPlacement::Drawer && self.dismiss_drawer()
    }

    pub fn dismiss_drawer(&mut self) -> bool {
        std::mem::take(&mut self.drawer_open)
    }
}

#[cfg(test)]
mod tests {
    use super::{DirectoryPanel, DirectoryPlacement::*};

    #[test]
    fn transient_drawer_does_not_override_a_collapsed_rail() {
        for collapsed in [true, false] {
            let mut panel = DirectoryPanel::default();
            panel.set_open(Rail, !collapsed);
            assert!(!panel.adapt(Drawer));
            assert!(!panel.is_open(Drawer));
            panel.set_open(Drawer, true);
            assert!(!panel.adapt(Drawer));
            assert!(panel.is_open(Drawer));
            assert!(panel.adapt(Rail));
            assert_eq!(panel.is_open(Rail), !collapsed);
            assert!(!panel.dismiss_drawer());
            assert!(!panel.is_open(Drawer));
            panel.set_open(Drawer, true);
            assert!(panel.adapt(Off));
            panel.set_open(Off, true);
            assert!(!panel.is_open(Off));
            assert!(!panel.adapt(Drawer));
            assert!(!panel.is_open(Drawer));
        }
    }
}
