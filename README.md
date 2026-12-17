# Cyclops for Wings

Adds a clock button to the Wings title bar that opens Cyclops in the right sidebar. Start and stop timers, resume, edit and delete entries and running timers, and see each day's and week's totals. While a timer runs, the button shows how long.

The sidebar starts with your account's menu (Open Cyclops, Sign out) and a Refresh button, then the running timers on a green card, one row each with Stop, edit and delete, and the time counting up. Under them is one form for new time: Timer starts a timer, Manual adds an entry on a day you pick with the day arrows (today by default) from a start to an end time, and an end at or before the start ends the next day. Editing an entry or a timer has the same day arrows, so an entry can be moved to another day. A notice says where it went.

Point at the clock button, or tab to it, and a popover shows today: its total, running timers with Stop, the same Timer and Manual form, and today's entries to resume, edit or delete. Open in the sidebar, or a click on the button, opens the sidebar for other days and weeks.

The arrows above the entries move a week back or forward, and each day's button shows that day's hours and total. Today brings you back (it shows when you are on another day). Day lists one day; Week lists every day of the week, newest first, with its entries and total, like the Cyclops web app. A day with nothing logged has a button that opens the form on that day. This week reloads every minute while Wings is in front, when you come back to Wings, and when the sidebar or popover is shown again. Refresh, in both, reloads at once, for a timer or entry changed in the Cyclops web app or another app. An earlier week loads once, when you first go to it.

## Connect

The sidebar asks for a personal API token. Make one in Cyclops under Settings, API tokens (the sidebar has a button that opens it), and paste it in. Wings keeps it in your keychain and adds it to requests itself, so the plugin's code never holds it. Sign out removes it from this Mac. Revoke it in Cyclops Settings to stop it working anywhere.

## Claude

With Wings connected to Claude Code (Plugins, Claude Code, Connect), Claude gets these tools. They use the same token, so connect the sidebar first.

- `cyclops__list_projects`: projects with their ids and clients.
- `cyclops__running_timers`: your running timers.
- `cyclops__start_timer` and `cyclops__stop_timer`: start a timer on a project, and stop one.
- `cyclops__list_entries`: your entries between two days, today by default, with their ids.
- `cyclops__update_entry`: change an entry's task, project, start or end. Ending a running timer stops it.
- `cyclops__delete_entry`: delete an entry, or a running timer without saving it. This can't be undone.

## Install

The plugin is written in Rust, with the Rust SDK in the Wings repo (`packages/plugin-rs`), and needs Wings 0.2.227 or later. `rust/` builds its title bar button and tools, its sidebar and its popover to WebAssembly, one module each, and there is no JavaScript in it. The tools Claude gets are listed twice, in `wings-plugin.json` (`contributes.mcpTools`) and in `rust/src/main_frame.rs`: change both together. The repo holds only source. Build the package:

```sh
rustup target add wasm32-unknown-unknown   # once
sh rust/build.sh                           # builds the three modules into dist/native/ and writes cyclops.wings-plugin
```

Drop `cyclops.wings-plugin` on the Wings window, or pick it under Plugins, Choose a file, then turn it on in Plugins.

## Release

Bump `version` in `wings-plugin.json`, commit, and push a matching tag like `v0.3.0`. The workflow builds the modules, packs them, and attaches `cyclops.wings-plugin` to a GitHub release.
