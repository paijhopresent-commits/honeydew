//! The add-channel popup's contents, opened from the playlist `+`.

use crate::plugins::{self, PluginKind};
use crate::song::plugin::intern;
use crate::song::{ChannelKind, SynthKind};
use crate::ui::popup::PopupItem;

/// What the add-channel popup creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddChannelPick {
    Kind(ChannelKind),
    /// An installed instrument plugin's `format:id` UID.
    Plugin(&'static str),
    /// Vexora: a SoundFont Player channel on GeneralUser GS; the General MIDI program it starts on.
    FoxRompler(u16),
    /// Vexora: shows or hides the dancing fox ([`crate::ui::fox_dance`]).
    FoxDance,
}

/// Channel and synth kinds, followed by installed instrument plugins.
/// No `dot` flags: content tracking is out of scope.
pub fn add_channel_menu() -> Vec<PopupItem<AddChannelPick>> {
    let column = |col: usize, header: &'static str, kinds: &[ChannelKind]| {
        let items = kinds
            .iter()
            .enumerate()
            .map(|(i, &kind)| PopupItem::new(AddChannelPick::Kind(kind), col, i + 1, kind.label()));
        std::iter::once(PopupItem::header(col, 0, header))
            .chain(items)
            .collect::<Vec<_>>()
    };
    // Vexora: SoundFont Player is left out of this menu (Vexora Fox Rompler makes the same channel); the engine and
    // the module list keep it, so older songs still open.
    let synths: Vec<ChannelKind> = (SynthKind::ALL.into_iter())
        .map(ChannelKind::Synth)
        .filter(|&k| k != ChannelKind::Synth(SynthKind::SoundFontPlayer))
        .collect();
    let mut items = [
        column(0, "Channel:", &ChannelKind::ADDABLE),
        column(1, "Synth:", &synths),
    ]
    .concat();
    // Vexora: rompler presets in their own column.
    items.push(PopupItem::header(3, 0, "Vexora Fox:"));
    let fox = [
        ("Fox Piano", 0),
        ("Fox Lead", 81),
        ("Fox Pad", 89),
        ("Fox Bass", 38),
        ("Fox Pluck", 45),
        ("Fox Strings", 48),
        ("Fox Brass", 61),
        ("Fox Guitar", 25),
    ];
    for (row, &(label, program)) in fox.iter().enumerate() {
        items.push(PopupItem::new(AddChannelPick::FoxRompler(program), 3, row + 1, label));
    }
    items.push(PopupItem::new(AddChannelPick::FoxDance, 3, fox.len() + 1, "Fox Dance"));
    items.push(PopupItem::header(2, 0, "Plugins:"));
    let bundled = (plugins::builtin::all().iter())
        .filter(|p| p.instrument())
        .map(|p| (p.uid.to_owned(), p.name.to_owned(), "CLAP"));
    let installed = plugins::available()
        .into_iter()
        .filter(|p| p.kind == PluginKind::Instrument)
        .map(|p| (p.uid, p.name, p.format));
    items.extend(
        bundled
            .chain(installed)
            .enumerate()
            .map(|(row, (uid, name, format))| {
                PopupItem::new(
                    AddChannelPick::Plugin(intern(&uid)),
                    2,
                    row + 1,
                    format!("{name} ({format})"),
                )
            }),
    );
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_the_spec_table() {
        let menu = add_channel_menu();
        let cells = |headers: bool| -> Vec<(usize, usize, &str)> {
            let mut v: Vec<_> = menu
                .iter()
                .filter(|i| i.is_header() == headers)
                .map(|i| (i.col, i.row, &*i.label))
                .collect();
            v.sort();
            v
        };
        assert_eq!(
            cells(true),
            [(0, 0, "Channel:"), (1, 0, "Synth:"), (2, 0, "Plugins:")]
        );
        assert_eq!(
            cells(false)
                .into_iter()
                .filter(|(col, _, _)| *col < 2)
                .collect::<Vec<_>>(),
            [
                (0, 1, "Drums"),
                (0, 2, "Instrument"),
                (0, 3, "Audio Clip"),
                (0, 4, "Effect Track (AUX)"),
                (0, 5, "Audio Record"),
                (0, 6, "Rack"),
                (1, 1, "MiniSynth"),
                (1, 2, "DW Sampler"),
                (1, 3, "GMSynth"),
                (1, 4, "Transistor Bass"),
                (1, 5, "SuperSaw"),
                (1, 6, "Slicer"),
                (1, 7, "3x Osc"),
                (1, 8, "SoundFont Player"),
                (1, 9, "Vexora Fox Rompler"),
            ]
        );
    }

    #[test]
    fn items_return_their_kind_and_set_no_flags() {
        for item in add_channel_menu() {
            assert!(
                !item.disabled && !item.dot && !item.keep_open,
                "{}",
                item.label
            );
            if let Some(AddChannelPick::Kind(kind)) = item.id {
                assert_eq!(kind.label(), item.label);
            }
        }
        let synth = |label| {
            add_channel_menu()
                .into_iter()
                .find(|i| i.label == label)
                .and_then(|i| i.id)
        };
        assert_eq!(
            synth("3x Osc"),
            Some(AddChannelPick::Kind(ChannelKind::Synth(
                SynthKind::ThreeXOsc
            )))
        );
        assert_eq!(synth("Rack"), Some(AddChannelPick::Kind(ChannelKind::Rack)));
    }

    #[test]
    fn installed_instrument_plugins_have_selectable_rows() {
        let menu = add_channel_menu();
        assert!(menu.iter().any(|item| matches!(item.id,
            Some(AddChannelPick::Plugin(uid)) if uid == crate::plugins::builtin::named("Lemon Trio").uid)));
        assert!(
            menu.iter()
                .filter(|item| item.col == 2 && !item.is_header())
                .all(|item| matches!(item.id, Some(AddChannelPick::Plugin(_))))
        );
    }
}
