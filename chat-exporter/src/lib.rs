//! Chat Exporter: saves a Discord chat as a file that looks like Discord.

mod cache;
mod choice;
mod dialog;
mod discord;
mod export;
mod files;
mod media;
mod words;

use std::cell::RefCell;

use exports::sunbird::plugin::ui_handler::Event;
use sunbird::plugin::commands::{Argument, Command, Outcome, declare};
use sunbird::plugin::entities::Message;
use sunbird::plugin::types::{Icon, Place};
use sunbird::plugin::ui::{
    Action, Button, ButtonStyle, Choice as Row, Component, MenuTarget, MessageAction, Mounted, Node,
    add_menu_action, add_message_action, mount,
};
use sunbird_sdk::Slot;

use crate::choice::Settings;
use crate::words::Words as _;

#[derive(Clone, Copy, sunbird_sdk::Tag)]
pub enum Hook {
    /// The buttons that export the chat on screen.
    Here,
    Channel,
    Message,
    Command,
    /// Parts of the dialog that send nothing.
    Still,
    Dialog,
    Format,
    Span,
    Count,
    From,
    To,
    Media,
    Theme,
    Threads,
    Cancel,
    Export,
    Stop,
    Reveal,
    Again,
}

/// What the plugin holds. Dropping any of it takes it back down.
struct Held {
    buttons: Vec<(Node, Mounted)>,
    _rows: Vec<Action>,
    _command: Option<Command>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

fn button(slot: Slot) -> Option<(Node, Mounted)> {
    let button = Button {
        label: words::lang().export_chat().to_owned(),
        icon: Some(Icon::Mana("Download".to_owned())),
        style: ButtonStyle::Icon,
        active: false,
        disabled: false,
    };
    let node = Node::create(Hook::Here.into(), &Component::Button(button)).ok()?;
    let mounted = mount(slot.name(), &node).ok()?;
    Some((node, mounted))
}

fn buttons() -> Vec<(Node, Mounted)> {
    let settings = Settings::load();
    // Discord draws no toolbar over a voice channel, so its chat only has room in the message box.
    let wanted = [(settings.button, Slot::HeaderActions), (settings.in_box, Slot::ComposerActions)];
    wanted.into_iter().filter_map(|(on, slot)| on.then(|| button(slot)).flatten()).collect()
}

fn row(label: &str) -> MessageAction {
    MessageAction {
        row: Row { label: label.to_owned(), icon: Some(Icon::Mana("Download".to_owned())), danger: false },
        priority: 0,
        conditional: false,
        children: Vec::new(),
    }
}

/// Puts the buttons and menu rows up, in the user's language.
fn put_up() {
    let lang = words::lang();
    choice::define();
    // The old ones have to go first, or the command's name is still taken.
    HELD.take();
    let rows = [
        add_menu_action(Hook::Channel.into(), MenuTarget::Channel, &row(lang.export_chat())),
        add_message_action(Hook::Message.into(), &row(lang.export_from_here())),
    ];
    HELD.set(Some(Held {
        buttons: buttons(),
        _rows: rows.into_iter().flatten().collect(),
        _command: declare(Hook::Command.into(), "export", lang.command_about(), None, &[]).ok(),
    }));
}

struct ChatExporter;

#[sunbird_sdk::plugin(
    tags: Hook,
    grants: [gateway, discord_read, http, files],
    description: "Saves chats as HTML that looks exactly like Discord, or as text, JSON or CSV",
    version: "1.1.0",
    author: "talhakf",
    platform: ["windows", "linux", "macos"],
    min_sunbird: "2026.12.21.2130",
)]
impl Plugin for ChatExporter {
    async fn init() -> Result<(), String> {
        put_up();
        // The language comes from the account, which may not be signed in yet. The one from last
        // time holds until then.
        if words::refresh().await {
            put_up();
        }
        Ok(())
    }

    async fn setting_changed(key: String, _value: sunbird::plugin::settings::Value) {
        match key.as_str() {
            choice::LANGUAGE => {
                words::refresh().await;
                put_up();
            }
            choice::BUTTON | choice::BOX => HELD.with_borrow_mut(|held| {
                if let Some(held) = held {
                    held.buttons = buttons();
                }
            }),
            _ => {}
        }
    }

    async fn ui_event(tag: Hook, event: Event, place: Place) {
        if matches!(tag, Hook::Here) {
            if matches!(event, Event::Press) {
                dialog::open(place.channel, None).await;
            }
            return;
        }
        dialog::on(tag, event).await;
    }

    async fn menu_action(_tag: Hook, _child: Option<u32>, _target: MenuTarget, id: u64) {
        dialog::open(Some(id), None).await;
    }

    async fn message_action(_tag: Hook, _child: Option<u32>, message: &Message) {
        dialog::open(message.channel(), message.id()).await;
    }

    async fn command_with(_tag: Hook, _arguments: Vec<Argument>, place: Place) -> Outcome {
        dialog::open(place.channel, None).await;
        Outcome::None
    }
}
