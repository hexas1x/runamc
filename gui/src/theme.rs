//! Design tokens for the GUI, exposed to QML as the `Theme` singleton.
//!
//! QML never hard-codes colours, radii or animation timings: everything comes
//! from here. The `accent` token is writable so the settings page can recolour
//! the whole interface at runtime (the choice is persisted in the shared
//! `config.json`).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QColor, bg)]
        #[qproperty(QColor, bg_deep, cxx_name = "bgDeep")]
        #[qproperty(QColor, surface)]
        #[qproperty(QColor, surface_alt, cxx_name = "surfaceAlt")]
        #[qproperty(QColor, card)]
        #[qproperty(QColor, border)]
        #[qproperty(QColor, border_hi, cxx_name = "borderHi")]
        #[qproperty(QColor, text)]
        #[qproperty(QColor, muted)]
        #[qproperty(QColor, dim)]
        #[qproperty(QColor, accent)]
        #[qproperty(QColor, default_accent, cxx_name = "defaultAccent")]
        #[qproperty(QColor, accent_text, cxx_name = "accentText")]
        #[qproperty(QColor, danger)]
        #[qproperty(QColor, warning)]
        #[qproperty(QColor, shadow)]
        #[qproperty(QColor, overlay)]
        #[qproperty(i32, radius_sm, cxx_name = "radiusSm")]
        #[qproperty(i32, radius_md, cxx_name = "radiusMd")]
        #[qproperty(i32, radius_lg, cxx_name = "radiusLg")]
        #[qproperty(i32, radius_xl, cxx_name = "radiusXl")]
        #[qproperty(i32, dur_fast, cxx_name = "durFast")]
        #[qproperty(i32, dur_mid, cxx_name = "durMid")]
        #[qproperty(i32, dur_slow, cxx_name = "durSlow")]
        #[qproperty(i32, dur_expressive, cxx_name = "durExpressive")]
        #[qproperty(f64, spring_fast_stiff, cxx_name = "springFastStiff")]
        #[qproperty(f64, spring_fast_damp, cxx_name = "springFastDamp")]
        #[qproperty(f64, spring_stiff, cxx_name = "springStiff")]
        #[qproperty(f64, spring_damp, cxx_name = "springDamp")]
        #[qproperty(f64, spring_soft_stiff, cxx_name = "springSoftStiff")]
        #[qproperty(f64, spring_soft_damp, cxx_name = "springSoftDamp")]
        #[qproperty(f64, spring_bounce_stiff, cxx_name = "springBounceStiff")]
        #[qproperty(f64, spring_bounce_damp, cxx_name = "springBounceDamp")]
        #[qproperty(f64, spring_mass, cxx_name = "springMass")]
        #[qproperty(i32, font_xs, cxx_name = "fontXs")]
        #[qproperty(i32, font_sm, cxx_name = "fontSm")]
        #[qproperty(i32, font_md, cxx_name = "fontMd")]
        #[qproperty(i32, font_lg, cxx_name = "fontLg")]
        #[qproperty(i32, font_xl, cxx_name = "fontXl")]
        #[qproperty(i32, font_hero, cxx_name = "fontHero")]
        type Theme = super::ThemeRust;
    }
}

pub struct ThemeRust {
    bg: cxx_qt_lib::QColor,
    bg_deep: cxx_qt_lib::QColor,
    surface: cxx_qt_lib::QColor,
    surface_alt: cxx_qt_lib::QColor,
    card: cxx_qt_lib::QColor,
    border: cxx_qt_lib::QColor,
    border_hi: cxx_qt_lib::QColor,
    text: cxx_qt_lib::QColor,
    muted: cxx_qt_lib::QColor,
    dim: cxx_qt_lib::QColor,
    accent: cxx_qt_lib::QColor,
    default_accent: cxx_qt_lib::QColor,
    accent_text: cxx_qt_lib::QColor,
    danger: cxx_qt_lib::QColor,
    warning: cxx_qt_lib::QColor,
    shadow: cxx_qt_lib::QColor,
    overlay: cxx_qt_lib::QColor,
    radius_sm: i32,
    radius_md: i32,
    radius_lg: i32,
    radius_xl: i32,
    dur_fast: i32,
    dur_mid: i32,
    dur_slow: i32,
    dur_expressive: i32,
    spring_fast_stiff: f64,
    spring_fast_damp: f64,
    spring_stiff: f64,
    spring_damp: f64,
    spring_soft_stiff: f64,
    spring_soft_damp: f64,
    spring_bounce_stiff: f64,
    spring_bounce_damp: f64,
    spring_mass: f64,
    font_xs: i32,
    font_sm: i32,
    font_md: i32,
    font_lg: i32,
    font_xl: i32,
    font_hero: i32,
}

impl Default for ThemeRust {
    fn default() -> Self {
        let accent = rgb(0x6e, 0xe7, 0xa8);
        Self {
            bg: rgb(0x0b, 0x0c, 0x10),
            bg_deep: rgb(0x07, 0x08, 0x0b),
            surface: rgb(0x11, 0x13, 0x19),
            surface_alt: rgb(0x16, 0x19, 0x21),
            card: rgb(0x13, 0x16, 0x1d),
            border: rgb(0x22, 0x26, 0x30),
            border_hi: rgb(0x30, 0x36, 0x43),
            text: rgb(0xea, 0xee, 0xf5),
            muted: rgb(0x9b, 0xa4, 0xb2),
            dim: rgb(0x6a, 0x73, 0x80),
            accent: accent.clone(),
            default_accent: accent,
            accent_text: rgb(0x08, 0x14, 0x0e),
            danger: rgb(0xf2, 0x76, 0x76),
            warning: rgb(0xe8, 0xb8, 0x6d),
            shadow: rgba(0x00, 0x00, 0x00, 0.55),
            overlay: rgba(0x05, 0x06, 0x09, 0.66),
            radius_sm: 8,
            radius_md: 12,
            radius_lg: 16,
            radius_xl: 22,
            // Material 3 Expressive motion tokens: short effects durations and
            // Qt-tuned spatial springs (Qt integrates spring/damping directly,
            // so values stay in its dimensionless range rather than SI units).
            dur_fast: 140,
            dur_mid: 240,
            dur_slow: 400,
            dur_expressive: 560,
            spring_fast_stiff: 26.0,
            spring_fast_damp: 1.0,
            spring_stiff: 16.0,
            spring_damp: 0.8,
            spring_soft_stiff: 10.0,
            spring_soft_damp: 0.55,
            spring_bounce_stiff: 20.0,
            spring_bounce_damp: 0.5,
            spring_mass: 1.0,
            font_xs: 10,
            font_sm: 11,
            font_md: 13,
            font_lg: 15,
            font_xl: 19,
            font_hero: 30,
        }
    }
}

fn rgb(red: u8, green: u8, blue: u8) -> cxx_qt_lib::QColor {
    cxx_qt_lib::QColor::from_rgb(i32::from(red), i32::from(green), i32::from(blue))
}

fn rgba(red: u8, green: u8, blue: u8, alpha: f32) -> cxx_qt_lib::QColor {
    cxx_qt_lib::QColor::from_rgba_f(
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
        alpha,
    )
}
