use crate::content::graphics_state::GraphicsState;

use super::resolved::{InkName, InkSelector, OverprintPlan, ResolvedColor};

pub(crate) struct InkRouter;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum InkAction {
    Paint(f32),

    Skip,
}

impl InkRouter {
    pub(crate) const fn new() -> Self {
        Self
    }

    pub(crate) fn route(
        &self,
        _gs: &GraphicsState,
        target_ink: &InkName,
        color: &ResolvedColor,
        overprint: &OverprintPlan,
    ) -> InkAction {
        match overprint.selector {
            InkSelector::All => return InkAction::Paint(overprint.all_tint),
            InkSelector::None => return InkAction::Skip,
            InkSelector::Listed => {}
        }

        let participating = &overprint.participating;
        if participating.is_empty() {
            return InkAction::Skip;
        }

        if let Some(ch) = participating
            .iter()
            .find(|c| c.ink == *target_ink && c.ink.as_str() != "None")
        {
            let is_cmyk = matches!(
                color,
                ResolvedColor::Cmyk { .. } | ResolvedColor::IccCmyk { .. }
            );
            if overprint.enabled && overprint.mode == 1 && is_cmyk && ch.value == 0.0 {
                return InkAction::Skip;
            }
            return InkAction::Paint(ch.value);
        }

        if overprint.enabled {
            InkAction::Skip
        } else {
            InkAction::Paint(0.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smallvec::smallvec;

    use super::super::resolved::ParticipatingChannel;

    fn fresh_gs() -> GraphicsState {
        GraphicsState::new()
    }

    fn cmyk_color() -> ResolvedColor {
        ResolvedColor::Cmyk {
            c: 0.5,
            m: 0.25,
            y: 0.0,
            k: 0.1,
            a: 1.0,
        }
    }

    fn cmyk_plan(enabled: bool, mode: u8) -> OverprintPlan {
        OverprintPlan {
            enabled,
            mode,
            participating: smallvec![
                ParticipatingChannel {
                    ink: InkName::new("Cyan"),
                    value: 0.5
                },
                ParticipatingChannel {
                    ink: InkName::new("Magenta"),
                    value: 0.25
                },
                ParticipatingChannel {
                    ink: InkName::new("Yellow"),
                    value: 0.0
                },
                ParticipatingChannel {
                    ink: InkName::new("Black"),
                    value: 0.1
                },
            ],
            selector: InkSelector::Listed,
            all_tint: 0.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        }
    }

    #[test]
    fn cmyk_paints_named_channel() {
        let gs = fresh_gs();
        let plan = cmyk_plan(false, 0);
        let color = cmyk_color();
        let action = InkRouter::new().route(&gs, &InkName::new("Magenta"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.25));
    }

    #[test]
    fn spot_plate_outside_cmyk_knocks_out_by_default() {
        let gs = fresh_gs();
        let plan = cmyk_plan(false, 0);
        let color = cmyk_color();
        let action = InkRouter::new().route(&gs, &InkName::new("PANTONE 185 C"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.0));
    }

    #[test]
    fn spot_plate_outside_cmyk_skips_when_overprint() {
        let gs = fresh_gs();
        let plan = cmyk_plan(true, 0);
        let color = cmyk_color();
        let action = InkRouter::new().route(&gs, &InkName::new("PANTONE 185 C"), &color, &plan);
        assert_eq!(action, InkAction::Skip);
    }

    #[test]
    fn opm_one_skips_zero_components_on_cmyk() {
        let gs = fresh_gs();
        let plan = cmyk_plan(true, 1);
        let color = ResolvedColor::Cmyk {
            c: 0.5,
            m: 0.0,
            y: 0.0,
            k: 0.0,
            a: 1.0,
        };
        let mut plan = plan;
        plan.participating[1].value = 0.0;
        let action = InkRouter::new().route(&gs, &InkName::new("Magenta"), &color, &plan);
        assert_eq!(action, InkAction::Skip);
    }

    #[test]
    fn opm_zero_paints_zero_components_normally() {
        let gs = fresh_gs();
        let mut plan = cmyk_plan(true, 0);
        plan.participating[1].value = 0.0;
        let color = ResolvedColor::Cmyk {
            c: 0.5,
            m: 0.0,
            y: 0.0,
            k: 0.0,
            a: 1.0,
        };
        let action = InkRouter::new().route(&gs, &InkName::new("Magenta"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.0));
    }

    #[test]
    fn rgb_source_skips_all_plates() {
        let gs = fresh_gs();
        let plan = OverprintPlan {
            enabled: true,
            mode: 0,
            participating: smallvec![],
            selector: InkSelector::Listed,
            all_tint: 0.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let color = ResolvedColor::Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let action = InkRouter::new().route(&gs, &InkName::new("Cyan"), &color, &plan);
        assert_eq!(action, InkAction::Skip);
    }

    #[test]
    fn all_inks_paints_every_plate_at_single_tint() {
        let gs = fresh_gs();
        let color = ResolvedColor::Rgba {
            r: 0.6,
            g: 0.6,
            b: 0.6,
            a: 1.0,
        };
        let plan = OverprintPlan {
            enabled: false,
            mode: 0,
            participating: smallvec![],
            selector: InkSelector::All,
            all_tint: 0.6,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let router = InkRouter::new();
        for ink_name in [
            "Cyan",
            "Magenta",
            "Yellow",
            "Black",
            "PANTONE 185 C",
            "Dieline",
        ] {
            let action = router.route(&gs, &InkName::new(ink_name), &color, &plan);
            assert_eq!(
                action,
                InkAction::Paint(0.6),
                "/All must paint plate {ink_name}"
            );
        }
    }

    #[test]
    fn all_inks_paints_even_when_overprint_enabled() {
        let gs = fresh_gs();
        let color = ResolvedColor::Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        let plan = OverprintPlan {
            enabled: true,
            mode: 1,
            participating: smallvec![],
            selector: InkSelector::All,
            all_tint: 1.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let router = InkRouter::new();
        for ink_name in ["Cyan", "Magenta", "Yellow", "Black", "PANTONE Reflex Blue"] {
            let action = router.route(&gs, &InkName::new(ink_name), &color, &plan);
            assert_eq!(
                action,
                InkAction::Paint(1.0),
                "/All ignores overprint; plate {ink_name}"
            );
        }
    }

    #[test]
    fn none_inks_skips_every_plate() {
        let gs = fresh_gs();
        let color = ResolvedColor::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let plan = OverprintPlan {
            enabled: false,
            mode: 0,
            participating: smallvec![],
            selector: InkSelector::None,
            all_tint: 0.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let router = InkRouter::new();
        for ink_name in [
            "Cyan",
            "Magenta",
            "Yellow",
            "Black",
            "PANTONE 185 C",
            "Dieline",
        ] {
            let action = router.route(&gs, &InkName::new(ink_name), &color, &plan);
            assert_eq!(action, InkAction::Skip, "/None must skip plate {ink_name}");
        }
    }

    #[test]
    fn devicen_channel_named_none_is_dropped() {
        let gs = fresh_gs();
        let plan = OverprintPlan {
            enabled: false,
            mode: 0,
            participating: smallvec![
                ParticipatingChannel {
                    ink: InkName::new("None"),
                    value: 0.5,
                },
                ParticipatingChannel {
                    ink: InkName::new("PANTONE 185 C"),
                    value: 0.75,
                },
            ],
            selector: InkSelector::Listed,
            all_tint: 0.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let color = ResolvedColor::PerChannel {
            channels: Box::new(smallvec![
                (InkName::new("None"), 0.5),
                (InkName::new("PANTONE 185 C"), 0.75),
            ]),
            a: 1.0,
        };
        let router = InkRouter::new();
        let action = router.route(&gs, &InkName::new("None"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.0));
        let action = router.route(&gs, &InkName::new("PANTONE 185 C"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.75));
    }

    #[test]
    fn per_channel_devicen_routes_by_ink_name() {
        let gs = fresh_gs();
        let plan = OverprintPlan {
            enabled: false,
            mode: 0,
            participating: smallvec![
                ParticipatingChannel {
                    ink: InkName::new("PANTONE 185 C"),
                    value: 0.75
                },
                ParticipatingChannel {
                    ink: InkName::new("Dieline"),
                    value: 0.1
                },
            ],
            selector: InkSelector::Listed,
            all_tint: 0.0,
            spot_source: None,
            alt_cmyk_fallback: None,
        };
        let color = ResolvedColor::PerChannel {
            channels: Box::new(smallvec![
                (InkName::new("PANTONE 185 C"), 0.75),
                (InkName::new("Dieline"), 0.1),
            ]),
            a: 1.0,
        };
        let action = InkRouter::new().route(&gs, &InkName::new("Dieline"), &color, &plan);
        assert_eq!(action, InkAction::Paint(0.1));
    }
}
