//! The sidebar and the popover, built from the state.

use crate::{
    Draft, Entry, Phase, State, WEB, add_entry, adding_day, close_confirm, close_edit, connect, dates, delete, edit_hint, open_confirm, open_edit, reload,
    resume, save, selected_day, shift_adding_day, shift_draft_day, show, shown_week, sign_out, span_hint, start_timer, stop, suggest, with,
};
use dates::{Style, add_days, clock_time, day_label, duration, minutes_on, running_minutes, today, week_range, week_start};
use serde_json::json;
use std::rc::Rc;
use wings_plugin::{
    host,
    ui::{
        Choice, Combobox, Node, avatar, by_width, button, card, chips, combobox, icon, icon_button, icons, list, list_item, menu, muted,
        row, rows_card, spinner, stack, text, text_input, toast,
    },
};

/// A filled square or triangle, as Stop and Start draw them.
fn solid(shapes: serde_json::Value) -> Node {
    Node::new("Svg").prop("viewBox", "0 0 24 24").prop("size", 10).prop("fill", "currentColor").prop("stroke", "none").prop("shapes", shapes)
}
fn square() -> Node {
    solid(json!([["rect", { "x": 4, "y": 4, "width": 16, "height": 16, "rx": 3 }]]))
}
fn triangle() -> Node {
    solid(json!([["path", { "d": "M6 3.5v17l14-8.5z" }]])).prop("tone", "muted")
}

fn small(label: &str, variant: &str, busy: bool, on_click: impl Fn() + 'static) -> Node {
    button(label, variant, busy, on_click).prop("size", "sm")
}

fn loading(what: &str) -> Node {
    row().child(spinner().prop("size", "large")).text(what)
}

/// A day as the list heads it: Today, Yesterday or like "Wed 16 Dec".
fn day_title(day: &str) -> String {
    let now = today();
    if day == now {
        "Today".into()
    } else if day == add_days(&now, -1) {
        "Yesterday".into()
    } else {
        crate::day_text(day)
    }
}

/// The date beside a relative name, and nothing beside a date.
fn day_sub(day: &str) -> Option<String> {
    (day_title(day) != crate::day_text(day)).then(|| crate::day_text(day))
}

pub fn page(s: &State) -> Vec<Node> {
    let mut page = Vec::new();
    match s.phase {
        Phase::Loading => page.push(loading("Loading Cyclops…").key("loading")),
        Phase::Connect => page.push(connect_form(s).key("connect")),
        Phase::Ready => {
            page.push(header(s).key("head"));
            if !s.timers.is_empty() {
                page.push(timers(s).key("timers"));
            }
            page.push(composer(s, true).key("composer"));
            page.extend(notice(s).map(|node| node.key("notice")));
            page.push(week(s).key("week"));
            page.push(entries(s).key("entries"));
        }
    }
    if let Some(error) = &s.error {
        page.push(text(error.clone()).key("error").prop("tone", "danger").prop("size", "small"));
    }
    page
}

/// What the last action did, floated as a toast that is closed with its button or by the next action.
fn notice(s: &State) -> Option<Node> {
    s.notice.as_ref().map(|message| toast("info", message.clone(), || with(|s| s.notice = None)))
}

/// The account's menu, and Refresh.
fn header(s: &State) -> Node {
    let name = if s.name.is_empty() { "Account".to_owned() } else { s.name.clone() };
    let trigger = Node::new("Button")
        .prop("variant", "ghost")
        .prop("size", "sm")
        .prop("label", format!("Account: {name}"))
        .child(avatar(&name, false))
        .child(muted(name.clone()).prop("size", "small").prop("truncate", true))
        .child(icon(24, 2.0, &icons::CHEVRON_DOWN).prop("size", 12));
    let open = Node::new("Button").prop("variant", "ghost").on("onClick", |_| host::open_url(WEB)).child(icon(24, 2.0, &icons::EXTERNAL_LINK).prop("size", 13)).text("Open Cyclops");
    let out = Node::new("Button").prop("variant", "destructive").on("onClick", |_| sign_out()).text("Sign out");
    row()
        .child(menu(trigger, [open, out], false))
        .child(Node::new("Text").prop("grow", true))
        .child(refresh(s))
}

fn refresh(s: &State) -> Node {
    let busy = s.busy.contains("refresh");
    icon_button("Refresh", &icons::REFRESH_CW, reload).disabled(busy)
}

fn connect_form(s: &State) -> Node {
    let busy = s.busy.contains("connect");
    card()
        .child(text("Connect Cyclops").prop("weight", "strong"))
        .child(muted("Make a personal API token in Cyclops Settings, then paste it here. Wings keeps it in your keychain."))
        .child(button("Open Cyclops Settings", "ghost", false, || host::open_url(&format!("{WEB}/settings"))))
        .child(
            text_input("API token", &s.token, |token| with(|s| s.token = token))
                .prop("type", "password")
                .prop("placeholder", "cyc_…")
                .on("onKeyDown", |event| {
                    if event["key"] == "Enter" {
                        connect();
                    }
                }),
        )
        .child(button(if busy { "Connecting…" } else { "Connect" }, "default", busy, connect))
}

fn project_name(s: &State, id: &str) -> String {
    s.projects.iter().find(|p| p.id == id).map_or_else(|| "Unknown project".into(), |p| format!("{} · {}", p.client_name, p.name))
}

fn project_line(s: &State, id: &str) -> Node {
    muted(project_name(s, id)).prop("size", "small").prop("truncate", true)
}

/// Asks before deleting, in place of the row's buttons.
fn confirm(s: &State, id: &str, question: &str, keep: &str) -> Node {
    let busy = s.busy.contains(&format!("delete:{id}"));
    let id = id.to_owned();
    row()
        .child(text(question).prop("grow", true))
        .child(small(if busy { "Deleting…" } else { "Delete" }, "destructive", busy, move || delete(id.clone())))
        .child(small(keep, "ghost", false, close_confirm))
}

fn task_name(task: &Option<String>) -> String {
    task.clone().filter(|task| !task.is_empty()).unwrap_or_else(|| "No description".into())
}

/// The running timers: a row each in one card, tinted green while they run.
fn timers(s: &State) -> Node {
    rows_card(s.timers.iter().map(|timer| timer_row(s, timer).key(format!("timer-{}", timer.id)))).prop("tone", "success")
}

fn timer_row(s: &State, timer: &Entry) -> Node {
    if s.editing.as_ref().is_some_and(|draft| draft.id == timer.id) {
        return edit_form(s, timer);
    }
    if s.confirming.as_deref() == Some(&timer.id) {
        return confirm(s, &timer.id, "Delete this timer? Its time won't be saved.", "Keep running");
    }
    let busy = s.busy.contains(&format!("stop:{}", timer.id));
    let name = timer.task.as_deref().filter(|task| !task.is_empty()).map_or_else(|| "timer".to_owned(), |task| format!("{task} timer"));
    let (edited, deleted, stopped) = (timer.clone(), timer.id.clone(), timer.id.clone());
    // The task and its clock over the project and its buttons, so the task keeps the room.
    stack()
        .prop("gap", "none")
        .child(
            row()
                .prop("gap", "s")
                .child(text(task_name(&timer.task)).prop("weight", "strong").prop("truncate", true).prop("grow", true))
                // The app counts the time itself, so the page isn't built again each second.
                .child(Node::new("Text").prop("weight", "strong").prop("mono", true).prop("since", dates::parse(&timer.started_at)).text(""))
                .child(
                    Node::new("Button")
                        .prop("variant", "destructive")
                        .prop("size", "sm")
                        .prop("label", format!("Stop {name}"))
                        .disabled(busy)
                        .on("onClick", move |_| stop(&stopped))
                        .child(square())
                        .text(if busy { "Stopping…" } else { "Stop" }),
                ),
        )
        .child(
            row()
                .prop("gap", "xs")
                .child(project_line(s, &timer.project_id).prop("grow", true))
                .child(icon_button(&format!("Edit {name}"), &icons::PENCIL, move || open_edit(&edited)).size("icon-xs"))
                .child(icon_button(&format!("Delete {name}"), &icons::TRASH, move || open_confirm(deleted.clone())).size("icon-xs")),
        )
}

/// A task field suggesting recent tasks, the project's own first.
fn task_box(s: &State, label: &'static str, placeholder: &'static str, value: &str, project_id: &str, auto_focus: bool, on_text: impl Fn(String) + 'static) -> Node {
    let on_text = Rc::new(on_text);
    let picked = on_text.clone();
    combobox(
        Combobox {
            label,
            placeholder,
            value: value.to_owned(),
            query: None,
            options: suggest(s, value, project_id).into_iter().map(|task| Choice { value: task.clone(), label: task, detail: None }).collect(),
            empty: if value.trim().is_empty() { "No recent tasks yet." } else { "No matching tasks." },
            auto_focus,
        },
        move |text| on_text(text.unwrap_or_default()),
        move |task| picked(task.to_owned()),
    )
}

/// A field that finds a project by its name or client. `name` tells its search from the other picker's.
fn project_box(s: &State, name: &'static str, value: &str, on_pick: impl Fn(String) + 'static) -> Node {
    combobox(
        Combobox {
            label: "Project",
            placeholder: "Find a project or client",
            value: s.projects.iter().find(|p| p.id == value).map(|p| format!("{} · {}", p.name, p.client_name)).unwrap_or_default(),
            query: Some(s.searches.get(name).cloned()),
            options: s.projects.iter().map(|p| Choice { value: p.id.clone(), label: p.name.clone(), detail: Some(p.client_name.clone()) }).collect(),
            empty: "No matching projects.",
            auto_focus: false,
        },
        move |search| {
            with(|s| match search {
                Some(search) => s.searches.insert(name, search),
                None => s.searches.remove(name),
            });
        },
        move |id| {
            with(|s| s.searches.remove(name));
            on_pick(id.to_owned());
        },
    )
}

/// A field's name before its control, in a column of one width so the controls line up.
fn labelled(name: &str, control: Node) -> Node {
    row().prop("gap", "s").child(stack().prop("width", 44).child(muted(name).prop("size", "small"))).child(control)
}

/// The day with a button each side to move it, and under it what it is: Today, Yesterday, or from where it was moved.
fn day_row(day: &str, was: Option<&str>, shift: fn(i64)) -> Node {
    let relative = match was.filter(|was| *was != day) {
        Some(was) => text(format!("was {}", day_label(was, Some(Style::Short), None, false))).prop("tone", "info").prop("size", "small"),
        None => muted(day_title(day).replace(&crate::day_text(day), "")).prop("size", "small"),
    };
    labelled(
        "Day",
        row()
            .prop("gap", "xs")
            .child(icon_button("Day before", &icons::CHEVRON_LEFT, move || shift(-1)))
            .child(stack().prop("width", 84).child(row().prop("justify", "center").child(text(crate::day_text(day)).prop("weight", "medium"))))
            .child(icon_button("Day after", &icons::CHEVRON_RIGHT, move || shift(1)).disabled(day >= today().as_str()))
            .child(relative),
    )
}

/// Start, and with an end after a dash, as times.
fn time_row(first: &'static str, start: &str, end: Option<&str>, on_start: impl Fn(String) + 'static, on_end: impl Fn(String) + 'static) -> Node {
    let mut controls = row().prop("gap", "s").child(stack().prop("width", 92).child(text_input(first, start, on_start).prop("type", "time")));
    if let Some(end) = end {
        controls = controls.child(muted("–")).child(stack().prop("width", 92).child(text_input("End", end, on_end).prop("type", "time")));
    }
    labelled(if end.is_some() { "Time" } else { "Started" }, controls)
}

fn draft(change: impl FnOnce(&mut Draft)) {
    with(|s| {
        if let Some(draft) = &mut s.editing {
            change(draft);
        }
    });
}

/// The hint, Cancel and Save: one row when the hint is short, else the hint on a line of its own.
fn actions(hint: Node, short: bool, cancel: Node, save: Node) -> Vec<Node> {
    if short {
        vec![row().child(hint.prop("grow", true)).child(cancel).child(save)]
    } else {
        vec![hint, row().prop("justify", "end").child(cancel).child(save)]
    }
}

fn edit_form(s: &State, entry: &Entry) -> Node {
    let Some(editing) = &s.editing else {
        return card();
    };
    let busy = s.busy.contains(&format!("save:{}", entry.id));
    let (hint, bad) = edit_hint(editing);
    let short = hint.len() <= 12;
    let hint = if bad { text(hint).prop("tone", "danger") } else { muted(hint) }.prop("size", "small");
    let saved = entry.clone();
    let form = card()
        .child(task_box(s, "Task", "What have you worked on?", &editing.task, &editing.project_id, true, |task| draft(|d| d.task = task)))
        .child(project_box(s, "edit-project", &editing.project_id, |id| draft(|d| d.project_id = id)))
        .child(day_row(&editing.day, Some(&editing.was), shift_draft_day))
        .child(time_row(
            if editing.running { "Started" } else { "Start" },
            &editing.start,
            (!editing.running).then_some(editing.end.as_str()),
            |time| draft(|d| d.start = time),
            |time| draft(|d| d.end = time),
        ));
    actions(
        hint,
        short,
        button("Cancel", "ghost", false, close_edit),
        button(if busy { "Saving…" } else { "Save" }, "default", busy, move || save(&saved)).disabled(bad),
    )
    .into_iter()
    .fold(form, Node::child)
}

/// Starts a timer, or adds an entry on a day with a start and an end. In the sidebar with the day's total beside the
/// switch, in the popover without it, which its header has.
fn composer(s: &State, total: bool) -> Node {
    let manual = s.adding.manual;
    let busy = s.busy.contains(if manual { "add" } else { "start" });
    let day = adding_day(s);
    let label = match (manual, busy) {
        (true, true) => "Adding…",
        (true, false) => "Add",
        (false, true) => "Starting…",
        (false, false) => "Start",
    };
    let switch = chips("Add", &[("timer", "Timer"), ("manual", "Manual")], if manual { "manual" } else { "timer" }, |value| {
        let manual = value == "manual";
        with(|s| {
            if s.adding.manual != manual {
                s.adding.manual = manual;
                s.error = None;
            }
        });
    })
    .segmented();
    let today_total = s.weeks.get(&week_start(0)).map(|week| duration(minutes_on(s, week, &today())));
    let head = row().child(switch).child(Node::new("Text").prop("grow", true)).maybe(
        total.then(|| today_total.map(|total| muted("Today ").prop("size", "small").child(text(total).prop("weight", "strong").prop("size", "small")))).flatten(),
    );
    let hint = if manual { span_hint(&day, &s.adding.start, &s.adding.end) } else { String::new() };
    let submit = Node::new("Button")
        .prop("variant", "default")
        .disabled(busy || s.project_id.is_empty())
        .on("onClick", move |_| if manual { add_entry() } else { start_timer() })
        .maybe((!manual && !busy).then(triangle))
        .text(label);
    card()
        .child(head)
        .child(task_box(s, "What are you working on?", if manual { "What did you work on?" } else { "What are you working on?" }, &s.task, &s.project_id, false, |task| {
            with(|s| s.task = task)
        }))
        .maybe(manual.then(|| day_row(&day, None, |by| shift_adding_day(by))))
        .maybe(manual.then(|| {
            time_row("Start", &s.adding.start, Some(&s.adding.end), |time| with(|s| s.adding.start = time), |time| with(|s| s.adding.end = time))
        }))
        .maybe((!hint.is_empty()).then(|| row().prop("justify", "end").child(muted(hint).prop("size", "small"))))
        // The picker in a stack of its own: grown itself, the app no longer takes it for a picker.
        .child(row().prop("gap", "s").child(stack().prop("grow", true).child(project_box(s, "project", &s.project_id, |id| with(|s| s.project_id = id)))).child(submit))
}

/// The little bar of a day's hours, up to eight: a track and what is filled of it.
fn bar(minutes: f64, today: bool) -> Node {
    let filled = (minutes / 480.0).clamp(0.0, 1.0) * 24.0;
    let mut shapes = vec![json!(["rect", { "x": 9, "y": 0, "width": 6, "height": 24, "rx": 3, "tone": "muted", "opacity": 0.22 }])];
    if filled > 0.5 {
        shapes.push(json!(["rect", { "x": 9, "y": 24.0 - filled, "width": 6, "height": filled, "rx": 3, "tone": if today { "info" } else { "muted" } }]));
    }
    Node::new("Svg").prop("viewBox", "0 0 24 24").prop("size", 24).prop("fill", "currentColor").prop("stroke", "none").prop("shapes", shapes)
}

/// The week's range with arrows, Today and the choice of a day or the whole week, and a button for each of its days.
fn week(s: &State) -> Node {
    let (monday, selected, now) = (shown_week(s), selected_day(s), today());
    let current = monday == week_start(0);
    let loaded = s.weeks.get(&monday);
    let (back, forward) = (add_days(&selected, -7), add_days(&selected, 7));
    let whole = s.whole_week;
    let on_today = selected == now && !whole;
    // Under 330 points a day's name is two letters, which a seventh of the line holds.
    let days = |narrow: bool| -> Vec<Node> { (0..7).map(|i| {
        let day = add_days(&monday, i);
        let future = day > now;
        let minutes = loaded.filter(|_| !future).map(|entries| minutes_on(s, entries, &day));
        // h:mm, like the title bar, so ten hours and more fit a 360 px sidebar. Under 330 points "3:30" runs past the
        // chip's padding, so hours to a tenth ("3.5"); the day's heading still says 3h 30m.
        let total = match minutes {
            None => "\u{a0}".into(),
            Some(minutes) if minutes > 0.0 && narrow => {
                let hours = (minutes / 6.0).round() / 10.0;
                if hours.fract() == 0.0 { format!("{hours:.0}") } else { format!("{hours:.1}") }
            }
            Some(minutes) if minutes > 0.0 => format!("{}:{:02}", (minutes.round() / 60.0).floor(), minutes.round() % 60.0),
            Some(_) => "–".into(),
        };
        let said = match minutes {
            None => String::new(),
            Some(minutes) if minutes > 0.0 => format!(", {}", duration(minutes)),
            Some(_) => ", nothing logged".into(),
        };
        let pressed = day == selected && !whole;
        let shown = day.clone();
        let logged = minutes.is_some_and(|minutes| minutes > 0.0);
        let total = if logged { text(total) } else { muted(total) };
        let number = text(day_label(&day, None, None, false)).prop("weight", "strong");
        let number = if day == now { number.prop("tone", "info") } else { number };
        let weekday = day_label(&day, Some(Style::Short), None, false).split(' ').next().unwrap_or_default().to_owned();
        let centred = |node: Node| row().prop("justify", "center").child(node);
        let button = Node::new("Button")
            .prop("chip", true)
            .prop("pressed", pressed)
            .disabled(future)
            .prop("label", format!("{}{said}", day_label(&day, Some(Style::Long), Some(Style::Long), false)))
            .on("onClick", move |_| {
                if !pressed {
                    with(|s| s.whole_week = false);
                    show(Some(shown.clone()));
                }
            })
            .child(
                stack()
                    .prop("gap", "none")
                    .child(centred(muted(weekday.chars().take(if narrow { 2 } else { 3 }).collect::<String>()).prop("size", "tiny")))
                    .child(centred(number))
                    .child(centred(bar(minutes.unwrap_or(0.0), day == now)))
                    .child(centred(total.prop("size", "tiny"))),
            );
        // Each day takes a seventh of the line.
        stack().key(day.clone()).prop("grow", true).child(button)
    }).collect() };
    stack()
        .child(
            row()
                .prop("gap", "xs")
                .prop("wrap", true)
                .child(icon_button("Previous week", &icons::CHEVRON_LEFT, move || show(Some(back.clone()))))
                .child(text(week_range(&monday)).prop("size", "small").prop("weight", "medium"))
                .child(icon_button("Next week", &icons::CHEVRON_RIGHT, move || show(Some(forward.clone()))).disabled(current))
                .child(Node::new("Text").prop("grow", true))
                .maybe((!on_today).then(|| {
                    small("Today", "ghost", false, || {
                        with(|s| s.whole_week = false);
                        show(None);
                    })
                }))
                .child(
                    chips("Show", &[("day", "Day"), ("week", "Week")], if whole { "week" } else { "day" }, |value| {
                        let day = with(|s| {
                            s.whole_week = value == "week";
                            s.day.clone()
                        });
                        show(day);
                    })
                    .segmented(),
                ),
        )
        .child(by_width(330.0, row().prop("gap", "none").children(days(false)), row().prop("gap", "none").children(days(true))))
}

/// A day's finished entries, each with resume, edit and delete.
fn day_entries(s: &State, day: &str, done: &[&Entry]) -> Node {
    let listed: Vec<&&Entry> = done.iter().filter(|e| e.entry_date == day).collect();
    if listed.is_empty() {
        let at = day.to_owned();
        return row()
            .child(muted("Nothing logged.").prop("grow", true))
            .child(small("Add time on this day", "ghost", false, move || {
                with(|s| {
                    s.adding.manual = true;
                    s.adding.day = if at == today() { String::new() } else { at.clone() };
                    s.error = None;
                })
            }));
    }
    list().children(listed.into_iter().map(|e| {
        if s.editing.as_ref().is_some_and(|draft| draft.id == e.id) {
            return Node::new("ListItem").key(e.id.clone()).child(edit_form(s, e));
        }
        if s.confirming.as_deref() == Some(&e.id) {
            return Node::new("ListItem").key(e.id.clone()).child(confirm(s, &e.id, "Delete this entry?", "Cancel"));
        }
        let name = e.task.clone().filter(|task| !task.is_empty()).unwrap_or_else(|| "entry".into());
        let (resumed, edited, deleted) = ((*e).clone(), (*e).clone(), e.id.clone());
        let times = format!("{}–{}", clock_time(&e.started_at), e.ended_at.as_deref().map(clock_time).unwrap_or_default());
        list_item(
            [
                stack().prop("gap", "none").prop("grow", true).child(text(task_name(&e.task)).prop("truncate", true)).child(project_line(s, &e.project_id)),
                // The duration over the times, to the right.
                stack()
                    .prop("gap", "none")
                    .child(row().prop("justify", "end").child(text(duration(e.duration_minutes.unwrap_or(0.0))).prop("size", "small").prop("weight", "medium").prop("numeric", true)))
                    .child(row().prop("justify", "end").child(muted(times).prop("size", "small").prop("numeric", true))),
            ],
            row()
                .prop("gap", "xs")
                .child(icon_button(&format!("Resume {name}"), &icons::PLAY, move || resume(&resumed)).disabled(s.busy.contains(&format!("resume:{}", e.id))))
                .child(icon_button(&format!("Edit {name}"), &icons::PENCIL, move || open_edit(&edited)))
                .child(icon_button(&format!("Delete {name}"), &icons::TRASH, move || open_confirm(deleted.clone()))),
        )
        .key(e.id.clone())
    }))
}

/// A day's heading: its name, the date beside a relative name, and its total at the end.
fn day_head(s: &State, week: &[Entry], day: &str) -> Node {
    row()
        .key(format!("head-{day}"))
        .prop("gap", "s")
        .child(text(day_title(day)).prop("weight", "strong"))
        .maybe(day_sub(day).map(|sub| muted(sub).prop("size", "small")))
        .child(Node::new("Text").prop("grow", true))
        .child(text(duration(minutes_on(s, week, day))).prop("weight", "strong"))
}

fn entries(s: &State) -> Node {
    let (day, monday) = (selected_day(s), shown_week(s));
    let current = monday == week_start(0);
    let Some(week) = s.weeks.get(&monday) else {
        return match s.week_error.as_ref().filter(|(failed, _)| *failed == monday) {
            Some((_, message)) => row()
                .child(text(format!("Couldn't load this week. {message}")).prop("tone", "danger").prop("size", "small").prop("grow", true))
                .child(button("Try again", "ghost", false, || show(with(|s| s.day.clone())))),
            None => loading("Loading the week…"),
        };
    };
    let done: Vec<&Entry> = week.iter().filter(|e| e.ended_at.is_some()).collect();
    // The shown week's days that have entries, newest first, or the selected day when there are none.
    let mut days: Vec<String> = if s.whole_week { done.iter().map(|e| e.entry_date.clone()).collect() } else { vec![day] };
    days.sort();
    days.dedup();
    days.reverse();
    let total: f64 = done.iter().map(|e| e.duration_minutes.unwrap_or(0.0)).sum::<f64>() + if current { running_minutes(s) } else { 0.0 };
    stack()
        .children(days.iter().flat_map(|day| [day_head(s, week, day), day_entries(s, day, &done).key(format!("list-{day}"))]))
        .maybe((days.is_empty()).then(|| muted("Nothing logged this week.")))
        .child(
            row()
                .prop("justify", "between")
                .child(muted(if current { "This week".into() } else { week_range(&monday) }).prop("size", "small"))
                .child(text(duration(total)).prop("weight", "strong").prop("size", "small")),
        )
}

// ---------- the popover ----------

/// The popover under the title bar button: the same timers and today's entries as the sidebar, compact, with the
/// composer and no other days.
pub fn popover(s: &State) -> Vec<Node> {
    let now = today();
    let total = s.weeks.get(&week_start(0)).map(|week| duration(minutes_on(s, week, &now)));
    let mut page = vec![
        row()
            .key("head")
            .prop("gap", "s")
            .child(text("Today").prop("weight", "strong"))
            .child(muted(crate::day_text(&now)).prop("size", "small"))
            .child(Node::new("Text").prop("grow", true))
            .maybe(total.map(|total| text(total).prop("weight", "strong")))
            .child(refresh(s))
            .child(icon_button("Open in the sidebar", &icons::EXTERNAL_LINK, || host::open_view("tracker"))),
    ];
    match s.phase {
        Phase::Loading => page.push(loading("Loading Cyclops…").key("loading")),
        Phase::Connect => page.push(muted("Connect Cyclops in the sidebar to track time from here.").key("connect")),
        Phase::Ready => {
            if !s.timers.is_empty() {
                page.push(timers(s).key("timers"));
            }
            page.push(composer(s, false).key("composer"));
        }
    }
    // Under the form rather than at the end, which a long day pushes out of the popover.
    page.extend(notice(s).filter(|_| s.phase == Phase::Ready).map(|node| node.key("notice")));
    if let Some(error) = &s.error {
        page.push(text(error.clone()).key("error").prop("tone", "danger").prop("size", "small"));
    }
    if s.phase == Phase::Ready {
        // Today's finished entries; other days are in the sidebar.
        page.push(match s.weeks.get(&week_start(0)) {
            None => loading("Loading today…").key("today"),
            Some(week) => {
                let done: Vec<&Entry> = week.iter().filter(|e| e.ended_at.is_some()).collect();
                let listed = done.iter().any(|e| e.entry_date == now);
                stack().key("today").child(if listed { day_entries(s, &now, &done) } else { muted("Nothing logged today yet.") })
            }
        });
        page.push(
            row()
                .key("foot")
                .child(muted("Other days are in the sidebar.").prop("size", "small").prop("grow", true))
                .child(small("Open sidebar", "ghost", false, || host::open_view("tracker"))),
        );
    }
    page
}
