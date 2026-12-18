use std::str::FromStr;

use knuffel::errors::DecodeError;

use crate::appearance::Color;
use crate::misc::ScreenshotPath;
use crate::utils::{FloatOrInt, MergeWith};

/// Background for screenshot captures.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ScreenshotBackground {
    #[default]
    Transparent,
    Desktop,
    Color(Color),
}

impl FromStr for ScreenshotBackground {
    type Err = miette::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "transparent" => Ok(Self::Transparent),
            "desktop" | "wallpaper" => Ok(Self::Desktop),
            _ => {
                let color = Color::from_str(s)?;
                Ok(Self::Color(color))
            }
        }
    }
}

impl<S: knuffel::traits::ErrorSpan> knuffel::DecodeScalar<S> for ScreenshotBackground {
    fn type_check(
        type_name: &Option<knuffel::span::Spanned<knuffel::ast::TypeName, S>>,
        ctx: &mut knuffel::decode::Context<S>,
    ) {
        if let Some(type_name) = &type_name {
            ctx.emit_error(DecodeError::unexpected(
                type_name,
                "type name",
                "no type name expected for this node",
            ));
        }
    }

    fn raw_decode(
        val: &knuffel::span::Spanned<knuffel::ast::Literal, S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        let s = String::raw_decode(val, ctx)?;
        s.parse::<Self>()
            .map_err(|e| DecodeError::conversion(val, e))
    }
}

/// Padding around screenshot captures.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScreenshotPadding {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

const MAX_PADDING: i32 = 65535;

impl ScreenshotPadding {
    const ZERO: Self = Self {
        top: 0.,
        right: 0.,
        bottom: 0.,
        left: 0.,
    };

    pub const fn uniform(all: f64) -> Self {
        let v = if all < 0. { 0. } else { all };
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    const fn symmetric(vertical: f64, horizontal: f64) -> Self {
        let v = if vertical < 0. { 0. } else { vertical };
        let h = if horizontal < 0. { 0. } else { horizontal };
        Self {
            top: v,
            right: h,
            bottom: v,
            left: h,
        }
    }

    pub const fn new(top: f64, right: f64, bottom: f64, left: f64) -> Self {
        Self {
            top: if top < 0. { 0. } else { top },
            right: if right < 0. { 0. } else { right },
            bottom: if bottom < 0. { 0. } else { bottom },
            left: if left < 0. { 0. } else { left },
        }
    }
}

impl FromStr for ScreenshotPadding {
    type Err = miette::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parse = |s: &str| {
            let value: f64 = s
                .parse()
                .map_err(|e| miette::miette!("invalid padding value '{s}': {e}"))?;
            if !(-f64::from(MAX_PADDING)..=f64::from(MAX_PADDING)).contains(&value) {
                return Err(miette::miette!("padding value '{s}' is out of range"));
            }
            Ok(value.max(0.))
        };

        if s.contains('=') {
            let mut padding = Self::ZERO;
            for token in s.split_whitespace() {
                let Some((k, v)) = token.split_once('=') else {
                    return Err(miette::miette!(
                        "invalid padding token '{token}', expected key=value"
                    ));
                };
                let val = parse(v)?;
                match k {
                    "top" => padding.top = val,
                    "right" => padding.right = val,
                    "bottom" => padding.bottom = val,
                    "left" => padding.left = val,
                    _ => return Err(miette::miette!("unknown padding property '{k}'")),
                }
            }
            return Ok(padding);
        }

        let parts: Vec<&str> = s
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|p| !p.is_empty())
            .collect();

        match parts.as_slice() {
            [all] => Ok(Self::uniform(parse(all)?)),
            [v, h] => Ok(Self::symmetric(parse(v)?, parse(h)?)),
            [top, right, bottom, left] => Ok(Self::new(
                parse(top)?,
                parse(right)?,
                parse(bottom)?,
                parse(left)?,
            )),
            _ => Err(miette::miette!(
                "expected 1, 2, or 4 padding values, got {}",
                parts.len()
            )),
        }
    }
}

impl<S> knuffel::Decode<S> for ScreenshotPadding
where
    S: knuffel::traits::ErrorSpan,
{
    fn decode_node(
        node: &knuffel::ast::SpannedNode<S>,
        ctx: &mut knuffel::decode::Context<S>,
    ) -> Result<Self, DecodeError<S>> {
        if let Some(type_name) = &node.type_name {
            ctx.emit_error(DecodeError::unexpected(
                type_name,
                "type name",
                "no type name expected for this node",
            ));
        }

        for child in node.children.as_ref().map(|lst| &lst[..]).unwrap_or(&[]) {
            ctx.emit_error(DecodeError::unexpected(
                child,
                "node",
                format!("unexpected node `{}`", child.node_name.escape_default()),
            ));
        }

        let mut decode = |value| {
            use knuffel::traits::DecodeScalar;
            FloatOrInt::<{ -MAX_PADDING }, MAX_PADDING>::decode(value, ctx).map(|v| v.0.max(0.))
        };
        let mut padding = match node.arguments.as_slice() {
            [] if !node.properties.is_empty() => Self::ZERO,
            [all] => Self::uniform(decode(all)?),
            [v, h] => Self::symmetric(decode(v)?, decode(h)?),
            [top, right, bottom, left] => {
                Self::new(decode(top)?, decode(right)?, decode(bottom)?, decode(left)?)
            }
            _ => {
                return Err(DecodeError::missing(
                    node,
                    "padding requires either 1, 2, or 4 arguments, or properties",
                ))
            }
        };

        for (name, val) in &node.properties {
            match &***name {
                "top" => padding.top = decode(val)?,
                "right" => padding.right = decode(val)?,
                "bottom" => padding.bottom = decode(val)?,
                "left" => padding.left = decode(val)?,
                name_str => {
                    return Err(DecodeError::unexpected(
                        name,
                        "property",
                        format!("unexpected property `{}`", name_str.escape_default()),
                    ))
                }
            }
        }

        Ok(padding)
    }
}

impl MergeWith<Self> for ScreenshotPadding {
    fn merge_with(&mut self, part: &Self) {
        *self = *part;
    }
}

/// Screenshot configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Screenshot {
    pub path: ScreenshotPath,
    pub window_background: ScreenshotBackground,
    pub include_shadows: bool,
    pub padding: ScreenshotPadding,
    pub padding_background: ScreenshotBackground,
}

impl Default for Screenshot {
    fn default() -> Self {
        Self {
            path: ScreenshotPath::default(),
            window_background: ScreenshotBackground::Transparent,
            include_shadows: false,
            padding: ScreenshotPadding::ZERO,
            padding_background: ScreenshotBackground::Transparent,
        }
    }
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq)]
pub(crate) struct ScreenshotPart {
    #[knuffel(child)]
    path: Option<ScreenshotPath>,
    #[knuffel(child, unwrap(argument))]
    window_background: Option<ScreenshotBackground>,
    #[knuffel(child, unwrap(argument))]
    include_shadows: Option<bool>,
    #[knuffel(child)]
    padding: Option<ScreenshotPadding>,
    #[knuffel(child, unwrap(argument))]
    padding_background: Option<ScreenshotBackground>,
}

impl MergeWith<ScreenshotPart> for Screenshot {
    fn merge_with(&mut self, part: &ScreenshotPart) {
        if let Some(path) = &part.path {
            self.path = path.clone();
        }
        if let Some(wb) = part.window_background {
            self.window_background = wb;
        }
        if let Some(is) = part.include_shadows {
            self.include_shadows = is;
        }
        if let Some(pad) = part.padding {
            self.padding = pad;
        }
        if let Some(pb) = part.padding_background {
            self.padding_background = pb;
        }
    }
}

impl MergeWith<crate::window_rule::WindowScreenshotRule> for Screenshot {
    fn merge_with(&mut self, part: &crate::window_rule::WindowScreenshotRule) {
        if let Some(wb) = part.window_background {
            self.window_background = wb;
        }
        if let Some(is) = part.include_shadows {
            self.include_shadows = is;
        }
        if let Some(pad) = part.padding {
            self.padding = pad;
        }
        if let Some(pb) = part.padding_background {
            self.padding_background = pb;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Config;

    #[test]
    fn test_screenshot_background_from_str() {
        assert_eq!(
            "transparent".parse::<ScreenshotBackground>().unwrap(),
            ScreenshotBackground::Transparent
        );
        assert_eq!(
            "desktop".parse::<ScreenshotBackground>().unwrap(),
            ScreenshotBackground::Desktop
        );
        assert_eq!(
            "wallpaper".parse::<ScreenshotBackground>().unwrap(),
            ScreenshotBackground::Desktop
        );
        assert_eq!(
            "#123456".parse::<ScreenshotBackground>().unwrap(),
            ScreenshotBackground::Color(Color::from_rgba8_unpremul(0x12, 0x34, 0x56, 0xff))
        );
        assert!("invalid_color_xyz".parse::<ScreenshotBackground>().is_err());
    }

    fn edges(padding: ScreenshotPadding) -> [f64; 4] {
        [padding.top, padding.right, padding.bottom, padding.left]
    }

    #[test]
    fn test_screenshot_padding_from_str() {
        for (input, expected) in [
            ("32", [32.; 4]),
            ("24 32", [24., 32., 24., 32.]),
            ("10 20 30 40", [10., 20., 30., 40.]),
            ("top=16 right=32 bottom=24 left=32", [16., 32., 24., 32.]),
            ("top=-10 left=-5 right=20 bottom=0", [0., 20., 0., 0.]),
        ] {
            let padding = input.parse::<ScreenshotPadding>().unwrap();
            assert_eq!(edges(padding), expected, "{input}");
        }
        assert!("top=10 invalid_param".parse::<ScreenshotPadding>().is_err());
        assert!("10 20 30".parse::<ScreenshotPadding>().is_err());
    }

    #[test]
    fn reject_invalid_screenshot_options() {
        for id in [None, Some(42)] {
            for (background, padding, outside) in [
                ("invalid", "1", "transparent"),
                ("desktop", "1 2 3", "transparent"),
                ("desktop", "left=NaN", "transparent"),
                ("desktop", "inf", "transparent"),
                ("desktop", "2147483647", "transparent"),
                ("desktop", "1", "invalid"),
            ] {
                let action = niri_ipc::Action::ScreenshotWindow {
                    id,
                    write_to_disk: false,
                    show_pointer: false,
                    path: None,
                    include_shadows: None,
                    window_background: Some(background.into()),
                    padding: Some(padding.into()),
                    padding_background: Some(outside.into()),
                };
                assert!(
                    crate::Action::try_from(action).is_err(),
                    "{background} {padding} {outside}"
                );
            }
        }

        assert!(Config::parse_mem("screenshot { padding 2147483647; }").is_err());
        assert!(Config::parse_mem("screenshot { padding left=2147483647; }").is_err());
    }

    #[test]
    fn test_parse_screenshot_config_all_options() {
        let config = Config::parse_mem(
            r##"
            screenshot {
                path "~/Pictures/Custom/shot.png"
                window-background "desktop"
                include-shadows true
                padding 32
                padding-background "#123456"
            }
            "##,
        )
        .unwrap();

        assert_eq!(
            config.screenshot.path.0.as_deref(),
            Some("~/Pictures/Custom/shot.png")
        );
        assert_eq!(
            config.screenshot_path.0.as_deref(),
            Some("~/Pictures/Custom/shot.png")
        );
        assert_eq!(
            config.screenshot.window_background,
            ScreenshotBackground::Desktop
        );
        assert!(config.screenshot.include_shadows);
        assert_eq!(edges(config.screenshot.padding), [32.; 4]);
        assert_eq!(
            config.screenshot.padding_background,
            ScreenshotBackground::Color(Color::from_rgba8_unpremul(0x12, 0x34, 0x56, 0xff))
        );
    }

    #[test]
    fn test_parse_screenshot_padding_variations() {
        for (input, expected) in [
            ("40", [40.; 4]),
            ("20 30", [20., 30., 20., 30.]),
            ("10 20 30 40", [10., 20., 30., 40.]),
            ("top=15 right=25 bottom=35 left=45", [15., 25., 35., 45.]),
            ("50 top=12 left=14", [12., 50., 50., 14.]),
        ] {
            let config = Config::parse_mem(&format!("screenshot {{ padding {input}; }}")).unwrap();
            assert_eq!(edges(config.screenshot.padding), expected, "{input}");
        }
    }

    #[test]
    fn test_screenshot_path_backward_compat() {
        let config = Config::parse_mem(
            r##"
            screenshot-path "~/OldPath/shot.png"
            "##,
        )
        .unwrap();

        assert_eq!(
            config.screenshot_path.0.as_deref(),
            Some("~/OldPath/shot.png")
        );
        assert_eq!(
            config.screenshot.path.0.as_deref(),
            Some("~/OldPath/shot.png")
        );

        let config_null = Config::parse_mem(
            r##"
            screenshot-path null
            "##,
        )
        .unwrap();

        assert_eq!(config_null.screenshot_path.0, None);
        assert_eq!(config_null.screenshot.path.0, None);
    }

    #[test]
    fn test_window_rule_screenshot() {
        let config = Config::parse_mem(
            r##"
            window-rule {
                match app-id="test-app"
                screenshot {
                    window-background "wallpaper"
                    include-shadows false
                    padding 16 24
                    padding-background "transparent"
                }
            }
            "##,
        )
        .unwrap();

        assert_eq!(config.window_rules.len(), 1);
        let rule = &config.window_rules[0];
        assert_eq!(
            rule.screenshot.window_background,
            Some(ScreenshotBackground::Desktop)
        );
        assert_eq!(rule.screenshot.include_shadows, Some(false));
        assert_eq!(
            rule.screenshot.padding.map(edges),
            Some([16., 24., 16., 24.])
        );
        assert_eq!(
            rule.screenshot.padding_background,
            Some(ScreenshotBackground::Transparent)
        );
    }

    #[test]
    fn test_merge_window_screenshot_rule_into_screenshot() {
        let mut screenshot = Screenshot::default();
        let rule = crate::window_rule::WindowScreenshotRule {
            window_background: Some(ScreenshotBackground::Desktop),
            include_shadows: Some(true),
            padding: Some(ScreenshotPadding::uniform(24.0)),
            padding_background: Some(ScreenshotBackground::Color(Color::from_rgba8_unpremul(
                1, 2, 3, 255,
            ))),
        };

        screenshot.merge_with(&rule);

        assert_eq!(screenshot.window_background, ScreenshotBackground::Desktop);
        assert!(screenshot.include_shadows);
        assert_eq!(edges(screenshot.padding), [24.; 4]);
        assert_eq!(
            screenshot.padding_background,
            ScreenshotBackground::Color(Color::from_rgba8_unpremul(1, 2, 3, 255))
        );
    }
}
