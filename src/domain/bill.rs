use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillItem {
    /// Template the values were copied from; `None` if it was deleted or none
    /// was chosen. The item's own values are what counts.
    pub item_template_id: Option<u64>,
    pub item_type: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub unit: String,
    pub note: String,
}

impl BillItem {
    pub fn total(&self) -> f64 {
        self.quantity * self.unit_price
    }
}

impl Default for BillItem {
    fn default() -> Self {
        Self {
            item_template_id: None,
            item_type: String::new(),
            quantity: 1.0,
            unit_price: 0.0,
            unit: String::new(),
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bill {
    pub id: u64,
    pub client_id: u64,
    pub date: DateTime<Local>,
    pub due_date: DateTime<Local>,
    pub items: Vec<BillItem>,
    pub reference: String,
    pub iban: String,
    pub notes: String,
    pub status: BillStatus,
    #[serde(skip)]
    pub pdf_data: Option<Vec<u8>>,
    pub pdf_created_at: Option<DateTime<Local>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BillStatus {
    Draft,
    Sent,
    Paid,
    Overdue,
    /// An issued bill that was voided. Kept with its PDF; final.
    Cancelled,
}

impl BillStatus {
    /// Whether a bill may change from `self` to `next` (see spec `bill-lifecycle`):
    /// Draft -> Sent; any change among Sent, Paid and Overdue; those three ->
    /// Cancelled. Nothing goes back to Draft and nothing leaves Cancelled.
    pub fn can_change_to(self, next: BillStatus) -> bool {
        use BillStatus::*;
        match (self, next) {
            (Draft, Sent) => true,
            (Sent | Paid | Overdue, Sent | Paid | Overdue | Cancelled) => self != next,
            _ => false,
        }
    }

    /// The statuses a bill in this status can change to, in display order.
    pub fn next_choices(self) -> Vec<BillStatus> {
        use BillStatus::*;
        [Draft, Sent, Paid, Overdue, Cancelled]
            .into_iter()
            .filter(|next| self.can_change_to(*next))
            .collect()
    }
}

impl std::fmt::Display for BillStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BillStatus::Draft => write!(f, "Draft"),
            BillStatus::Sent => write!(f, "Sent"),
            BillStatus::Paid => write!(f, "Paid"),
            BillStatus::Overdue => write!(f, "Overdue"),
            BillStatus::Cancelled => write!(f, "Cancelled"),
        }
    }
}

impl Bill {
    /// Sent, Paid, Overdue and Cancelled bills can no longer be edited,
    /// regenerated or deleted.
    pub fn is_locked(&self) -> bool {
        self.status != BillStatus::Draft
    }

    /// A new, unsaved Draft pre-filled from this bill: same client, items, IBAN
    /// and notes; dated `today` with the same payment term. Gets its own id and
    /// reference when saved.
    pub fn duplicate(&self, today: DateTime<Local>) -> Bill {
        // Calendar days, not a duration: a term crossing a daylight saving
        // change would otherwise shift the due date by an hour (to the day before).
        let term_days = (self.due_date.date_naive() - self.date.date_naive()).num_days();
        let due_date = if term_days >= 0 {
            today.checked_add_days(chrono::Days::new(term_days as u64))
        } else {
            today.checked_sub_days(chrono::Days::new(term_days.unsigned_abs()))
        }
        .unwrap_or(today);
        Bill {
            id: 0,
            client_id: self.client_id,
            date: today,
            due_date,
            items: self.items.clone(),
            reference: String::new(),
            iban: self.iban.clone(),
            notes: self.notes.clone(),
            status: BillStatus::Draft,
            pdf_data: None,
            pdf_created_at: None,
        }
    }

    /// The bill without items for which no template was ever chosen (empty type).
    pub fn without_blank_items(mut self) -> Self {
        self.items.retain(|item| !item.item_type.is_empty());
        self
    }

    pub fn total(&self) -> f64 {
        self.items.iter().map(|item| item.total()).sum()
    }
}

impl Default for Bill {
    fn default() -> Self {
        let now = Local::now();
        let due_date = now + chrono::Duration::days(30);

        Self {
            id: 0,
            client_id: 0,
            date: now,
            due_date,
            items: vec![BillItem::default()],
            reference: String::new(),
            iban: String::new(),
            notes: String::new(),
            status: BillStatus::Draft,
            pdf_data: None,
            pdf_created_at: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use BillStatus::*;

    const ALL: [BillStatus; 5] = [Draft, Sent, Paid, Overdue, Cancelled];

    #[test]
    fn allowed_status_changes() {
        let allowed = [
            (Draft, Sent),
            (Sent, Paid), (Sent, Overdue), (Sent, Cancelled),
            (Paid, Sent), (Paid, Overdue), (Paid, Cancelled),
            (Overdue, Sent), (Overdue, Paid), (Overdue, Cancelled),
        ];
        for from in ALL {
            for to in ALL {
                assert_eq!(
                    from.can_change_to(to),
                    allowed.contains(&(from, to)),
                    "{from} -> {to}"
                );
            }
        }
    }

    #[test]
    fn nothing_reaches_draft_or_leaves_cancelled() {
        for from in ALL {
            assert!(!from.can_change_to(Draft), "{from} -> Draft");
        }
        assert!(Cancelled.next_choices().is_empty());
    }

    #[test]
    fn next_choices() {
        assert_eq!(Draft.next_choices(), vec![Sent]);
        assert_eq!(Sent.next_choices(), vec![Paid, Overdue, Cancelled]);
        assert_eq!(Paid.next_choices(), vec![Sent, Overdue, Cancelled]);
    }

    #[test]
    fn blank_items_are_dropped_but_orphaned_items_kept() {
        let orphaned = BillItem {
            item_template_id: None,
            item_type: "(deleted template)".to_string(),
            ..BillItem::default()
        };
        let from_template = BillItem {
            item_template_id: Some(3),
            item_type: "Beratung".to_string(),
            ..BillItem::default()
        };
        let bill = Bill {
            items: vec![BillItem::default(), orphaned, from_template],
            ..Bill::default()
        }
        .without_blank_items();
        let types: Vec<&str> = bill.items.iter().map(|i| i.item_type.as_str()).collect();
        assert_eq!(types, ["(deleted template)", "Beratung"]);
    }

    fn local(date: &str) -> DateTime<Local> {
        chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
    }

    #[test]
    fn duplicate_keeps_content_and_payment_term() {
        let original = Bill {
            id: 7,
            client_id: 3,
            date: local("2026-11-01"),
            due_date: local("2026-12-01"),
            items: vec![
                BillItem { item_template_id: Some(1), item_type: "Beratung".into(), quantity: 2.0, unit_price: 150.0, unit: "h".into(), note: "Workshop".into() },
                BillItem { item_template_id: None, item_type: "Spesen".into(), quantity: 1.0, unit_price: 40.0, unit: String::new(), note: String::new() },
            ],
            reference: "RF18...".into(),
            iban: "CH93 0076 2011 6238 5295 7".into(),
            notes: "Danke".into(),
            status: Sent,
            pdf_data: Some(vec![1, 2, 3]),
            pdf_created_at: Some(local("2026-11-01")),
        };

        let copy = original.duplicate(local("2026-12-11"));
        assert_eq!(copy.id, 0);
        assert_eq!(copy.client_id, 3);
        assert_eq!(copy.date.date_naive(), local("2026-12-11").date_naive());
        assert_eq!(copy.due_date.date_naive(), local("2027-01-10").date_naive());
        assert_eq!(copy.items.len(), 2);
        assert_eq!(copy.items[0].item_type, "Beratung");
        assert_eq!(copy.items[1].unit_price, 40.0);
        assert!(copy.reference.is_empty());
        assert_eq!(copy.iban, original.iban);
        assert_eq!(copy.notes, "Danke");
        assert_eq!(copy.status, Draft);
        assert!(copy.pdf_data.is_none() && copy.pdf_created_at.is_none());
        assert_eq!(copy.total(), original.total());
    }

    #[test]
    fn duplicate_term_is_counted_in_calendar_days() {
        // 2026-03-01 -> 2026-04-01 spans the switch to summer time (Europe).
        let original = Bill { date: local("2026-03-01"), due_date: local("2026-04-01"), ..Bill::default() };
        let copy = original.duplicate(local("2026-12-11"));
        assert_eq!(copy.due_date.date_naive(), local("2027-01-11").date_naive());
    }

    #[test]
    fn only_draft_is_unlocked() {
        for status in ALL {
            let bill = Bill { status, ..Bill::default() };
            assert_eq!(bill.is_locked(), status != Draft);
        }
    }
}
