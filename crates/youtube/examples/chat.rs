//! Prints a live stream's chat as StarVizion reads it, to check the connection against YouTube
//! without the app.
//!
//! ```text
//! YOUTUBE_API_KEY=… cargo run -p starvizion-youtube --example chat -- <stream address or id>
//! ```
//!
//! The key comes from the environment, not the command line, so it stays out of shell history.
//! Stop with Ctrl+C.

use std::thread;

use starvizion_youtube::{ChatConnection, ChatEvent, ChatMessage, ChatStatus, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = std::env::var("YOUTUBE_API_KEY")
        .map_err(|_| "set YOUTUBE_API_KEY to your YouTube Data API key")?;
    let stream = std::env::args()
        .nth(1)
        .ok_or("give the live stream's address or video id")?;
    let main_thread = thread::current();
    let connection = ChatConnection::start(Settings { api_key, stream }, move || {
        main_thread.unpark();
    })?;
    loop {
        thread::park();
        for event in connection.events() {
            if let ChatEvent::Status(ChatStatus::Ended(reason)) = &event {
                println!("ENDED   {reason}");
                return Ok(());
            }
            print_event(&event);
        }
    }
}

fn print_event(event: &ChatEvent) {
    match event {
        ChatEvent::Status(status) => println!("STATUS  {status}"),
        ChatEvent::Message(ChatMessage::Chat { author, text }) => {
            println!("CHAT    {author}: {text}")
        }
        ChatEvent::Message(ChatMessage::SuperChat(super_chat)) => println!(
            "SUPER   {} {} (tier {}): {}",
            super_chat.author, super_chat.amount, super_chat.tier, super_chat.comment
        ),
        ChatEvent::Message(ChatMessage::Membership(membership)) => println!(
            "MEMBER  {} [{}]: {}",
            membership.author,
            membership.kind.label(),
            membership.message
        ),
    }
}
