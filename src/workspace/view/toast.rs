//! In-app toasts in the bottom-right corner. Errors stay until dismissed and
//! identical errors are merged; info toasts disappear after `INFO_TTL`.
//!
//! The list logic takes the current time as a parameter so it can be tested
//! without egui; only `show` draws.

use std::time::{Duration, Instant};

use eframe::egui;

/// How long an info toast stays visible.
pub const INFO_TTL: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Error,
    Info,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    /// How often this message occurred (only errors are merged).
    pub count: u32,
    created: Instant,
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

impl Toasts {
    pub fn push_error(&mut self, text: impl Into<String>) {
        self.push_error_at(text, Instant::now());
    }

    pub fn push_info(&mut self, text: impl Into<String>) {
        self.push_info_at(text, Instant::now());
    }

    fn push_error_at(&mut self, text: impl Into<String>, now: Instant) {
        let text = text.into();
        match self
            .items
            .iter_mut()
            .find(|t| t.kind == ToastKind::Error && t.text == text)
        {
            Some(existing) => existing.count += 1,
            None => self.items.push(Toast { kind: ToastKind::Error, text, count: 1, created: now }),
        }
    }

    fn push_info_at(&mut self, text: impl Into<String>, now: Instant) {
        self.items.push(Toast { kind: ToastKind::Info, text: text.into(), count: 1, created: now });
    }

    /// Removes info toasts older than `INFO_TTL`. Errors are never removed here.
    fn prune(&mut self, now: Instant) {
        self.items
            .retain(|t| t.kind == ToastKind::Error || now.duration_since(t.created) < INFO_TTL);
    }

    pub fn dismiss(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }

    #[cfg(test)]
    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    /// Time until the next info toast expires, if any is shown.
    fn next_expiry(&self, now: Instant) -> Option<Duration> {
        self.items
            .iter()
            .filter(|t| t.kind == ToastKind::Info)
            .map(|t| INFO_TTL.saturating_sub(now.duration_since(t.created)))
            .min()
    }

    /// Draws the toasts and schedules a repaint for the next expiry, so info
    /// toasts disappear even when the window gets no input.
    pub fn show(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.prune(now);
        if self.items.is_empty() {
            return;
        }

        let mut dismissed: Option<usize> = None;
        egui::Area::new(egui::Id::unique("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for (index, toast) in self.items.iter().enumerate() {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.horizontal(|ui| {
                            let color = match toast.kind {
                                ToastKind::Error => ui.visuals().error_fg_color,
                                ToastKind::Info => ui.visuals().text_color(),
                            };
                            ui.colored_label(color, &toast.text);
                            if toast.count > 1 {
                                ui.weak(format!("(x{})", toast.count));
                            }
                            if ui.small_button("x").on_hover_text("Dismiss").clicked() {
                                dismissed = Some(index);
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });

        if let Some(index) = dismissed {
            self.dismiss(index);
        }
        if let Some(wait) = self.next_expiry(now) {
            ctx.request_repaint_after(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_errors_are_merged_with_count() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        for _ in 0..6 {
            toasts.push_error_at("Could not save settings: disk", now);
        }
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.items()[0].count, 6);
    }

    #[test]
    fn different_errors_stay_separate() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        toasts.push_error_at("a", now);
        toasts.push_error_at("b", now);
        assert_eq!(toasts.items().len(), 2);
    }

    #[test]
    fn info_with_same_text_as_error_is_not_merged() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        toasts.push_error_at("x", now);
        toasts.push_info_at("x", now);
        toasts.push_error_at("x", now);
        assert_eq!(toasts.items().len(), 2);
        assert_eq!(toasts.items()[0].count, 2);
    }

    #[test]
    fn errors_never_expire() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        toasts.push_error_at("a", now);
        toasts.prune(now + Duration::from_secs(3600));
        assert_eq!(toasts.items().len(), 1);
    }

    #[test]
    fn info_expires_after_ttl() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        toasts.push_info_at("PDF generated", now);
        toasts.prune(now + INFO_TTL - Duration::from_millis(1));
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.next_expiry(now + Duration::from_secs(1)), Some(INFO_TTL - Duration::from_secs(1)));
        toasts.prune(now + INFO_TTL);
        assert!(toasts.items().is_empty());
        assert_eq!(toasts.next_expiry(now + INFO_TTL), None);
    }

    #[test]
    fn dismiss_removes() {
        let mut toasts = Toasts::default();
        let now = Instant::now();
        toasts.push_error_at("a", now);
        toasts.push_error_at("b", now);
        toasts.dismiss(0);
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.items()[0].text, "b");
        toasts.dismiss(5);
        assert_eq!(toasts.items().len(), 1);
    }
}
