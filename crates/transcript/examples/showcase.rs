//! Writes the sample channel as a page: `cargo run --example showcase -- out.html [theme] [lang] [media]`
//!
//! `media` is a folder, as a relative path from the page, that stands in for `example.com/media`.

use std::path::PathBuf;

use transcript::html::{Html, Kind, Look, Media, Src, Theme};
use transcript::lang::Lang;
use transcript::model::Message;
use transcript::sample::Sample;
use transcript::time::Clock;

struct Folder(Option<String>, Message);

impl Media for Folder {
    fn find(&self, url: &str, _: Kind, _: &str) -> Src {
        match (&self.0, url.strip_prefix("https://example.com/media/")) {
            (Some(folder), Some(name)) => {
                Src::Stored(format!("{folder}/{}", name.trim_start_matches("SPOILER_")))
            }
            _ => Src::Link(url.to_owned()),
        }
    }

    fn text(&self, url: &str) -> Option<&str> {
        url.ends_with("main.py").then_some(
            "import sys\n\n\ndef main() -> int:\n    for name in sys.argv[1:]:\n        print(f\"Hello {name}\")\n    return 0\n\n\nif __name__ == \"__main__\":\n    raise SystemExit(main())\n",
        )
    }

    fn last_message(&self, _: &str) -> Option<&Message> {
        Some(&self.1)
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("a path to write to"));
    let theme = match args.next().as_deref() {
        Some("light") => Theme::Light,
        Some("ash") => Theme::Ash,
        Some("onyx") => Theme::Onyx,
        _ => Theme::Dark,
    };
    let lang = if args.next().as_deref() == Some("de") { Lang::De } else { Lang::En };
    let sample = Sample::load();
    let clock = Clock { offset: |_| 60, lang, hours24: lang == Lang::De, british: false };
    let look = Look { theme, clock, now: sample.now, fonts: Vec::new(), nonce: "sample".to_owned() };
    let media = Folder(args.next(), sample.thread_messages.last().cloned().unwrap_or_default());
    let mut html = Html::new(look);
    let book = &sample.book;
    let mut page = html.open(book, &media, "");
    page += &html.page(&sample.messages, book, &media);
    page += &html.end_channel();
    page += &html.open_thread(&sample.thread, book, &media);
    page += &html.page(&sample.thread_messages, book, &media);
    page += &html.close_thread();
    page += &html.close();
    std::fs::write(&out, page).expect("the page can be written");
}
