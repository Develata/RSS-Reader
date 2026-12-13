/// 历史版本的内置主题 CSS。用户设置里只持久化 CSS 文本本身，
/// 主题被改版后旧文本必须仍能识别回对应预设，否则会退化显示为「自定义主题」，
/// 且当前主题的识别与已选状态不再匹配。新改版一次就在这里追加一条冻结副本。
const LEGACY_PRESET_CSS: &[(ThemeChoice, &str)] = &[
    (
        ThemeChoice::AmethystGlass,
        include_str!("../../../../assets/themes/legacy/amethyst-glass-v4.css"),
    ),
    (
        ThemeChoice::AmethystGlass,
        include_str!("../../../../assets/themes/legacy/amethyst-glass-v3.css"),
    ),
    (
        ThemeChoice::AmethystGlass,
        include_str!("../../../../assets/themes/legacy/amethyst-glass-v2.css"),
    ),
    (
        ThemeChoice::AmethystGlass,
        include_str!("../../../../assets/themes/legacy/amethyst-glass-v1.css"),
    ),
    (
        ThemeChoice::AmethystGlass,
        include_str!("../../../../assets/themes/legacy/forest-desk-v1.css"),
    ),
];

/// 已下线的内置主题（Atlas Sidebar、Newsprint、Midnight Ledger 的各版本）。
/// 存下的 CSS 仍原样生效，只识别为 `Preset::Retired`，让设置页提示换回现有主题；
/// Midnight Ledger 的配色已并入默认主题的深色外观。
const RETIRED_PRESET_CSS: &[&str] = &[
    include_str!("../../../../assets/themes/legacy/atlas-sidebar-v4.css"),
    include_str!("../../../../assets/themes/legacy/atlas-sidebar-v3.css"),
    include_str!("../../../../assets/themes/legacy/atlas-sidebar-v2.css"),
    include_str!("../../../../assets/themes/legacy/atlas-sidebar-v1.css"),
    include_str!("../../../../assets/themes/legacy/newsprint-v2.css"),
    include_str!("../../../../assets/themes/legacy/newsprint-v1.css"),
    include_str!("../../../../assets/themes/legacy/midnight-ledger-v4.css"),
    include_str!("../../../../assets/themes/legacy/midnight-ledger-v3.css"),
    include_str!("../../../../assets/themes/legacy/midnight-ledger-v2.css"),
    include_str!("../../../../assets/themes/legacy/midnight-ledger-v1.css"),
];

/// 主题身份比较：忽略回车符。主题文本会经由不同平台的检出（CRLF/LF）
/// 嵌入二进制或持久化到配置，行尾差异不构成不同主题。零分配，UTF-8
/// 字节级等价即字符串等价。
fn css_text_eq(left: &str, right: &str) -> bool {
    left.bytes().filter(|&byte| byte != b'\r').eq(right.bytes().filter(|&byte| byte != b'\r'))
}

/// Only the two current cards can replace the draft. Historical identities
/// intentionally do not provide CSS for a new selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeChoice {
    Default,
    AmethystGlass,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preset {
    Available(ThemeChoice),
    Custom,
    Retired,
}

impl Preset {
    pub fn detect(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Self::Available(ThemeChoice::Default);
        }
        if css_text_eq(trimmed, ThemeChoice::AmethystGlass.css().trim()) {
            return Self::Available(ThemeChoice::AmethystGlass);
        }
        for &(choice, css) in LEGACY_PRESET_CSS {
            if css_text_eq(trimmed, css.trim()) {
                return Self::Available(choice);
            }
        }
        if RETIRED_PRESET_CSS.iter().any(|css| css_text_eq(trimmed, css.trim())) {
            return Self::Retired;
        }
        Self::Custom
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Available(choice) => choice.key(),
            Self::Custom => "custom",
            Self::Retired => "retired",
        }
    }

    pub fn hint(self) -> Option<&'static str> {
        match self {
            Self::Available(_) => None,
            Self::Custom => Some("当前草稿使用自定义 CSS，可在高级设置中编辑。"),
            Self::Retired => {
                Some("当前使用已下线的内置主题，外观设置可能不起作用。选择下方主题并保存即可更换。")
            }
        }
    }
}

pub struct ThemeCard {
    pub name: &'static str,
    pub description: &'static str,
    pub swatches: [&'static str; 3],
    pub active: bool,
    pub button: &'static str,
    pub accessible_name: &'static str,
}

impl ThemeChoice {
    pub const ALL: [Self; 2] = [Self::Default, Self::AmethystGlass];

    pub fn key(self) -> &'static str {
        match self {
            Self::Default => "none",
            Self::AmethystGlass => "amethyst-glass",
        }
    }

    pub fn css(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::AmethystGlass => include_str!("../../../../assets/themes/amethyst-glass.css"),
        }
    }

    pub fn card(self, selected: Preset) -> ThemeCard {
        let active = selected == Preset::Available(self);
        match self {
            Self::Default => ThemeCard {
                name: "默认主题",
                description: "暖纸浅色与墨青深色，随上方外观切换。",
                swatches: ["#f4efe6", "#b04a2f", "#0f1518"],
                active,
                button: if active { "当前已选" } else { "恢复默认" },
                accessible_name: if active {
                    "当前已选：默认主题"
                } else {
                    "恢复默认主题"
                },
            },
            Self::AmethystGlass => ThemeCard {
                name: "Amethyst Glass",
                description: "淡紫浅色与深紫暗色，搭配半透明面板。",
                swatches: ["#e0c3fc", "#8b5cf6", "#241b45"],
                active,
                button: if active { "当前已选" } else { "预览主题" },
                accessible_name: if active {
                    "当前已选：Amethyst Glass"
                } else {
                    "预览主题：Amethyst Glass"
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detect_preset_key(raw: &str) -> &'static str {
        Preset::detect(raw).key()
    }

    #[test]
    fn detect_preset_key_keeps_unknown_css_as_custom() {
        let custom = ":root { --panel: #123456; }\n[data-page=\"reader\"] { gap: 99px; }";
        assert_eq!(detect_preset_key(custom), "custom");
    }

    #[test]
    fn detect_preset_key_matches_builtin_presets_exactly() {
        assert_eq!(detect_preset_key(""), "none");
        assert_eq!(detect_preset_key(ThemeChoice::AmethystGlass.css()), "amethyst-glass");
    }

    #[test]
    fn detect_preset_key_maps_legacy_css_to_current_keys() {
        for (expected_key, legacy_css) in LEGACY_PRESET_CSS {
            assert_eq!(detect_preset_key(legacy_css), expected_key.key());
        }
    }

    #[test]
    fn detect_preset_key_recognizes_retired_presets() {
        for retired_css in RETIRED_PRESET_CSS {
            assert_eq!(detect_preset_key(retired_css), "retired");
            assert_eq!(detect_preset_key(&retired_css.replace('\n', "\r\n")), "retired");
        }
    }

    #[test]
    fn detect_preset_key_ignores_line_ending_differences() {
        let current_crlf = ThemeChoice::AmethystGlass.css().replace('\n', "\r\n");
        assert_eq!(detect_preset_key(&current_crlf), "amethyst-glass");

        for (expected_key, legacy_css) in LEGACY_PRESET_CSS {
            let legacy_crlf = legacy_css.replace('\n', "\r\n");
            assert_eq!(detect_preset_key(&legacy_crlf), expected_key.key());
        }
    }

    #[test]
    fn legacy_css_differs_from_current_presets() {
        for (key, legacy_css) in LEGACY_PRESET_CSS {
            assert!(
                !css_text_eq(legacy_css.trim(), key.css().trim()),
                "legacy copy of {key:?} is identical to current css; freeze is redundant"
            );
        }
    }
}
