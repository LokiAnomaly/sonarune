//! The popup menu and the dialog. One of each, filled in by whoever opens it,
//! with what happens next kept as a closure.

use std::rc::Rc;

use slint::Model;

use crate::i18n::t;
use crate::ui::Ui;
use crate::{Dialog, FormRow, MenuEntry};

pub type MenuHandler = Rc<dyn Fn(&Ui, &str)>;
pub type DialogHandler = Box<dyn FnOnce(&Ui, Vec<FormRow>)>;

/// A menu line; `label` is shown as it is.
pub fn entry(id: impl Into<String>, label: impl Into<String>) -> MenuEntry {
    MenuEntry {
        id: id.into().into(),
        label: label.into().into(),
        enabled: true,
        separator: false,
    }
}

/// A menu line with a translated label.
pub fn item(id: &str, key: &str) -> MenuEntry {
    entry(id, t(key))
}

pub fn separated(mut entry: MenuEntry) -> MenuEntry {
    entry.separator = true;
    entry
}

pub fn text_row(key: &str, label: String, value: String) -> FormRow {
    FormRow {
        key: key.into(),
        kind: "text".into(),
        label: label.into(),
        value: value.into(),
        ..FormRow::default()
    }
}

pub fn info_row(label: String, value: String) -> FormRow {
    FormRow {
        kind: "info".into(),
        label: label.into(),
        value: value.into(),
        ..FormRow::default()
    }
}

pub fn toggle_row(key: &str, label: String, on: bool) -> FormRow {
    FormRow {
        key: key.into(),
        kind: "toggle".into(),
        label: label.into(),
        on,
        ..FormRow::default()
    }
}

pub fn choice_row(key: &str, label: String, options: Vec<String>, index: usize) -> FormRow {
    let options: Vec<slint::SharedString> = options.into_iter().map(Into::into).collect();
    FormRow {
        key: key.into(),
        kind: "choice".into(),
        label: label.into(),
        options: slint::ModelRc::new(slint::VecModel::from(options)),
        index: index as i32,
        ..FormRow::default()
    }
}

/// A menu line that can carry a check mark.
pub fn checked(id: impl Into<String>, label: impl Into<String>, on: bool) -> MenuEntry {
    let label: String = label.into();
    let mark = if on { "✓ " } else { "    " };
    entry(id, format!("{mark}{label}"))
}

/// The row a dialog came back with under this key.
pub fn answer<'a>(rows: &'a [FormRow], key: &str) -> Option<&'a FormRow> {
    rows.iter().find(|row| row.key == key)
}

impl Ui {
    pub fn popup(
        &self,
        x: f32,
        y: f32,
        entries: Vec<MenuEntry>,
        handler: impl Fn(&Ui, &str) + 'static,
    ) {
        if entries.is_empty() {
            return;
        }
        *self.menu_handler.borrow_mut() = Some(Rc::new(handler));
        *self.menu_at.borrow_mut() = (x, y);
        self.menu_entries.set_vec(entries);
        let window = self.window();
        window.set_menu_x(x);
        window.set_menu_y(y);
        window.set_menu_open(true);
    }

    /// Where the last menu opened, for one that follows it.
    pub fn menu_point(&self) -> (f32, f32) {
        *self.menu_at.borrow()
    }

    /// Drop an open menu or dialog without acting on it.
    pub fn close_overlays(&self) {
        self.menu_handler.borrow_mut().take();
        self.window().set_menu_open(false);
        self.dialog_done(false);
    }

    pub fn menu_chosen(&self, id: &str) {
        self.window().set_menu_open(false);
        // Taken first: the handler may open the next menu.
        let handler = self.menu_handler.borrow_mut().take();
        if let Some(handler) = handler {
            handler(self, id);
        }
    }

    fn open_dialog(
        &self,
        dialog: Dialog,
        rows: Vec<FormRow>,
        handler: impl FnOnce(&Ui, Vec<FormRow>) + 'static,
    ) {
        *self.dialog_handler.borrow_mut() = Some(Box::new(handler));
        self.dialog_rows.set_vec(rows);
        self.window().set_dialog(dialog);
    }

    /// A dialog with fields; `done` gets them back when confirmed.
    pub fn form(
        &self,
        title: String,
        message: String,
        confirm: String,
        rows: Vec<FormRow>,
        done: impl FnOnce(&Ui, Vec<FormRow>) + 'static,
    ) {
        self.dialog(title, message, confirm, false, rows, done);
    }

    /// A form whose confirmation destroys something.
    pub fn danger_form(
        &self,
        title: String,
        message: String,
        confirm: String,
        rows: Vec<FormRow>,
        done: impl FnOnce(&Ui, Vec<FormRow>) + 'static,
    ) {
        self.dialog(title, message, confirm, true, rows, done);
    }

    fn dialog(
        &self,
        title: String,
        message: String,
        confirm: String,
        danger: bool,
        rows: Vec<FormRow>,
        done: impl FnOnce(&Ui, Vec<FormRow>) + 'static,
    ) {
        let dialog = Dialog {
            open: true,
            title: title.into(),
            message: message.into(),
            confirm: confirm.into(),
            danger,
        };
        self.open_dialog(dialog, rows, done);
    }

    /// Ask for one line of text; an empty answer does nothing.
    pub fn prompt(
        &self,
        title: String,
        initial: String,
        confirm: String,
        done: impl FnOnce(&Ui, String) + 'static,
    ) {
        let row = text_row("text", String::new(), initial);
        self.form(title, String::new(), confirm, vec![row], |ui, rows| {
            let text = answer(&rows, "text").map(|r| r.value.trim().to_string());
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                done(ui, text);
            }
        });
    }

    pub fn confirm(
        &self,
        title: String,
        message: String,
        confirm: String,
        done: impl FnOnce(&Ui) + 'static,
    ) {
        self.form(title, message, confirm, Vec::new(), |ui, _| done(ui));
    }

    /// Something to read.
    pub fn inform(&self, title: String, message: String, rows: Vec<FormRow>) {
        self.form(title, message, String::new(), rows, |_, _| {});
    }

    pub fn dialog_change(&self, row: usize, change: impl FnOnce(&mut FormRow)) {
        if let Some(mut data) = self.dialog_rows.row_data(row) {
            change(&mut data);
            // Kept without a model notification: the field already shows it.
            self.dialog_rows.set_row_data(row, data);
        }
    }

    pub fn dialog_done(&self, accepted: bool) {
        let handler = self.dialog_handler.borrow_mut().take();
        let rows: Vec<FormRow> = self.dialog_rows.iter().collect();
        self.window().set_dialog(Dialog::default());
        self.dialog_rows.set_vec(Vec::new());
        // A field that had the focus is gone with the dialog; without this no
        // key would arrive until the next click into a field.
        self.window().invoke_grab_keys();
        if let Some(handler) = handler.filter(|_| accepted) {
            handler(self, rows);
        }
    }
}
