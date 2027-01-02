//! Bounded, host-supplied theme documents. No implicit file or network reads.
use crate::{Border, Design, DesignError, Ink, Role, Theme};
use serde_json::Value;

fn ink(value: &str) -> Result<Ink, DesignError> {
    if value == "default" {
        return Ok(Ink::Default);
    }
    if let Some(hex) = value.strip_prefix('#')
        && hex.len() == 6
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let rgb = u32::from_str_radix(hex, 16)
            .map_err(|_| DesignError::Value("invalid RGB"))?
            .to_be_bytes();
        return Ok(Ink::Rgb(rgb[1], rgb[2], rgb[3]));
    }
    value
        .parse::<u8>()
        .map(Ink::Index)
        .map_err(|_| DesignError::Value("expected #RRGGBB, index or default"))
}

fn toml(t: &toml_edit::Table, depth: u8) -> Result<Value, DesignError> {
    if depth > 1 {
        return Err(DesignError::Value("unexpected section"));
    }
    let mut result = serde_json::Map::new();
    for (key, item) in t.iter() {
        let value = if let Some(v) = item.as_table() {
            toml(v, depth + 1)?
        } else if let Some(v) = item.as_str() {
            v.into()
        } else if let Some(v) = item.as_bool() {
            v.into()
        } else if let Some(v) = item.as_integer() {
            v.into()
        } else {
            return Err(DesignError::Value("unsupported TOML value"));
        };
        result.insert(key.into(), value);
    }
    Ok(Value::Object(result))
}

impl Design {
    /// Parse JSON or TOML, inheriting from a built-in palette. Unknown keys
    /// fail the entire document, so a failed reload leaves the old style intact.
    pub fn parse(text: &str) -> Result<Self, DesignError> {
        if text.len() > 65536 {
            return Err(DesignError::TooLarge);
        }
        let doc = if text.trim_start().starts_with('{') {
            serde_json::from_str(text).map_err(|_| DesignError::Syntax("invalid JSON"))?
        } else {
            let document = toml_edit::Document::parse(text)
                .map_err(|_| DesignError::Syntax("invalid TOML"))?;
            toml(document.as_table(), 0)?
        };
        let root = doc
            .as_object()
            .ok_or(DesignError::Value("expected a theme object"))?;
        let mut design = match root
            .get("extends")
            .map(|v| v.as_str().ok_or(DesignError::Value("expected theme name")))
            .transpose()?
            .unwrap_or("vesper")
        {
            "paper" => Self::paper(),
            name => Self::from(name.parse::<Theme>()?),
        };
        for (key, v) in root {
            match key.as_str() {
                "extends" => {}
                "ascii" => {
                    design.ascii = v.as_bool().ok_or(DesignError::Value("expected boolean"))?
                }
                "reduced_motion" => {
                    design.reduced_motion =
                        v.as_bool().ok_or(DesignError::Value("expected boolean"))?
                }
                "padding" => {
                    design.padding = v
                        .as_u64()
                        .filter(|&n| n <= 8)
                        .ok_or(DesignError::Value("expected padding 0–8"))?
                        as u8
                }
                "border" => {
                    design.border = match v.as_str() {
                        Some("rounded") => Border::Rounded,
                        Some("square") => Border::Square,
                        Some("heavy") => Border::Heavy,
                        Some("double") => Border::Double,
                        Some("ascii") => Border::Ascii,
                        Some("none") => Border::None,
                        _ => return Err(DesignError::Value("unknown border")),
                    }
                }
                "bold" | "underline" | "reverse" => {
                    for (name, value) in v
                        .as_object()
                        .ok_or(DesignError::Value("expected role map"))?
                    {
                        let role = Role::ALL
                            .into_iter()
                            .find(|r| r.name() == name)
                            .ok_or(DesignError::UnknownRole)?;
                        let enabled = value
                            .as_bool()
                            .ok_or(DesignError::Value("expected boolean"))?;
                        let style = design.style_mut(role);
                        match key.as_str() {
                            "bold" => style.bold = enabled,
                            "underline" => style.underline = enabled,
                            _ => style.reverse = enabled,
                        }
                    }
                }
                "foreground" | "background" => {
                    for (name, value) in v
                        .as_object()
                        .ok_or(DesignError::Value("expected role map"))?
                    {
                        let role = Role::ALL
                            .into_iter()
                            .find(|r| r.name() == name)
                            .ok_or(DesignError::UnknownRole)?;
                        let color = ink(value
                            .as_str()
                            .ok_or(DesignError::Value("use a color string"))?)?;
                        let style = design.style_mut(role);
                        if key == "foreground" {
                            style.fg = color;
                        } else {
                            style.bg = color;
                        }
                    }
                }
                _ => return Err(DesignError::UnknownKey),
            }
        }
        if design.ascii && design.border != Border::None {
            design.border = Border::Ascii;
        }
        Ok(design)
    }
}

#[test]
fn equivalent_documents_and_strict_validation() {
    let json = r##"{"extends":"paper","border":"double","foreground":{"accent":"#9834dd"}}"##;
    let toml = "extends='paper'\nborder='double'\n[foreground]\naccent='#9834dd'";
    let result = Design::parse(json).unwrap();
    assert_eq!(Design::parse(toml).unwrap(), result);
    assert_eq!(result.style(Role::Accent).fg, Ink::Rgb(152, 52, 221));
    for (bad, reason) in [
        ("extends='nonexistent'", DesignError::UnknownTheme),
        ("padding=10", DesignError::Value("expected padding 0–8")),
        ("[foreground]\ntitle='fail'", DesignError::UnknownRole),
        (
            "[foreground]\nbody='#zzzzzz'",
            DesignError::Value("expected #RRGGBB, index or default"),
        ),
        ("{", DesignError::Syntax("invalid JSON")),
        ("=", DesignError::Syntax("invalid TOML")),
        ("future=1", DesignError::UnknownKey),
        ("ascii='false'", DesignError::Value("expected boolean")),
    ] {
        assert_eq!(Design::parse(bad), Err(reason), "{bad}");
    }
    let large = " ".repeat(65537);
    assert_eq!(Design::parse(&large), Err(DesignError::TooLarge));
}

#[test]
fn editor_roles_and_emphasis_obey_depth() {
    let d=Design::parse("extends='paper'\n[bold]\nkeyword=true\n[foreground]\nliteral='#44bb77'\n[underline]\ncomment=true").unwrap();
    assert!(d.style(Role::Keyword).bold && d.style(Role::Comment).underline);
    assert_eq!(d.style(Role::Literal).fg, Ink::Rgb(68, 187, 119));
    assert!(
        d.resolve(crate::Depth::Mono)
            .style(Role::Diagnostic)
            .underline
    );
    assert!(Design::parse("[reverse]\ncaret=1").is_err());
}

#[test]
fn every_identity_round_trips_and_can_be_inherited() {
    for theme in Theme::ALL {
        let name = theme.name();
        assert_eq!(
            serde_json::to_string(&theme).unwrap(),
            format!("\"{name}\"")
        );
        assert_eq!(
            serde_json::from_str::<Theme>(&format!("\"{name}\"")).unwrap(),
            theme
        );
        let inherited = Design::parse(&format!("extends='{name}'")).unwrap();
        assert_eq!(inherited, Design::from(theme));
    }
}
