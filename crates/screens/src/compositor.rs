//! What only the Wayland desktop can do for the window: it keeps the screen on while a video plays
//! (`zwp_idle_inhibit_manager_v1`), and it brings the window to the front (`xdg_activation_v1`). Slint has nothing for either,
//! so this speaks to the compositor on Slint's own connection, with a queue of its own.
#![allow(
    unsafe_code,
    reason = "Slint gives its window only as two pointers of libwayland. They are used while the window is there, and never after"
)]

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalList, GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::{
    wp::idle_inhibit::zv1::client::{
        zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1,
        zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
    },
    xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1,
};

struct State;

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ZwpIdleInhibitManagerV1);
delegate_noop!(State: ZwpIdleInhibitorV1);
delegate_noop!(State: XdgActivationV1);

struct Wayland {
    connection: Connection,
    queue: EventQueue<State>,
    globals: GlobalList,
    /// Holds the screen on, as long as it is there.
    inhibitor: Option<(ZwpIdleInhibitManagerV1, ZwpIdleInhibitorV1)>,
}

/// The desktop that the window stands on.
#[derive(Default)]
pub(crate) struct Compositor {
    /// `None` until it is needed for the first time, and `Some(None)` where there is no Wayland.
    wayland: Option<Option<Wayland>>,
    awake: bool,
}

impl std::fmt::Debug for Compositor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compositor")
            .field("awake", &self.awake)
            .finish_non_exhaustive()
    }
}

fn surface(window: &slint::Window, connection: &Connection) -> Option<WlSurface> {
    let handle = window.window_handle();
    let RawWindowHandle::Wayland(handle) = handle.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: the pointer comes from the window that is there now, and it is a `wl_surface`. The id is only used in the
    // call that follows.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) };
    WlSurface::from_id(connection, id.ok()?).ok()
}

impl Wayland {
    fn of(window: &slint::Window) -> Option<Self> {
        let handle = window.window_handle();
        let RawDisplayHandle::Wayland(handle) = handle.display_handle().ok()?.as_raw() else {
            tracing::info!("no Wayland: the screen may go dark while a video plays");
            return None;
        };
        // SAFETY: Slint keeps its connection for as long as its event loop is there. `Compositor` belongs to the window
        // and goes before it.
        let backend = unsafe { Backend::from_foreign_display(handle.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&connection)
            .inspect_err(|error| tracing::warn!(%error, "the compositor does not say what it can"))
            .ok()?;
        Some(Self {
            connection,
            queue,
            globals,
            inhibitor: None,
        })
    }

    fn keep_awake(&mut self, on: bool, window: &slint::Window) {
        self.may_sleep();
        if !on {
            return self.flush();
        }
        let queue = self.queue.handle();
        let manager = self
            .globals
            .bind::<ZwpIdleInhibitManagerV1, _, _>(&queue, 1..=1, ());
        let manager = manager.inspect_err(
            |error| tracing::warn!(%error, "the screen may go dark while a video plays"),
        );
        if let (Ok(manager), Some(surface)) = (manager, surface(window, &self.connection)) {
            let inhibitor = manager.create_inhibitor(&surface, &queue, ());
            self.inhibitor = Some((manager, inhibitor));
        }
        self.flush();
    }

    fn may_sleep(&mut self) {
        if let Some((manager, inhibitor)) = self.inhibitor.take() {
            inhibitor.destroy();
            manager.destroy();
        }
    }

    fn bring_to_the_front(&self, token: String, window: &slint::Window) {
        let queue = self.queue.handle();
        let activation = self
            .globals
            .bind::<XdgActivationV1, _, _>(&queue, 1..=1, ());
        let activation =
            activation.inspect_err(|error| tracing::info!(%error, "the window stays where it is"));
        if let (Ok(activation), Some(surface)) = (activation, surface(window, &self.connection)) {
            activation.activate(token, &surface);
            activation.destroy();
        }
        self.flush();
    }

    /// Slint reads the answers. This queue gets none that matter.
    fn flush(&self) {
        if let Err(error) = self.connection.flush() {
            tracing::warn!(%error, "the compositor does not hear the window");
        }
    }
}

impl Compositor {
    fn wayland(&mut self, window: &slint::Window) -> Option<&mut Wayland> {
        self.wayland
            .get_or_insert_with(|| Wayland::of(window))
            .as_mut()
    }

    /// The screen stays on, or may go dark again.
    pub fn keep_awake(&mut self, on: bool, window: &slint::Window) {
        if self.awake != on {
            self.awake = on;
            if let Some(wayland) = self.wayland(window) {
                wayland.keep_awake(on, window);
            }
        }
    }

    /// He started the app again, or opened a link. `token`: the desktop's word that he wanted it. Without one most desktops
    /// leave a window where it is.
    pub fn bring_to_the_front(&mut self, token: Option<String>, window: &slint::Window) {
        window.set_minimized(false);
        if let Some(token) = token.filter(|token| !token.is_empty())
            && let Some(wayland) = self.wayland(window)
        {
            wayland.bring_to_the_front(token, window);
        }
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        if let Some(Some(wayland)) = &mut self.wayland {
            wayland.may_sleep();
            wayland.flush();
        }
    }
}
