use super::latex::{script_text, ScriptKind};
use pulldown_cmark::{Event, Tag, TagEnd};
use std::iter::Peekable;
use std::ops::Range;

/// Renders `^sup^` and `~sub~` text with Unicode super/subscript characters.
///
/// Adjacent text events inside one script are merged first, so a parser split
/// (an escape, an entity) does not produce several fallbacks like `^(a)^(b)`.
pub(super) fn render_scripts<'a, I>(events: I) -> RenderScripts<'a, I>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    RenderScripts {
        events: events.peekable(),
        open: Vec::new(),
    }
}

pub(super) struct RenderScripts<'a, I>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    events: Peekable<I>,
    open: Vec<ScriptKind>,
}

impl<'a, I> Iterator for RenderScripts<'a, I>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    type Item = (Event<'a>, Range<usize>);

    fn next(&mut self) -> Option<Self::Item> {
        let (event, range) = self.events.next()?;
        match event {
            Event::Start(Tag::Superscript) => self.open.push(ScriptKind::Superscript),
            Event::Start(Tag::Subscript) => self.open.push(ScriptKind::Subscript),
            Event::End(TagEnd::Superscript | TagEnd::Subscript) => {
                self.open.pop();
            }
            Event::Text(text) => {
                if let Some(&kind) = self.open.last() {
                    let mut text = text.into_string();
                    let mut range = range;
                    while let Some((Event::Text(_), _)) = self.events.peek() {
                        if let Some((Event::Text(next), next_range)) = self.events.next() {
                            text.push_str(&next);
                            range.end = next_range.end;
                        }
                    }
                    return Some((Event::Text(script_text(&text, kind).into()), range));
                }
                return Some((Event::Text(text), range));
            }
            _ => {}
        }
        Some((event, range))
    }
}
