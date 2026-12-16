use gtk4::prelude::*;

use smearor_commons_i18n::WidgetI18nExt;
use smearor_commons_i18n::WithLabelI18nExt;

use gtk4::Align;
use gtk4::Button;
use gtk4::GestureClick;
use gtk4::Image;
use gtk4::Label;
use gtk4::Orientation;
use gtk4::Widget;
use gtk4::Window;
use std::rc::Rc;
use tangibles_chess_icons::icon_names;

use crate::l10n::L10n;
use crate::labels::Labels;
use crate::ui::dual_facing_row::DualFacingRow;

/// Modal game-over notification rendered once per table edge: outcome
/// icon, result line and a confirmation button that leaves the game for
/// the setup dialog (`win.new-game`).
///
/// The backdrop covers the whole surface and swallows pointer input so
/// the covered board cannot be tapped while the result is up. Both
/// facing copies carry the same confirm action, so either player may
/// acknowledge the result.
pub struct GameResult {
    /// Overlay widget for `GameScreen::push_overlay`.
    pub widget: Widget,
}

impl GameResult {
    /// Builds the overlay; `icon_name` distinguishes decisive games
    /// (trophy) from draws (handshake). `replay` adds a second button
    /// (`win.replay`) that steps through the recorded game; `quit` is
    /// the tooltip of the application-exit button.
    pub fn new(text: &str, icon_name: &str, confirm: Labels, replay: Option<Labels>, quit: Labels, l10n: Rc<L10n>) -> Self {
        let text = text.to_string();
        let icon_name = icon_name.to_string();
        let row = DualFacingRow::new(move |_| Self::build_card(&text, &icon_name, confirm, replay, quit, &l10n));
        let widget = row.widget;
        widget.set_hexpand(true);
        widget.set_vexpand(true);
        widget.add_css_class("result-backdrop");
        widget.add_controller(GestureClick::new());
        Self { widget: widget.upcast() }
    }

    /// One facing copy of the result card.
    fn build_card(text: &str, icon_name: &str, confirm: Labels, replay: Option<Labels>, quit: Labels, l10n: &Rc<L10n>) -> Widget {
        let card = gtk4::Box::new(Orientation::Vertical, 20);
        card.set_halign(Align::Center);
        card.set_valign(Align::Center);
        card.set_vexpand(true);
        card.add_css_class("result-card");

        let icon = Image::from_icon_name(icon_name);
        icon.set_pixel_size(72);
        card.append(&icon);

        let label = Label::new(Some(text));
        label.add_css_class("result-text");
        card.append(&label);

        let buttons = gtk4::Box::new(Orientation::Horizontal, 16);
        buttons.set_halign(Align::Center);
        if let Some(replay) = replay {
            let button = Button::with_label_i18n(l10n, replay);
            button.add_css_class("pill");
            button.set_action_name(Some("win.replay"));
            button.set_size_request(280, 72);
            buttons.append(&button);
        }
        let button = Button::with_label_i18n(l10n, confirm);
        button.add_css_class("pill");
        button.add_css_class("suggested-action");
        button.set_action_name(Some("win.new-game"));
        button.set_size_request(280, 72);
        buttons.append(&button);
        // Exits the application entirely (same affordance as the setup
        // screen's quit button).
        let quit_icon = Image::from_icon_name(icon_names::TCH_X_SYMBOLIC);
        quit_icon.set_pixel_size(32);
        let quit_button = Button::new();
        quit_button.set_child(Some(&quit_icon));
        quit_button.add_css_class("pill");
        quit_button.set_tooltip_i18n(l10n, quit);
        quit_button.set_size_request(84, 84);
        quit_button.connect_clicked(|button| {
            if let Some(window) = button.root().and_then(|root| root.downcast::<Window>().ok()) {
                window.close();
            }
        });
        buttons.append(&quit_button);
        card.append(&buttons);

        card.upcast()
    }
}
