//! Puts a window on the screen on any Windows PC. OpenGL comes first, as in
//! every launcher of the family; where it can't be had (an old or basic
//! driver, a virtual machine, Windows Sandbox) Direct3D 12 draws the same
//! window, on the graphics card or, last, on the processor (WARP, part of
//! Windows).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::{App, CreationContext, NativeOptions, Renderer};

/// What draws the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    OpenGl,
    Direct3d,
    Processor,
}

/// In the order they are tried.
pub const WAYS: [Way; 3] = [Way::OpenGl, Way::Direct3d, Way::Processor];

/// For support and tests, not an option: `direct3d` makes OpenGL fail, and
/// `processor` the graphics card too.
pub const TEST_VARIABLE: &str = "TOCA_WINDOW_TEST";

/// The ways that must fail, from [`TEST_VARIABLE`]'s value.
fn failing(value: Option<&str>) -> &'static [Way] {
    match value {
        Some("direct3d") => &WAYS[..1],
        Some("processor") => &WAYS[..2],
        _ => &[],
    }
}

/// Which adapter a way takes among those Windows has, best first.
fn choose(kinds: &[wgpu::DeviceType], way: Way) -> Option<usize> {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, VirtualGpu};
    // The window is light work: the card that saves power will do.
    let wanted: &[_] = match way {
        Way::Processor => &[Cpu],
        _ => &[IntegratedGpu, DiscreteGpu, VirtualGpu],
    };
    wanted
        .iter()
        .find_map(|kind| kinds.iter().position(|k| k == kind))
}

fn set(options: &mut NativeOptions, way: Way) {
    if way == Way::OpenGl {
        options.renderer = Renderer::Glow;
        return;
    }
    options.renderer = Renderer::Wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    // The shader compiler that is part of Windows.
    setup
        .instance_descriptor
        .backend_options
        .dx12
        .shader_compiler = wgpu::Dx12Compiler::Fxc;
    setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
        let fit: Vec<_> = adapters
            .iter()
            .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
            .collect();
        let kinds: Vec<_> = fit.iter().map(|a| a.get_info().device_type).collect();
        choose(&kinds, way)
            .map(|i| fit[i].clone())
            .ok_or_else(|| format!("no adapter among {kinds:?}"))
    }));
    options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(setup);
}

/// Shows `app`'s window until it is closed, by the first of [`WAYS`] that
/// works. `log` hears of each that doesn't; the error names them all.
pub fn run<'a>(
    title: &str,
    options: impl Fn() -> NativeOptions,
    log: impl Fn(&str),
    app: impl FnOnce(&CreationContext<'_>) -> Box<dyn App + 'a> + 'a,
) -> Result<Way, String> {
    let test = std::env::var(TEST_VARIABLE).ok();
    let failing = failing(test.as_deref());
    // Made once a way works, so one that fails leaves it for the next.
    let app = Rc::new(RefCell::new(Some(app)));
    let mut errors = Vec::new();
    for way in WAYS {
        let mut options = options();
        set(&mut options, way);
        let fails = failing.contains(&way);
        let make = app.clone();
        let shown = eframe::run_native(
            title,
            options,
            Box::new(move |cc| {
                if fails {
                    return Err(TEST_VARIABLE.into());
                }
                let make = make.borrow_mut().take().ok_or("made before")?;
                Ok(make(cc))
            }),
        );
        let Err(e) = shown else { return Ok(way) };
        let error = format!("{way:?}: {e}");
        log(&format!("window: {error}"));
        errors.push(error);
        if app.borrow().is_none() {
            // It was on the screen: what the player did there is done.
            break;
        }
    }
    Err(errors.join("\n"))
}

/// Whether the processor draws this window: then each frame is dear, and it
/// should draw only what changes.
pub fn by_processor(cc: &CreationContext<'_>) -> bool {
    cc.wgpu_render_state
        .as_ref()
        .is_some_and(|gpu| gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu)
}

#[cfg(test)]
mod tests {
    use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};

    use super::*;

    #[test]
    fn a_card_draws_before_the_processor_does() {
        let all = [Cpu, DiscreteGpu, IntegratedGpu];
        assert_eq!(choose(&all, Way::Direct3d), Some(2));
        assert_eq!(choose(&all, Way::Processor), Some(0));
        assert_eq!(choose(&[Cpu, VirtualGpu], Way::Direct3d), Some(1));
        assert_eq!(choose(&[Cpu, Other], Way::Direct3d), None);
        assert_eq!(choose(&[DiscreteGpu], Way::Processor), None);
    }

    #[test]
    fn opengl_is_tried_first_and_nothing_fails_unasked() {
        assert_eq!(WAYS[0], Way::OpenGl);
        assert!(failing(None).is_empty() && failing(Some("1")).is_empty());
        assert_eq!(failing(Some("direct3d")), [Way::OpenGl]);
        assert_eq!(failing(Some("processor")), [Way::OpenGl, Way::Direct3d]);
        let mut options = NativeOptions::default();
        set(&mut options, Way::OpenGl);
        assert_eq!(options.renderer, Renderer::Glow);
    }
}
