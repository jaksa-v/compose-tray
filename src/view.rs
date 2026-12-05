//! Under `rune dev`, edits to function bodies in this file patch live without restarting.

use rune::tok::{self, motion, radius, space, type_};
use rune::{Color, Cx, El, col, el, oklch, row, text};

use crate::{Stack, State};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let t = tok::theme(dark);
    let up = s.stacks.iter().filter(|st| st.running > 0).count();

    let header = row()
        .key("header")
        .h(36.0)
        .px(space::S3)
        .center_y()
        .window_drag()
        .child(text("Compose").font(type_::TITLE).color(t.text).grow(1.0))
        .child(text(format!("{up}/{} up", s.stacks.len())).key("count").font(type_::LABEL).color(t.text_secondary));

    let mut list = col().key("stacks").px(space::S1).pb(space::S1).gap(1.0);
    for stack in &s.stacks {
        list = list.child(stack_row(s, stack, t, dark));
    }
    if s.stacks.is_empty() && s.error.is_none() {
        list = list.child(
            text("No Compose stacks").key("empty").font(type_::BODY).color(t.text_secondary).px(space::S2).py(space::S2),
        );
    }

    let mut panel = col()
        .key("panel")
        .w_full()
        .radius(radius::LG)
        .clip_rounded(radius::LG)
        .fill(t.bg)
        .border(1.0, t.card_border)
        .child(header)
        .child(el().h(1.0).w_full().fill(t.separator))
        .child(list);
    if let Some(error) = &s.error {
        panel = panel.child(
            text(error.clone()).key("error").font(type_::LABEL).color(oklch(0.65, 0.19, 25.0)).max_lines(3).px(space::S3).py(space::S2),
        );
    }
    panel
}

fn stack_row(s: &State, stack: &Stack, t: tok::Theme, dark: bool) -> El {
    let busy = s.busy.contains(&stack.name);
    let confirming = s.confirm.as_deref() == Some(stack.name.as_str());
    let up = stack.running > 0;
    let danger = oklch(0.65, 0.19, 25.0);

    let dot = el()
        .key(format!("dot-{}", stack.name))
        .size(8.0, 8.0)
        .radius(4.0)
        .fill(if up { oklch(0.72, 0.17, 150.0) } else { t.text_secondary.alpha(0.5) })
        .motion(motion::SNAPPY);

    let mut name = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(space::S2)
        .center_y()
        .child(text(stack.name.clone()).font(type_::BODY).color(t.text).truncate().grow(1.0));
    if stack.shared {
        name = name.child(text("shared").font(type_::LABEL).color(t.text_secondary));
    }

    let (label, fill, ink) = match (busy, confirming, up) {
        (true, _, true) => ("Stopping", Color::TRANSPARENT, t.text_secondary),
        (true, _, false) => ("Starting", Color::TRANSPARENT, t.text_secondary),
        (false, true, _) => ("Confirm", danger, Color::WHITE),
        (false, false, true) => ("Stop", t.control_off, t.text),
        (false, false, false) => ("Start", tok::accent(0, dark), Color::WHITE),
    };
    let name_for_press = stack.name.clone();
    let action = row()
        .key(format!("action-{}", stack.name))
        .role("button")
        .label(format!("{label} {}", stack.name))
        .w(68.0)
        .h(24.0)
        .center()
        .radius(radius::SM)
        .fill(fill)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.press(&name_for_press))
        .child(text(label).font(type_::LABEL).color(ink));

    row()
        .key(format!("stack-{}", stack.name))
        .h(36.0)
        .px(space::S2)
        .gap(space::S2)
        .radius(radius::MD)
        .center_y()
        .hover(t.hover)
        .child(dot)
        .child(name)
        .child(text(format!("{}/{}", stack.running, stack.total)).font(type_::LABEL).color(t.text_secondary))
        .child(action)
}
