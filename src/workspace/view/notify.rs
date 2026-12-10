//! Success messages as OS notifications, with an in-app toast as fallback.

use super::toast::Toasts;

const APP_NAME: &str = "Bill Manager";

/// Sends a desktop notification. A trait so tests can replace the OS.
pub trait Notifier {
    fn notify(&self, summary: &str, body: &str) -> Result<(), String>;
}

/// Notifications through the operating system (D-Bus on Linux).
pub struct OsNotifier;

impl Notifier for OsNotifier {
    fn notify(&self, summary: &str, body: &str) -> Result<(), String> {
        notify_rust::Notification::new()
            .appname(APP_NAME)
            .summary(summary)
            .body(body)
            .show()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// Reports a success as an OS notification, or as an info toast if the
/// notification cannot be sent.
pub fn success(notifier: &dyn Notifier, toasts: &mut Toasts, summary: &str, body: &str) {
    if notifier.notify(summary, body).is_err() {
        let text = if body.is_empty() {
            summary.to_string()
        } else {
            format!("{summary}: {body}")
        };
        toasts.push_info(text);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::workspace::view::toast::ToastKind;
    use std::cell::RefCell;

    /// Always fails, like a system without notification service.
    pub(crate) struct FailingNotifier;

    impl Notifier for FailingNotifier {
        fn notify(&self, _: &str, _: &str) -> Result<(), String> {
            Err("no notification service".to_string())
        }
    }

    /// Succeeds and remembers what was sent.
    #[derive(Default)]
    pub(crate) struct RecordingNotifier {
        pub sent: RefCell<Vec<(String, String)>>,
    }

    impl Notifier for RecordingNotifier {
        fn notify(&self, summary: &str, body: &str) -> Result<(), String> {
            self.sent.borrow_mut().push((summary.to_string(), body.to_string()));
            Ok(())
        }
    }

    #[test]
    fn success_is_sent_as_notification() {
        let notifier = RecordingNotifier::default();
        let mut toasts = Toasts::default();
        success(&notifier, &mut toasts, "PDF saved", "/tmp/invoice.pdf");
        assert_eq!(
            notifier.sent.borrow().as_slice(),
            &[("PDF saved".to_string(), "/tmp/invoice.pdf".to_string())]
        );
        assert!(toasts.items().is_empty());
    }

    #[test]
    fn failed_notification_falls_back_to_info_toast() {
        let mut toasts = Toasts::default();
        success(&FailingNotifier, &mut toasts, "PDF saved", "/tmp/invoice.pdf");
        assert_eq!(toasts.items().len(), 1);
        assert_eq!(toasts.items()[0].kind, ToastKind::Info);
        assert_eq!(toasts.items()[0].text, "PDF saved: /tmp/invoice.pdf");
    }
}
