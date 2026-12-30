//! Shows a [`Viewer`], and tells it what the pointer does.

use dioxus::html::geometry::WheelDelta;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use glam::DVec2;
use viewer::{Renderer, Viewer};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext, WebGlContextAttributes, WebglLoseContext,
};

use crate::js;

/// The canvas, and what draws on it.
struct Screen {
    canvas: HtmlCanvasElement,
    context: WebGl2RenderingContext,
    renderer: Renderer,
}

#[cfg(target_arch = "wasm32")]
fn calls(context: &WebGl2RenderingContext) -> Result<glow::Context, String> {
    Ok(glow::Context::from_webgl2_context(context.clone()))
}

/// Only a browser has WebGL, but the page's tests are built for this computer.
#[cfg(not(target_arch = "wasm32"))]
fn calls(_: &WebGl2RenderingContext) -> Result<glow::Context, String> {
    Err("there is no WebGL here".into())
}

impl Screen {
    fn new(canvas: HtmlCanvasElement) -> Result<Self, String> {
        let how = WebGlContextAttributes::new();
        how.set_antialias(true);
        how.set_stencil(true);
        let context = canvas
            .get_context_with_context_options("webgl2", &how)
            .map_err(|e| js::said(&e))?
            .ok_or("This browser has no WebGL 2, which the view needs.")?;
        let context: WebGl2RenderingContext = context.unchecked_into();
        Ok(Self {
            renderer: Renderer::new(calls(&context)?)?,
            canvas,
            context,
        })
    }

    fn draw(&mut self, viewer: &Viewer) -> Result<(), String> {
        let scale = js::window().device_pixel_ratio();
        let size = (viewer.size * scale).as_uvec2();
        if (self.canvas.width(), self.canvas.height()) != (size.x, size.y) {
            self.canvas.set_width(size.x);
            self.canvas.set_height(size.y);
        }
        self.renderer.draw(viewer, scale)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // A browser only lets a page have a few contexts, and may take long to
        // see that one isn't used any more.
        if let Ok(Some(lose)) = self.context.get_extension("WEBGL_lose_context") {
            lose.unchecked_into::<WebglLoseContext>().lose_context();
        }
    }
}

fn at(event: &PointerData) -> DVec2 {
    let at = event.element_coordinates();
    DVec2::new(at.x, at.y)
}

/// Whether the keys are held that add a click to what is selected, and that
/// have a drag slide the view.
fn adds(event: &PointerData) -> bool {
    let keys = event.modifiers();
    keys.shift() || keys.ctrl() || keys.meta()
}

#[component]
pub fn Canvas(viewer: Signal<Viewer>, onfail: Callback<String>) -> Element {
    let mut screen = use_hook(|| CopyValue::new(None::<Screen>));
    let mut ready = use_signal(|| false);
    use_effect(move || {
        let viewer = viewer.read();
        if ready()
            && let Some(screen) = &mut *screen.write()
            && let Err(why) = screen.draw(&viewer)
        {
            onfail.call(why);
        }
    });
    let label = use_memo(move || viewer.read().label());
    let mounted = move |event: MountedEvent| {
        let element = event.data().as_web_event();
        match Screen::new(element.unchecked_into()) {
            Ok(made) => {
                screen.set(Some(made));
                ready.set(true);
            }
            Err(why) => onfail.call(why),
        }
    };
    let resized = move |event: ResizeEvent| {
        if let Ok(size) = event.get_content_box_size()
            && size.width >= 1.0
            && size.height >= 1.0
        {
            viewer.write().size = DVec2::new(size.width, size.height);
        }
    };
    let pressed = move |event: PointerEvent| {
        let primary = event.trigger_button() == Some(MouseButton::Primary);
        let slide = !primary || adds(&event);
        // The pointer stays this canvas's until it goes up, wherever it is.
        let web = event.data().as_web_event();
        if let Some(target) = web.target() {
            let _ = target
                .unchecked_into::<web_sys::Element>()
                .set_pointer_capture(web.pointer_id());
        }
        viewer.write().press(event.pointer_id(), at(&event), slide);
    };
    let moved = move |event: PointerEvent| {
        if viewer.peek().follows() {
            viewer.write().motion(event.pointer_id(), at(&event));
        }
    };
    let released = move |event: PointerEvent| {
        let primary = event.trigger_button() == Some(MouseButton::Primary);
        viewer
            .write()
            .release(event.pointer_id(), adds(&event), primary);
    };
    rsx! {
        div { id: "canvas", onresize: resized,
            canvas {
                onmounted: mounted,
                onpointerdown: pressed,
                onpointermove: moved,
                onpointerup: released,
                onpointercancel: move |event| viewer.write().release(event.pointer_id(), false, false),
                onpointerleave: move |_| {
                    if viewer.peek().follows() {
                        viewer.write().leave();
                    }
                },
                oncontextmenu: |event| event.prevent_default(),
                ondoubleclick: move |event| {
                    let at = event.element_coordinates();
                    viewer.write().double(DVec2::new(at.x, at.y));
                },
                onwheel: move |event| {
                    event.prevent_default();
                    let lines = match event.delta() {
                        WheelDelta::Pixels(by) => by.y / 100.0,
                        WheelDelta::Lines(by) => by.y / 3.0,
                        WheelDelta::Pages(by) => by.y,
                    };
                    let at = event.element_coordinates();
                    viewer.write().zoom(1.2f64.powf(lines), DVec2::new(at.x, at.y));
                },
            }
            if let Some((said, at)) = label() {
                span { class: "measured", left: "{at.x}px", top: "{at.y}px", "{said}" }
            }
        }
    }
}
