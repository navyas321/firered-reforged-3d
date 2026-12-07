//! Window mode and render resolution.
//!
//! - Borderless fullscreen: F12, F11 or Alt+Enter anywhere, holding View on a controller, or the
//!   Settings row (key F). The choice is
//!   saved in config.ini (`fullscreen=1`); `--fullscreen` / `--windowed` pick it for one run.
//! - The 3D scene renders at least 1080 pixels tall (the window's own height when that is taller,
//!   up to 2160) with the window's aspect ratio, then is scaled to the window with linear filtering.
//!   In the default 1280x720 window that is 1920x1080 scaled down, which smooths jagged edges.
//! - The HUD scales with the window, so it keeps its 1280x720 layout at any size.

use super::*;
use bevy::image::ImageSampler;
use bevy::render::render_resource::Extent3d;
use bevy::ui::UiScale;
use bevy::window::{CursorGrabMode, CursorOptions, MonitorSelection, PrimaryWindow, WindowMode, WindowPosition};

/// Smallest scene height in pixels (1080p).
pub(super) const MIN_HEIGHT: u32 = 1080;
/// Largest scene height (4K), so a very large window cannot ask for a huge render target.
pub(super) const MAX_HEIGHT: u32 = 2160;
/// Widest scene, for extreme aspect ratios.
const MAX_WIDTH: u32 = 8192;
/// The window size the HUD layout was designed for.
const BASE: Vec2 = Vec2::new(1280., 720.);

/// The image the 3D scene camera renders into (shown full-window behind the HUD).
#[derive(Resource)]
pub(super) struct SceneTarget(pub Handle<Image>);

/// The render target the scene starts with, before the first window size is known.
pub(super) fn new_scene_image() -> Image {
    let mut image = Image::new_target_texture(
        MIN_HEIGHT * 16 / 9,
        MIN_HEIGHT,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
    );
    // The scene is shown scaled when it is not exactly the window size: filter it smoothly
    // instead of using the game's default nearest-neighbour sampling for pixel art.
    image.sampler = ImageSampler::linear();
    // Keep the zero-filled CPU copy: with `data = None` Bevy 0.17 tries to copy the old texture
    // on first upload and resize, and wgpu rejects it (battle and fullscreen runs panicked).
    image
}

/// Window mode at startup. The window does not exist yet, so the primary monitor is used.
pub(super) fn startup_mode(fullscreen: bool) -> WindowMode {
    if fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
    } else {
        WindowMode::Windowed
    }
}

/// Scene render size for a window of `w` x `h` physical pixels: at least 1080 tall (2160 at most),
/// same aspect as the window. `None` while the window has no area (minimised).
pub(super) fn render_size(w: u32, h: u32) -> Option<UVec2> {
    if w == 0 || h == 0 {
        return None;
    }
    let height = h.clamp(MIN_HEIGHT, MAX_HEIGHT);
    let width = (u64::from(w) * u64::from(height) + u64::from(h) / 2) / u64::from(h);
    Some(UVec2::new(width.clamp(1, u64::from(MAX_WIDTH)) as u32, height))
}

/// HUD scale that keeps the 1280x720 layout filling the same share of a `w` x `h` window
/// (logical pixels, so Windows display scaling is already accounted for).
pub(super) fn ui_scale(w: f32, h: f32) -> f32 {
    if !(w > 0. && h > 0.) {
        return 1.;
    }
    (w / BASE.x).min(h / BASE.y).clamp(0.5, 4.)
}

/// F11 / Alt+Enter toggle fullscreen on any screen. Runs after controller input is merged in, and
/// takes Alt+Enter's Enter press away so it does not also confirm a dialogue line or menu.
pub(super) fn hotkeys(mut keys: ResMut<ButtonInput<KeyCode>>, mut p: ResMut<Preferences>) {
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    let alt_enter = alt && keys.just_pressed(KeyCode::Enter);
    if alt_enter {
        keys.clear_just_pressed(KeyCode::Enter);
    }
    // F12 is also what holding View on a controller sends (gamepad::view_gesture).
    if alt_enter || keys.just_pressed(KeyCode::F11) || keys.just_pressed(KeyCode::F12) {
        p.toggle_fullscreen();
    }
}

/// Whether the mouse pointer is drawn, and whether this rule is the one hiding it (owner, 2026-11-29: the
/// pointer showed when a battle started while playing with a controller). While a controller is the device
/// in use the pointer is hidden on every screen. When the keyboard or mouse takes over again it comes back,
/// unless it is held for the camera. Otherwise whatever the screen set stands.
pub(super) fn pointer_shown(pad_in_use: bool, was_hiding: bool, shown: bool, held_for_camera: bool) -> (bool, bool) {
    if pad_in_use {
        (false, true)
    } else if was_hiding {
        (!held_for_camera, false)
    } else {
        (shown, false)
    }
}

/// PostUpdate, after every screen has had its say and before the window takes the change: the pointer
/// follows the device in use (`pointer_shown`).
pub(super) fn pointer(pad: Res<gamepad::Pad>, mut window: Single<&mut CursorOptions, With<PrimaryWindow>>, mut hiding: Local<bool>) {
    let (shown, now) = pointer_shown(pad.shows_pad(), *hiding, window.visible, window.grab_mode != CursorGrabMode::None);
    if window.visible != shown {
        window.visible = shown;
    }
    *hiding = now;
}

/// Where the window goes when fullscreen is left: where the player had it (the window keeps its place), or the middle of the monitor when it
/// has none (a game started in fullscreen has no earlier place).
pub(super) fn back_from_fullscreen(was_at: Option<IVec2>) -> WindowPosition {
    match was_at {
        Some(at) => WindowPosition::At(at),
        None => WindowPosition::Centered(MonitorSelection::Current),
    }
}

/// Applies the fullscreen setting to the window, sizes the scene render target to the window and
/// scales the HUD. Only touches the window, image and scale when something actually changed.
pub(super) fn apply(
    p: Res<Preferences>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    target: Res<SceneTarget>,
    mut images: ResMut<Assets<Image>>,
    mut ui: ResMut<UiScale>,
    mut logged: Local<Option<(UVec2, UVec2, bool)>>,
    mut windowed_size: Local<Option<Vec2>>,
    mut windowed_at: Local<Option<IVec2>>,
) {
    let fullscreen = !matches!(window.mode, WindowMode::Windowed);
    if !fullscreen {
        // Remember the player's window size, to come back to it after fullscreen.
        *windowed_size = Some(Vec2::new(window.width(), window.height()));
        // And where it stood, so leaving fullscreen puts it back there (BL-2894).
        if let WindowPosition::At(at) = window.position {
            *windowed_at = Some(at);
        }
    }
    // Hidden test windows (captures, smokes) never change mode; the setting itself still flips.
    if fullscreen != p.fullscreen && window.visible {
        if p.fullscreen {
            // Current: go fullscreen on whichever monitor the window is on.
            window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        } else {
            // A game started in fullscreen has no earlier window size for Windows to restore
            // (it came back at 800x600), so set the last windowed size, or the 1280x720 default.
            window.mode = WindowMode::Windowed;
            let size = windowed_size.unwrap_or(BASE);
            window.resolution.set(size.x, size.y);
            window.position = back_from_fullscreen(*windowed_at);
        }
    }
    let scale = ui_scale(window.width(), window.height());
    if (ui.0 - scale).abs() > 1e-4 {
        ui.0 = scale;
    }
    let physical = window.physical_size();
    let Some(size) = render_size(physical.x, physical.y) else {
        return;
    };
    if images.get(&target.0).is_some_and(|image| image.size() != size)
        && let Some(image) = images.get_mut(&target.0)
    {
        image.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
    let state = (physical, size, fullscreen);
    if *logged != Some(state) {
        *logged = Some(state);
        eprintln!(
            "Display: {} window {}x{}, scene renders at {}x{}, HUD scale {:.2}",
            if fullscreen { "fullscreen" } else { "windowed" },
            physical.x,
            physical.y,
            size.x,
            size.y,
            scale
        );
    }
}

#[cfg(test)]
mod tests {
    /// The pointer follows the device in use: hidden with a controller on every screen (a battle, a menu,
    /// the first screen), back with the mouse unless the camera holds it.
    #[test]
    fn the_pointer_hides_while_a_controller_is_in_use() {
        // A battle starts while playing with a controller: the screen asks for the pointer, the rule hides it.
        assert_eq!(pointer_shown(true, false, true, false), (false, true));
        assert_eq!(pointer_shown(true, true, false, false), (false, true));
        // The mouse takes over in a menu or a battle: the pointer comes back.
        assert_eq!(pointer_shown(false, true, false, false), (true, false));
        // The mouse takes over while exploring with the camera held: it stays hidden, as before.
        assert_eq!(pointer_shown(false, true, false, true), (false, false));
        // No controller in use: whatever the screen set stands.
        assert_eq!(pointer_shown(false, false, true, false), (true, false));
        assert_eq!(pointer_shown(false, false, false, true), (false, false));
    }

    use super::*;

    #[test]
    fn scene_renders_at_least_1080p_with_the_window_shape() {
        // Default window: 720p window, 1080p scene.
        assert_eq!(render_size(1280, 720), Some(UVec2::new(1920, 1080)));
        // 1080p fullscreen renders 1:1.
        assert_eq!(render_size(1920, 1080), Some(UVec2::new(1920, 1080)));
        // Taller screens render at their own height, up to 4K.
        assert_eq!(render_size(2560, 1440), Some(UVec2::new(2560, 1440)));
        assert_eq!(render_size(3840, 2160), Some(UVec2::new(3840, 2160)));
        assert_eq!(render_size(7680, 4320), Some(UVec2::new(3840, 2160)));
        // Other shapes keep their aspect ratio instead of stretching a 16:9 image.
        assert_eq!(render_size(1920, 1200), Some(UVec2::new(1920, 1200)));
        assert_eq!(render_size(3440, 1440), Some(UVec2::new(3440, 1440)));
        assert_eq!(render_size(800, 600), Some(UVec2::new(1440, 1080)));
        // Minimised windows keep the current target; absurd shapes stay within GPU limits.
        assert_eq!(render_size(0, 0), None);
        assert_eq!(render_size(1920, 0), None);
        assert_eq!(render_size(100_000, 100), Some(UVec2::new(MAX_WIDTH, MIN_HEIGHT)));
        assert_eq!(render_size(1, 4000), Some(UVec2::new(1, MAX_HEIGHT)));
    }

    #[test]
    fn hud_keeps_its_720p_layout_at_any_window_size() {
        assert_eq!(ui_scale(1280., 720.), 1.);
        assert_eq!(ui_scale(1920., 1080.), 1.5);
        assert_eq!(ui_scale(2560., 1440.), 2.);
        // Wider or narrower than 16:9: the smaller ratio, so the HUD always fits.
        assert_eq!(ui_scale(2560., 1080.), 1.5);
        assert_eq!(ui_scale(1280., 1024.), 1.);
        assert_eq!(ui_scale(0., 0.), 1.);
        assert_eq!(ui_scale(100., 100.), 0.5);
    }

    #[test]
    fn leaving_fullscreen_puts_the_window_back_where_it_was() {
        assert_eq!(back_from_fullscreen(Some(IVec2::new(-1500, 120))), WindowPosition::At(IVec2::new(-1500, 120)));
        assert_eq!(back_from_fullscreen(None), WindowPosition::Centered(MonitorSelection::Current));
    }

    #[test]
    fn startup_window_mode_follows_the_setting() {
        assert_eq!(startup_mode(false), WindowMode::Windowed);
        assert_eq!(startup_mode(true), WindowMode::BorderlessFullscreen(MonitorSelection::Primary));
    }
}
