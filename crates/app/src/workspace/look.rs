// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The window's look: light or dark, accent, tint, material and the other appearance settings,
//! applied from settings and the system.

use gpui::{App, Context, Window, WindowAppearance};

use super::Workspace;
use crate::explorer::Explorer;
use crate::settings::SettingsStore;
use crate::theme;

/// Actual accent color for the setting; `None` is the default Arke orange.
pub(crate) fn chosen_accent(accent: crate::settings::Accent) -> Option<u32> {
    match accent {
        crate::settings::Accent::Arke => None,
        // Fall back to the default if the system color cannot be read.
        crate::settings::Accent::Windows => crate::platform::sys::system_accent(),
        crate::settings::Accent::Color(color) => Some(color),
    }
}

/// The theme's dark style for the setting.
pub(super) const fn dark_style(shade: crate::settings::DarkShade) -> theme::DarkStyle {
    use crate::settings::DarkShade;
    match shade {
        DarkShade::Black => theme::DarkStyle::Black,
        DarkShade::Gray => theme::DarkStyle::Gray,
        DarkShade::Pure => theme::DarkStyle::Pure,
    }
}

/// The theme's Liquid Glass clarity preset for the setting.
pub(super) const fn glass_clarity(clarity: crate::settings::GlassClarity) -> theme::GlassClarity {
    use crate::settings::GlassClarity;
    match clarity {
        GlassClarity::Clear => theme::GlassClarity::Clear,
        GlassClarity::Balanced => theme::GlassClarity::Balanced,
        GlassClarity::Bright => theme::GlassClarity::Bright,
    }
}

/// Maps a configured `Material` to the platform `WindowBackgroundAppearance`.
const fn window_background_for(
    material: crate::settings::Material,
) -> gpui::WindowBackgroundAppearance {
    match material {
        crate::settings::Material::MicaAlt => gpui::WindowBackgroundAppearance::MicaAltBackdrop,
        crate::settings::Material::Acrylic | crate::settings::Material::LiquidGlass => {
            gpui::WindowBackgroundAppearance::AcrylicBackdrop
        }
        crate::settings::Material::LiquidGlassBlur => gpui::WindowBackgroundAppearance::Blurred,
        crate::settings::Material::Mica => gpui::WindowBackgroundAppearance::MicaBackdrop,
        crate::settings::Material::Solid => gpui::WindowBackgroundAppearance::Opaque,
    }
}

/// Resolves whether dark mode is active using the exact same priority order everywhere:
/// `ARKE_THEME`, then saved theme setting, then desktop user theme, then window appearance.
fn effective_dark(look: &crate::settings::Settings, appearance: WindowAppearance) -> bool {
    let forced = std::env::var("ARKE_THEME")
        .ok()
        .and_then(|v| match v.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        });
    let chosen = match look.theme {
        crate::settings::ThemeMode::Light => Some(false),
        crate::settings::ThemeMode::Dark => Some(true),
        crate::settings::ThemeMode::System => None,
    };
    // Run as another account than the desktop's, "System" is the desktop's (#1118).
    forced
        .or(chosen)
        .or_else(|| crate::platform::sys::desktop_user_light_theme().map(|light| !light))
        .unwrap_or_else(|| is_dark(appearance))
}

/// Initial window background when opening a main or Properties window so it starts on the actual
/// configured material from frame 1 (no `MicaBackdrop -> Blurred` transition flash and no Acrylic
/// flash on Pure Black cold start).
pub(crate) fn initial_window_background(cx: &mut App) -> gpui::WindowBackgroundAppearance {
    if !theme::mica_available() {
        return gpui::WindowBackgroundAppearance::Opaque;
    }
    let appearance = cx.window_appearance();
    let look = &SettingsStore::global(cx).read(cx).settings;
    let dark = effective_dark(look, appearance);
    if look.material == crate::settings::Material::Solid
        || (dark && look.dark_shade == crate::settings::DarkShade::Pure)
    {
        return gpui::WindowBackgroundAppearance::Opaque;
    }
    window_background_for(look.material)
}

/// Applies light/dark mode and accent. Mode priority: ARKE_THEME, then settings, then system.
/// With Mica the window frame follows too, so Mica picks up the same color.
pub(crate) fn apply_theme(window: &mut Window, cx: &mut App) {
    let look = SettingsStore::global(cx).read(cx).settings.clone();
    let accent = chosen_accent(look.accent);
    let dark = effective_dark(&look, window.appearance());
    // First: whether there is a material depends on both, and the accent and tint are worked out
    // against the dark palette.
    if dark != theme::is_dark() {
        theme::set_dark(dark);
        window.refresh();
    }
    theme::set_dark_style(dark_style(look.dark_shade));
    theme::set_sidebar_collapsed(look.sidebar_collapsed);
    theme::set_accent(accent);
    theme::set_tint(match look.tint {
        crate::settings::Tint::None
        | crate::settings::Tint::Paper
        | crate::settings::Tint::White => None,
        crate::settings::Tint::Accent => Some(accent.unwrap_or(theme::ARKE_ACCENT)),
        crate::settings::Tint::Color(color) => Some(color),
    });
    // The sidebar and top bar in the file list's color (#576).
    theme::set_frame_paper(look.tint == crate::settings::Tint::Paper);
    // The file list in pure white in the light theme.
    theme::set_white_paper(look.tint == crate::settings::Tint::White);
    crate::prefs::apply(&look, cx);
    crate::system_look::set(look.file_icons == crate::settings::FileIcons::System, cx);
    theme::set_font(&look.font);
    theme::set_text_weight(look.font_weight);
    theme::set_text_size(look.text_size);
    theme::set_scale(look.ui_scale);
    theme::set_sidebar_base(look.sidebar_width);
    theme::set_density(look.density);
    theme::set_backdrop(look.background_image.clone().map(|path| {
        (
            path,
            f32::from(look.background_opacity.clamp(5, 100)) / 100.,
        )
    }));
    // Material follows the setting; machines without Mica/DWM backdrop always get solid.
    let wants_backdrop = look.material != crate::settings::Material::Solid;
    theme::set_mica(wants_backdrop);
    theme::set_acrylic(matches!(
        look.material,
        crate::settings::Material::Acrylic | crate::settings::Material::LiquidGlass
    ));
    theme::set_liquid_glass(matches!(
        look.material,
        crate::settings::Material::LiquidGlass | crate::settings::Material::LiquidGlassBlur
    ));
    theme::set_glass_clarity(glass_clarity(look.glass_clarity));
    theme::set_glass_sidebar_island(look.glass_sidebar_island);
    theme::set_glass_pills(look.glass_pills);
    theme::set_glass_specular(look.glass_specular);
    theme::set_glass_menu_translucency(look.glass_menu_translucency);
    let target_bg = if theme::mica() {
        window_background_for(look.material)
    } else {
        gpui::WindowBackgroundAppearance::Opaque
    };
    window.set_background_appearance(target_bg);
    // Non-destructive Win32 runtime fallback:
    // 1. If legacy Always-Blur (`Blurred`) is declined, seamlessly fall back to native Win11
    //    `AcrylicBackdrop` first so the user still gets Liquid Glass.
    // 2. Only if the window still ends up `Opaque`, disable translucent tokens for this draw pass
    //    WITHOUT clearing `theme::mica_available()` — the Material settings card stays visible
    //    and other materials (Mica / Mica Alt / Acrylic / Solid) remain immediately switchable.
    #[cfg(windows)]
    if target_bg != gpui::WindowBackgroundAppearance::Opaque
        && window.background_appearance() == gpui::WindowBackgroundAppearance::Opaque
    {
        if target_bg == gpui::WindowBackgroundAppearance::Blurred {
            window.set_background_appearance(gpui::WindowBackgroundAppearance::AcrylicBackdrop);
        }
        if window.background_appearance() == gpui::WindowBackgroundAppearance::Opaque {
            theme::set_mica(false);
            window.refresh();
        }
    }
    if theme::mica()
        && let Some(hwnd) = Explorer::owner_from(window)
    {
        crate::platform::sys::set_dark_frame(hwnd, dark);
    }
}

const fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Workspace {
    /// Applies the configured mode and accent, and repaints everything if it differs from what this
    /// window last drew. The look is app-wide, so another window may have applied it first.
    pub(super) fn sync_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        apply_theme(window, cx);
        let look = theme::look();
        if look != self.look_seen {
            self.look_seen = look;
            crate::window_place::follow_scale(window, cx);
            window.refresh();
        }
    }
}
