use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::Context;

/// Work outside the interface thread, which may answer more than once. Starting another one drops
/// the answers of the one before, so only the latest request changes the screen.
pub struct Task<T>(Option<Receiver<T>>);

impl<T> Default for Task<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Send + 'static> Task<T> {
    pub fn start(&mut self, ctx: &Context, work: impl FnOnce(&dyn Fn(T)) + Send + 'static) {
        let (sender, receiver) = channel();
        self.0 = Some(receiver);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            work(&|answer| {
                // The receiver is gone when a newer request took over.
                let _ = sender.send(answer);
                ctx.request_repaint();
            });
            drop(sender);
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) -> Option<T> {
        match self.0.as_ref()?.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.0 = None;
                None
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.0.is_some()
    }
}
