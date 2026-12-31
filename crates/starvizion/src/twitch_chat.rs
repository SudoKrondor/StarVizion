//! The Twitch plugin (D83): the items it feeds, and its made-up events. Input sources shows and drives it as a
//! [`Control`], from its description. Going live with it comes with Refactor slice 32b.

use std::time::Instant;

use eframe::egui;
use starvizion_provider_api::Description;
use starvizion_streaming::{Feed, SHOWING_SECONDS};
use starvizion_twitch::{
    ChatFeed, Cheer, Event, EventKind, Raid, Subscription, SubscriptionKind, Tier,
};

use crate::plugins::{self, Answers, Control, MadeUp, Plugin, State, Status, Trial};

/// What came in from Twitch, on a clock of its own, and its made-up events. The real one has one, and so has
/// each Try it (Refactor 25c).
pub struct TwitchChat {
    feed: ChatFeed,
    /// The feed's clock: every event is timed from here, for `age` and `showing` (D53).
    started: Instant,
    /// How many of each made-up event were tried, to cycle through the examples.
    tried: Tried,
}

#[derive(Debug, Default)]
struct Tried {
    chat: usize,
    cheer: usize,
    subscription: usize,
    follow: usize,
    raid: usize,
}

/// Made-up chat lines "Try chat line" goes through in turn: short and long, plain and not.
const CHAT_LINES: &[(&str, &str)] = &[
    ("starvizion_test", "o7 Commander!"),
    (
        "LongRangeLarry",
        "how long have you been flying this route?",
    ),
    ("JunoFlies", "nice run!"),
    (
        "a_viewer_with_a_long_name",
        "This is a much longer chat line, to see how a Vizlet copes when someone writes a \
         whole paragraph about their favourite ship and why it is the best one.",
    ),
    ("mossy_rock", "gg 🚀"),
];

/// Made-up cheers, one of bits alone.
const CHEERS: &[(&str, &str, u32)] = &[
    ("starvizion_test", "This is a test cheer. o7", 100),
    ("JunoFlies", "", 50),
    ("mossy_rock", "For the hull repairs", 500),
    ("LongRangeLarry", "Buy yourself a new ship!", 10_000),
];

/// Made-up subscriptions, one of each kind and a second gift, larger: who, kind, tier, months, gifts and message.
const SUBSCRIPTIONS: &[(&str, SubscriptionKind, Tier, u32, u32, &str)] = &[
    (
        "starvizion_test",
        SubscriptionKind::New,
        Tier::One,
        1,
        0,
        "Glad to be here!",
    ),
    (
        "JunoFlies",
        SubscriptionKind::Renewed,
        Tier::Prime,
        12,
        0,
        "A whole year already",
    ),
    ("mossy_rock", SubscriptionKind::Gifted, Tier::One, 0, 5, ""),
    (
        "LongRangeLarry",
        SubscriptionKind::Gifted,
        Tier::Three,
        0,
        50,
        "",
    ),
];

/// Made-up followers.
const FOLLOWERS: &[&str] = &["starvizion_test", "JunoFlies", "a_viewer_with_a_long_name"];

/// Made-up raids: the channel, and how many viewers it brings.
const RAIDS: &[(&str, u32)] = &[("starvizion_test", 12), ("LongRangeLarry", 1_450)];

impl Default for TwitchChat {
    fn default() -> TwitchChat {
        TwitchChat {
            feed: ChatFeed::default(),
            started: Instant::now(),
            tried: Tried::default(),
        }
    }
}

/// The next of `examples`, going round, after `tried` of them.
fn next<T: Copy>(examples: &[T], tried: &mut usize) -> T {
    let example = examples[*tried % examples.len()];
    *tried += 1;
    example
}

impl TwitchChat {
    /// The feed's clock now, in seconds.
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The plugin as the graph and running Vizlets read it, now.
    pub fn plugin(&self) -> plugins::Twitch<'_> {
        plugins::Twitch {
            feed: &self.feed,
            now: self.now(),
        }
    }

    /// The next made-up event of the Try button `id`, so a Vizlet can be tried without a stream.
    fn example(&mut self, id: &str) -> Option<Event> {
        let tried = &mut self.tried;
        Some(match id {
            "chat" => {
                let (author, text) = next(CHAT_LINES, &mut tried.chat);
                Event::Chat {
                    author: author.to_owned(),
                    text: text.to_owned(),
                }
            }
            "cheer" => {
                let (author, message, bits) = next(CHEERS, &mut tried.cheer);
                Event::Cheer(Cheer {
                    author: author.to_owned(),
                    message: message.to_owned(),
                    bits,
                })
            }
            "subscription" => {
                let (author, kind, tier, months, gifts, message) =
                    next(SUBSCRIPTIONS, &mut tried.subscription);
                Event::Subscription(Subscription {
                    author: author.to_owned(),
                    kind,
                    tier,
                    months,
                    gifts,
                    message: message.to_owned(),
                })
            }
            "follow" => Event::Follow {
                author: next(FOLLOWERS, &mut tried.follow).to_owned(),
            },
            "raid" => {
                let (author, viewers) = next(RAIDS, &mut tried.raid);
                Event::Raid(Raid {
                    author: author.to_owned(),
                    viewers,
                })
            }
            _ => return None,
        })
    }

    /// A made-up event, as if it came from Twitch now. Never sent there.
    fn receive(&mut self, event: Event) {
        let now = self.now();
        self.feed.receive(event, now);
    }
}

/// The made-up event of the form `form`, as typed.
fn typed(form: &str, answers: &Answers) -> Option<Event> {
    let author = answers.text("author").trim().to_owned();
    let message = answers.text("message").to_owned();
    let number = |id| u32::from(answers.number(id).unwrap_or_default());
    Some(match form {
        "chat" => Event::Chat {
            author,
            text: message,
        },
        "cheer" => Event::Cheer(Cheer {
            author,
            message,
            bits: number("bits"),
        }),
        "subscription" => {
            let kind = match answers.choice("kind") {
                Some("renewed") => SubscriptionKind::Renewed,
                Some("gifted") => SubscriptionKind::Gifted,
                _ => SubscriptionKind::New,
            };
            // WHY: as Twitch has it: gifts have no months, and the others no gifts.
            let (months, gifts) = match kind {
                SubscriptionKind::Gifted => (0, number("gifts")),
                SubscriptionKind::New | SubscriptionKind::Renewed => (number("months"), 0),
            };
            Event::Subscription(Subscription {
                author,
                kind,
                tier: match answers.choice("tier") {
                    Some("2") => Tier::Two,
                    Some("3") => Tier::Three,
                    Some("prime") => Tier::Prime,
                    _ => Tier::One,
                },
                months,
                gifts,
                message,
            })
        }
        "follow" => Event::Follow { author },
        "raid" => Event::Raid(Raid {
            author,
            viewers: number("viewers"),
        }),
        _ => return None,
    })
}

impl MadeUp for ChatFeed {
    fn trial() -> Box<dyn Trial> {
        Box::new(TwitchChat::default())
    }
}

impl Trial for TwitchChat {
    fn try_event(&mut self, id: &str) {
        match self.example(id) {
            Some(event) => self.receive(event),
            None => tracing::error!("Twitch has no Try button \"{id}\""),
        }
    }

    fn plugin(&self) -> Box<dyn Plugin + '_> {
        Box::new(TwitchChat::plugin(self))
    }
}

/// Its description asks for no boxes, so Input sources shows no Connect, and nothing of the connection is asked
/// for until Refactor slice 32b.
impl Control for TwitchChat {
    fn description(&self) -> &Description {
        starvizion_twitch::description()
    }

    fn status(&self) -> Status {
        Status {
            words: "Not connected.".to_owned(),
            state: State::Off,
        }
    }

    fn is_running(&self) -> bool {
        false
    }

    fn input(&mut self, _: &str) -> Option<&mut String> {
        None
    }

    fn input_problem(&self, _: &str) -> Option<String> {
        None
    }

    fn not_ready(&self) -> Option<String> {
        Some("StarVizion cannot connect to Twitch yet".to_owned())
    }

    fn connect(&mut self, _: &egui::Context) {}

    fn disconnect(&mut self) {}

    fn try_event(&mut self, id: &str) {
        Trial::try_event(self, id);
    }

    fn send(&mut self, form: &str, answers: &Answers) {
        match typed(form, answers) {
            Some(event) => self.receive(event),
            None => tracing::error!("Twitch has no form \"{form}\""),
        }
    }

    fn is_counting(&self) -> bool {
        let now = self.now();
        let mut kinds = EventKind::ALL.into_iter();
        kinds.any(|kind| self.feed.is_counting(kind, now, SHOWING_SECONDS))
    }
}

#[cfg(test)]
mod tests {
    use starvizion_provider_api::Connection;
    use starvizion_streaming::FieldValue;

    use super::*;
    use crate::plugins::Answer;

    fn connection() -> &'static Connection {
        let connection = starvizion_twitch::description().connection.as_ref();
        connection.expect("Twitch has Try buttons")
    }

    fn value<'a>(twitch: &'a TwitchChat, name: &str) -> FieldValue<'a> {
        let field = twitch.feed.field(name, twitch.now(), SHOWING_SECONDS);
        field.unwrap_or_else(|| panic!("no field {name}"))
    }

    #[test]
    fn every_try_button_and_form_of_its_description_does_something() {
        let mut twitch = TwitchChat::default();
        for button in &connection().tries {
            let count = format!("{}.count", button.id);
            assert_eq!(value(&twitch, &count), FieldValue::Number(0.0));
            Control::try_event(&mut twitch, &button.id);
            assert_eq!(value(&twitch, &count), FieldValue::Number(1.0));
        }
        for form in connection().forms.iter().filter(|form| form.id != "chat") {
            twitch.send(&form.id, &Answers::first(form));
            let waiting = format!("{}.waiting", form.id);
            assert_eq!(
                value(&twitch, &waiting),
                FieldValue::Number(1.0),
                "the typed {} waits behind the tried one",
                form.id
            );
        }
        twitch.send("chat", &Answers::first(&connection().forms[0]));
        assert_eq!(value(&twitch, "chat.count"), FieldValue::Number(2.0));
        assert!(twitch.is_counting());
    }

    #[test]
    fn each_try_is_the_next_example_and_they_go_round() {
        let mut twitch = TwitchChat::default();
        let lines: Vec<_> = (0..=CHAT_LINES.len())
            .map(|_| twitch.example("chat"))
            .collect();
        assert_ne!(lines[0], lines[1]);
        assert_eq!(lines[0], lines[CHAT_LINES.len()]);
        assert_eq!(twitch.example("ban"), None);
    }

    #[test]
    fn a_typed_subscription_has_months_or_gifts_but_not_both() {
        let form = connection()
            .forms
            .iter()
            .find(|form| form.id == "subscription");
        let mut answers = Answers::first(form.unwrap());
        let mut set = |id: &str, answer| *answers.get_mut(id).unwrap() = answer;
        set("author", Answer::Text("  Krondor ".to_owned()));
        set("tier", Answer::Choice("prime".to_owned()));
        set("months", Answer::Number(7));
        set("gifts", Answer::Number(20));
        let kinds = [("new", 7, 0), ("renewed", 7, 0), ("gifted", 0, 20)];
        for (kind, months, gifts) in kinds {
            *answers.get_mut("kind").unwrap() = Answer::Choice(kind.to_owned());
            let Some(Event::Subscription(sent)) = typed("subscription", &answers) else {
                panic!("not a subscription");
            };
            assert_eq!((sent.months, sent.gifts), (months, gifts), "{kind}");
            assert_eq!((sent.author.as_str(), sent.tier), ("Krondor", Tier::Prime));
            assert_eq!(sent.kind.label(), kind);
        }
    }
}
