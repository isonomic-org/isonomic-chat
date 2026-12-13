// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a component goes. Each binding declares a [`Placement`]; the app
//! says which [`Zones`] its layout has; [`resolve`] picks the zone. Nothing
//! the model writes names a zone, and the host holds no zone names: the
//! binding decides.

/// A place in a layout that can hold a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Zone {
    /// In the turn, at the position of the call or block.
    Inline,
    /// Under the reply of the turn.
    Shelf,
    /// Above the composer, always in sight.
    Dock,
    /// A thin stack above the dock: how the run stands.
    Status,
    /// Beside the conversation. Only the person opens it.
    Panel,
    /// Over the conversation, dismissible: the panel on a narrow layout.
    Sheet,
    /// Over the window, blocking it. Only policy may cause one.
    Modal,
}

impl Zone {
    /// Every zone, in order.
    pub const ALL: [Zone; 7] = [
        Zone::Inline,
        Zone::Shelf,
        Zone::Dock,
        Zone::Status,
        Zone::Panel,
        Zone::Sheet,
        Zone::Modal,
    ];

    const fn bit(self) -> u8 {
        1 << self as u8
    }

    /// Where a component goes when the layout lacks this zone: the panel
    /// becomes a sheet, a sheet or the shelf goes inline. The dock, the
    /// inline zone and a modal have nowhere else to go.
    pub fn fallback(self) -> Option<Zone> {
        match self {
            Zone::Panel => Some(Zone::Sheet),
            Zone::Sheet | Zone::Shelf | Zone::Status => Some(Zone::Inline),
            Zone::Inline | Zone::Dock | Zone::Modal => None,
        }
    }
}

/// The zones a layout has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Zones(u8);

impl Zones {
    /// No zones.
    pub const NONE: Zones = Zones(0);

    /// What a conversation draws by itself: inline, the shelf, the dock and
    /// the status stack.
    pub const CONVERSATION: Zones = Zones::NONE
        .with(Zone::Inline)
        .with(Zone::Shelf)
        .with(Zone::Dock)
        .with(Zone::Status);

    /// An assistant beside an app's own work: inline, the dock and a sheet.
    pub const ASSISTANT: Zones = Zones::NONE
        .with(Zone::Inline)
        .with(Zone::Dock)
        .with(Zone::Sheet);

    /// These zones and `zone`.
    pub const fn with(self, zone: Zone) -> Zones {
        Zones(self.0 | zone.bit())
    }

    /// These zones without `zone`.
    pub const fn without(self, zone: Zone) -> Zones {
        Zones(self.0 & !zone.bit())
    }

    /// Whether the layout has `zone`.
    pub const fn has(self, zone: Zone) -> bool {
        self.0 & zone.bit() != 0
    }
}

impl Default for Zones {
    fn default() -> Self {
        Zones::CONVERSATION
    }
}

/// Where a binding's component may go: its first choice, and the zones it
/// accepts in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// Where it goes when the layout has it.
    pub default: Zone,
    /// Where else it may go. The inline zone is always accepted, except
    /// for a modal, which goes nowhere else.
    pub allowed: &'static [Zone],
    /// Whether it holds the run until the person acts: an open ask or a
    /// gate. Whatever blocks the run stays in sight, so outside the dock it
    /// gets a one-line pointer in the dock.
    pub blocks: bool,
}

impl Placement {
    /// A component in the turn.
    pub const INLINE: Placement = Placement {
        default: Zone::Inline,
        allowed: &[],
        blocks: false,
    };

    /// A component under the reply: a show.
    pub const SHELF: Placement = Placement {
        default: Zone::Shelf,
        allowed: &[Zone::Inline],
        blocks: false,
    };

    /// An open ask, above the composer.
    pub const DOCK: Placement = Placement {
        default: Zone::Dock,
        allowed: &[Zone::Inline],
        blocks: true,
    };

    /// A gate at its call, with a pointer in the dock.
    pub const GATE: Placement = Placement {
        default: Zone::Inline,
        allowed: &[Zone::Dock],
        blocks: true,
    };

    /// Detail the person opened: beside the conversation, else over it.
    pub const PANEL: Placement = Placement {
        default: Zone::Panel,
        allowed: &[Zone::Sheet, Zone::Inline],
        blocks: false,
    };

    fn accepts(&self, zone: Zone) -> bool {
        zone == self.default
            || self.allowed.contains(&zone)
            || (zone == Zone::Inline && self.default != Zone::Modal)
    }
}

/// Where a component goes, as [`resolve`] decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The zone.
    pub zone: Zone,
    /// Whether the dock shows a one-line pointer to it: it blocks the run
    /// and sits outside the dock.
    pub pointer: bool,
}

/// Where a component with `placement` goes in a layout with `zones`: its
/// default if the layout has it, else down the fixed order (panel, sheet,
/// inline; shelf, inline) to the first zone it accepts and the layout has.
/// `None` when nothing fits: a modal in a layout with none, or a layout
/// with no inline zone. A modal is never reached from another zone.
pub fn resolve(placement: &Placement, zones: Zones) -> Option<Resolved> {
    let mut zone = Some(placement.default);
    while let Some(at) = zone {
        if zones.has(at) && placement.accepts(at) {
            return Some(Resolved {
                zone: at,
                pointer: placement.blocks && at != Zone::Dock,
            });
        }
        zone = at.fallback();
    }
    // Off the fixed order: any other zone it accepts, in order.
    placement
        .allowed
        .iter()
        .copied()
        .find(|at| *at != Zone::Modal && zones.has(*at))
        .map(|at| Resolved {
            zone: at,
            pointer: placement.blocks && at != Zone::Dock,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_becomes_a_sheet_then_inline() {
        let wide = Zones::CONVERSATION.with(Zone::Panel).with(Zone::Sheet);
        let narrow = Zones::CONVERSATION.with(Zone::Sheet);
        let at = |zones| resolve(&Placement::PANEL, zones).map(|r| r.zone);
        assert_eq!(at(wide), Some(Zone::Panel));
        assert_eq!(at(narrow), Some(Zone::Sheet));
        assert_eq!(at(Zones::CONVERSATION), Some(Zone::Inline));
    }

    #[test]
    fn the_shelf_goes_inline_and_the_dock_stays() {
        let no_shelf = Zones::ASSISTANT;
        assert_eq!(
            resolve(&Placement::SHELF, no_shelf).map(|r| r.zone),
            Some(Zone::Inline)
        );
        assert_eq!(
            resolve(&Placement::DOCK, no_shelf),
            Some(Resolved {
                zone: Zone::Dock,
                pointer: false
            })
        );
    }

    #[test]
    fn what_blocks_the_run_outside_the_dock_gets_a_pointer() {
        let gate = resolve(&Placement::GATE, Zones::CONVERSATION).unwrap();
        assert_eq!(gate.zone, Zone::Inline);
        assert!(gate.pointer);
        // A dock ask in a layout with no dock falls back inline. It still
        // blocks the run outside the dock, so `pointer` is set; the layout
        // has no dock to draw the pointer in, and that is the view's call.
        let ask = resolve(&Placement::DOCK, Zones::NONE.with(Zone::Inline)).unwrap();
        assert_eq!(ask.zone, Zone::Inline);
        assert!(ask.pointer);
    }

    #[test]
    fn nothing_falls_into_a_modal() {
        let modal = Placement {
            default: Zone::Modal,
            allowed: &[],
            blocks: true,
        };
        assert_eq!(resolve(&modal, Zones::CONVERSATION), None);
        let all = Zone::ALL.iter().fold(Zones::NONE, |z, at| z.with(*at));
        assert_eq!(resolve(&modal, all).map(|r| r.zone), Some(Zone::Modal));
        // A binding that lists a modal among its others never lands there.
        let sneaky = Placement {
            default: Zone::Panel,
            allowed: &[Zone::Modal],
            blocks: false,
        };
        assert_eq!(resolve(&sneaky, Zones::NONE.with(Zone::Modal)), None);
    }

    #[test]
    fn zones_add_and_remove() {
        let zones = Zones::CONVERSATION.with(Zone::Panel);
        assert!(zones.has(Zone::Panel));
        assert!(!zones.without(Zone::Panel).has(Zone::Panel));
        assert!(!Zones::CONVERSATION.has(Zone::Sheet));
        assert_eq!(Zones::default(), Zones::CONVERSATION);
    }
}
